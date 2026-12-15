use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use ignore::WalkBuilder;
use serde::Serialize;

use crate::models::{AgentGuardConfig, Config, Limits, AGENT_CONFIG_FILE, CONFIG_FILE};
use crate::scanner::{function_spans, is_source_extension, keep_entry, FunctionSpan};

/// Limit family used for one effective measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LimitSource {
    Config,
    Ratchet,
}

/// Budget status for one measurement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Status {
    Ok,
    Over,
}

/// File category reported by `agent-guard count`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Markdown,
    Source,
    Text,
}

/// Effective limits loaded from TOML and the optional ratchet baseline.
#[derive(Debug, Clone, Serialize)]
pub struct CountLimits {
    pub max_file_lines: usize,
    pub max_function_lines: usize,
    pub max_markdown_lines: usize,
}

/// One detected function and its effective budget.
#[derive(Debug, Clone, Serialize)]
pub struct FunctionReport {
    pub name: String,
    pub start_line: usize,
    pub lines: usize,
    pub limit: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<usize>,
    pub remaining: i64,
    pub status: Status,
    pub limit_source: LimitSource,
}

/// One counted file and its effective budget.
#[derive(Debug, Clone, Serialize)]
pub struct FileReport {
    pub path: String,
    pub kind: FileKind,
    pub total_lines: usize,
    pub non_blank_lines: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cap: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remaining: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit_source: Option<LimitSource>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub functions: Vec<FunctionReport>,
}

/// Structured output for `agent-guard count --json`.
#[derive(Debug, Clone, Serialize)]
pub struct CountReport {
    pub limits: CountLimits,
    pub files: Vec<FileReport>,
    pub errors: Vec<String>,
}

/// Count every target and print text or JSON output.
pub fn run(paths: &[PathBuf], json: bool) -> Result<bool, String> {
    if paths.is_empty() {
        return Err("count requires at least one path".to_string());
    }
    let root = env::current_dir()
        .map_err(|error| format!("cannot determine current directory: {error}"))?;
    let (config, agent_present) =
        AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE))?;
    let ratchet = load_ratchet(&root)?;
    let limits = effective_limits(&config, agent_present, ratchet.as_ref());
    let mut report = CountReport {
        limits: CountLimits {
            max_file_lines: limits.max_file_lines,
            max_function_lines: limits.max_function_lines,
            max_markdown_lines: limits.max_markdown_lines,
        },
        files: Vec::new(),
        errors: Vec::new(),
    };
    let mut targets = Vec::new();
    for path in paths {
        collect_target(&root, path, &mut targets, &mut report.errors);
    }
    targets.sort();
    targets.dedup();
    for path in targets {
        count_file(&root, &path, &limits, ratchet.as_ref(), &mut report);
    }
    report.files.sort_by(|left, right| left.path.cmp(&right.path));
    report.errors.sort();
    report.errors.dedup();
    if json {
        print_json(&report)?;
    } else {
        print_text(&report);
    }
    Ok(report.errors.is_empty())
}

fn load_ratchet(root: &Path) -> Result<Option<Config>, String> {
    let path = root.join(CONFIG_FILE);
    if path.exists() {
        Config::load(&path).map(Some)
    } else {
        Ok(None)
    }
}

fn effective_limits(
    config: &AgentGuardConfig,
    agent_present: bool,
    ratchet: Option<&Config>,
) -> Limits {
    if agent_present {
        config.limits()
    } else if let Some(ratchet) = ratchet {
        ratchet.limits.clone()
    } else {
        Limits::default()
    }
}

fn collect_target(
    root: &Path,
    path: &Path,
    targets: &mut Vec<PathBuf>,
    errors: &mut Vec<String>,
) {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    match fs::metadata(&absolute) {
        Ok(metadata) if metadata.is_file() => targets.push(absolute),
        Ok(metadata) if metadata.is_dir() => collect_dir(root, &absolute, targets, errors),
        Ok(_) => errors.push(format!(
            "{}: not a regular file or directory",
            display_path(root, &absolute)
        )),
        Err(error) => errors.push(format!("{}: {error}", display_path(root, &absolute))),
    }
}

fn collect_dir(root: &Path, dir: &Path, targets: &mut Vec<PathBuf>, errors: &mut Vec<String>) {
    let mut builder = WalkBuilder::new(dir);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(keep_entry);
    for entry in builder.build() {
        match entry {
            Ok(entry) if entry.file_type().is_some_and(|kind| kind.is_file()) => {
                targets.push(entry.into_path());
            }
            Ok(_) => {}
            Err(error) => errors.push(format!("{}: {error}", display_path(root, dir))),
        }
    }
}

fn count_file(
    root: &Path,
    path: &Path,
    limits: &Limits,
    ratchet: Option<&Config>,
    report: &mut CountReport,
) {
    let display = display_path(root, path);
    let content = match fs::read_to_string(path) {
        Ok(content) => content,
        Err(error) => {
            report.errors.push(format!("{display}: {error}"));
            return;
        }
    };
    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    let non_blank = lines.iter().filter(|line| !line.trim().is_empty()).count();
    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .map(str::to_ascii_lowercase);
    let file = match extension.as_deref() {
        Some("md") => markdown_report(&display, total, non_blank, limits, ratchet),
        Some(extension) if is_source_extension(extension) => {
            source_report(&display, extension, total, non_blank, &content, limits, ratchet)
        }
        _ => text_report(&display, total, non_blank),
    };
    report.files.push(file);
}

fn markdown_report(
    display: &str,
    total: usize,
    non_blank: usize,
    limits: &Limits,
    ratchet: Option<&Config>,
) -> FileReport {
    let cap = ratchet.and_then(|config| config.caps.markdown.get(display).copied());
    let limit = cap.unwrap_or(limits.max_markdown_lines);
    let (remaining, status) = budget(total, limit);
    FileReport {
        path: display.to_string(),
        kind: FileKind::Markdown,
        total_lines: total,
        non_blank_lines: non_blank,
        limit: Some(limit),
        cap,
        remaining: Some(remaining),
        status: Some(status),
        limit_source: Some(limit_source(cap)),
        functions: Vec::new(),
    }
}

fn source_report(
    display: &str,
    extension: &str,
    total: usize,
    non_blank: usize,
    content: &str,
    limits: &Limits,
    ratchet: Option<&Config>,
) -> FileReport {
    let cap = ratchet.and_then(|config| config.caps.files.get(display).copied());
    let limit = cap.unwrap_or(limits.max_file_lines);
    let (remaining, status) = budget(non_blank, limit);
    let functions = function_spans(extension, content)
        .into_iter()
        .map(|span| function_report(display, span, limits, ratchet))
        .collect();
    FileReport {
        path: display.to_string(),
        kind: FileKind::Source,
        total_lines: total,
        non_blank_lines: non_blank,
        limit: Some(limit),
        cap,
        remaining: Some(remaining),
        status: Some(status),
        limit_source: Some(limit_source(cap)),
        functions,
    }
}

fn text_report(display: &str, total: usize, non_blank: usize) -> FileReport {
    FileReport {
        path: display.to_string(),
        kind: FileKind::Text,
        total_lines: total,
        non_blank_lines: non_blank,
        limit: None,
        cap: None,
        remaining: None,
        status: None,
        limit_source: None,
        functions: Vec::new(),
    }
}

fn function_report(
    display: &str,
    span: FunctionSpan,
    limits: &Limits,
    ratchet: Option<&Config>,
) -> FunctionReport {
    let key = format!("{display}::{}@{}", span.name, span.start_line);
    let cap = ratchet.and_then(|config| config.caps.functions.get(&key).copied());
    let limit = cap.unwrap_or(limits.max_function_lines);
    let (remaining, status) = budget(span.lines, limit);
    FunctionReport {
        name: span.name,
        start_line: span.start_line,
        lines: span.lines,
        limit,
        cap,
        remaining,
        status,
        limit_source: limit_source(cap),
    }
}

fn budget(measured: usize, limit: usize) -> (i64, Status) {
    let remaining = limit as i64 - measured as i64;
    let status = if measured > limit {
        Status::Over
    } else {
        Status::Ok
    };
    (remaining, status)
}

fn limit_source(cap: Option<usize>) -> LimitSource {
    if cap.is_some() {
        LimitSource::Ratchet
    } else {
        LimitSource::Config
    }
}

fn display_path(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let text = relative.to_string_lossy().replace('\\', "/");
    if text.is_empty() {
        ".".to_string()
    } else {
        text
    }
}

fn print_text(report: &CountReport) {
    println!(
        "agent-guard count: {} file(s), limits: files {}, functions {}, markdown {}",
        report.files.len(),
        report.limits.max_file_lines,
        report.limits.max_function_lines,
        report.limits.max_markdown_lines
    );
    for file in &report.files {
        println!();
        print_file(file);
    }
    if !report.errors.is_empty() {
        println!();
        for error in &report.errors {
            eprintln!("error: {error}");
        }
    }
    let over = report
        .files
        .iter()
        .filter(|file| file.status == Some(Status::Over))
        .count();
    println!();
    if over > 0 {
        println!("{over} file(s) exceed their effective limits.");
    } else if report.errors.is_empty() {
        println!("all files are within their effective limits.");
    }
}

fn print_file(file: &FileReport) {
    println!("{} [{}]", file.path, kind_label(file.kind));
    println!("  total lines: {}", file.total_lines);
    println!("  non-blank lines: {}", file.non_blank_lines);
    if let (Some(limit), Some(remaining), Some(status), Some(source)) =
        (file.limit, file.remaining, file.status, file.limit_source)
    {
        println!("  effective limit: {limit} ({})", source_label(source));
        println!("  remaining: {remaining}");
        println!("  status: {}", status_label(status));
    }
    if !file.functions.is_empty() {
        println!("  functions:");
        for function in &file.functions {
            print_function(function);
        }
    }
}

fn print_function(function: &FunctionReport) {
    println!(
        "    - {} (line {}): {} lines, limit {} ({}), remaining {}, {}",
        function.name,
        function.start_line,
        function.lines,
        function.limit,
        source_label(function.limit_source),
        function.remaining,
        status_label(function.status)
    );
}

fn kind_label(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Markdown => "markdown",
        FileKind::Source => "source",
        FileKind::Text => "text",
    }
}

fn source_label(source: LimitSource) -> &'static str {
    match source {
        LimitSource::Config => "config",
        LimitSource::Ratchet => "ratchet cap",
    }
}

fn status_label(status: Status) -> &'static str {
    match status {
        Status::Ok => "OK",
        Status::Over => "OVER",
    }
}

fn print_json(report: &CountReport) -> Result<(), String> {
    let json = serde_json::to_string_pretty(report)
        .map_err(|error| format!("cannot serialize count report: {error}"))?;
    println!("{json}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_remaining_budget_and_status() {
        assert_eq!(budget(10, 20), (10, Status::Ok));
        assert_eq!(budget(20, 20), (0, Status::Ok));
        assert_eq!(budget(25, 20), (-5, Status::Over));
    }

    #[test]
    fn cap_selects_the_ratchet_limit_source() {
        assert_eq!(limit_source(None), LimitSource::Config);
        assert_eq!(limit_source(Some(700)), LimitSource::Ratchet);
    }

    #[test]
    fn normalizes_windows_and_unix_paths() {
        let root = Path::new("work");
        assert_eq!(
            display_path(root, Path::new("work/src/main.rs")),
            "src/main.rs"
        );
        assert_eq!(
            display_path(root, Path::new("elsewhere/notes.txt")),
            "elsewhere/notes.txt"
        );
    }
}
