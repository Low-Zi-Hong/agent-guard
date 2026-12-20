//! Terse check diagnostics and assumption observation counting.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use ignore::WalkBuilder;

use crate::models::Finding;
use crate::scanner::{is_source_extension, keep_entry};

/// Literal tag scanned by the observation layer.
pub const ASSUMPTION_TAG: &str = concat!("[", "ASSUMPTION]");

/// Structured fields rendered by the terse diagnostic contract.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub path: String,
    pub line: usize,
    pub rule_id: String,
    pub actual: usize,
    pub limit: usize,
    pub hint: String,
    pub more: Option<usize>,
    pub raw: Option<String>,
}

impl Diagnostic {
    /// Build one diagnostic with explicit contract fields.
    pub fn new(
        path: impl Into<String>,
        line: usize,
        rule_id: impl Into<String>,
        actual: usize,
        limit: usize,
        hint: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into(),
            line,
            rule_id: rule_id.into(),
            actual,
            limit,
            hint: hint.into(),
            more: None,
            raw: None,
        }
    }

    /// Record additional findings hidden behind this one line.
    pub fn with_more(mut self, more: usize) -> Self {
        self.more = Some(more);
        self
    }

    /// Replace the path/ratio lead with a preformatted message before the arrow.
    pub fn with_raw(mut self, raw: impl Into<String>) -> Self {
        self.raw = Some(raw.into());
        self
    }

    /// Render `<LEVEL> <path>:<line> <rule_id> <actual>/<limit> → <fix_hint>`.
    pub fn render(&self, level: &str) -> String {
        if let Some(raw) = &self.raw {
            return format!("{level} {raw} → {}", self.hint);
        }
        let more = match self.more {
            Some(count) if count > 0 => format!(" (+{count} more)"),
            _ => String::new(),
        };
        format!(
            "{level} {}:{} {} {}/{}{more} → {}",
            self.path, self.line, self.rule_id, self.actual, self.limit, self.hint
        )
    }
}

/// Render one finding with its attached diagnostic or a readable fallback.
pub fn format_finding(level: &str, finding: &Finding) -> String {
    match &finding.diagnostic {
        Some(diagnostic) => diagnostic.render(level),
        None => fallback_diagnostic(finding).render(level),
    }
}

/// Return the observation line for a nonzero assumption count.
pub fn assumption_line(count: usize) -> Option<String> {
    (count > 0).then(|| {
        format!(
            "INFO assumptions {count} → list and confirm each {ASSUMPTION_TAG} in your final report"
        )
    })
}

/// Return one summary line for code files whose functions could not be parsed.
pub fn skipped_line(unsupported: &BTreeMap<String, usize>) -> Option<String> {
    let total: usize = unsupported.values().sum();
    if total == 0 {
        return None;
    }
    let breakdown: Vec<String> = unsupported
        .iter()
        .map(|(extension, count)| format!(".{extension} ×{count}"))
        .collect();
    Some(format!(
        "INFO skipped {total} unsupported files ({})",
        breakdown.join(", ")
    ))
}

/// Render the human-readable check report and return its exit code.
pub fn print_report(
    errors: &[Finding],
    warnings: &[Finding],
    assumptions: usize,
    empty_incremental: bool,
    unsupported: &BTreeMap<String, usize>,
    infos: &[String],
    show_skipped: bool,
) -> ExitCode {
    for warning in warnings {
        eprintln!("{}", format_finding("WARN", warning));
    }
    let code = if errors.is_empty() {
        println!("OK");
        if empty_incremental {
            eprintln!("INFO 0 files checked; use --all in CI");
        }
        ExitCode::SUCCESS
    } else {
        for error in errors {
            eprintln!("{}", format_finding("FAIL", error));
        }
        ExitCode::FAILURE
    };
    for info in infos {
        eprintln!("{info}");
    }
    if show_skipped {
        if let Some(line) = skipped_line(unsupported) {
            eprintln!("{line}");
        }
    }
    if let Some(line) = assumption_line(assumptions) {
        eprintln!("{line}");
    }
    code
}

fn fallback_diagnostic(finding: &Finding) -> Diagnostic {
    let path = finding.path.clone().unwrap_or_else(|| finding.rule.clone());
    let (rule_id, hint) = fallback_rule(&finding.rule);
    Diagnostic::new(path, 1, rule_id, 0, 1, hint)
}

fn fallback_rule(rule: &str) -> (&'static str, &'static str) {
    if rule.contains("STALE CAP") {
        return ("stale_cap", "remove the stale entry from .file-sizes.json");
    }
    match rule {
        "CLAUDE" => (
            "claude_pointer",
            "write the exact one-line pointer to CLAUDE.md",
        ),
        "POINTER" => ("pointer_file", "write the exact one-line pointer to the file"),
        "FORBIDDEN" => (
            "forbidden_path",
            "git rm --cached it and add to .gitignore",
        ),
        "SRC" => ("md_in_src", "move markdown out of source directory"),
        "SPEC" => (
            "spec_mirror",
            "create the missing mirrored spec with In/Out/Flow contract",
        ),
        "HANDOFF" => (
            "handoff",
            "create .agents/handoff.md or set enforce_handoff = false",
        ),
        "RATCHET" => (
            "parse_error",
            "scanner could not parse file; fix syntax or inspect manually",
        ),
        "PRESET" => (
            "preset",
            "fix preset configuration or network access, then rerun",
        ),
        "LINE LENGTH" => ("line_length", "split the line; do not minify"),
        _ if rule.ends_with("FUNCTION") => {
            ("fn_lines", "extract helper functions; do not collapse lines")
        }
        _ if rule.ends_with("MARKDOWN") => {
            ("md_lines", "trim prose or split contract details")
        }
        _ if rule.ends_with("FILE") => {
            ("file_lines", "split into focused modules; do not minify")
        }
        _ => ("check", "fix the reported issue"),
    }
}

/// Return true when a path is skipped by assumption observation scanning.
///
/// This filter is scoped to assumption observations only. Future ownership
/// checks such as `governance_lock` (detecting edits to `.agents/`,
/// `agent-guard.toml`, and `.file-sizes.json`) MUST be implemented separately
/// and MUST NOT reuse this exclusion list.
pub fn is_excluded_from_assumption_scan(relative: &str) -> bool {
    let path = relative.replace('\\', "/");
    let path = path.trim_start_matches("./");
    if path == "agent-guard.toml" || path == ".file-sizes.json" {
        return true;
    }
    let mut components: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
    let Some(file_name) = components.pop() else {
        return true;
    };
    if components
        .iter()
        .any(|part| is_excluded_assumption_directory(part))
    {
        return true;
    }
    let Some((_, extension)) = file_name.rsplit_once('.') else {
        return true;
    };
    let extension = extension.to_ascii_lowercase();
    extension == "md" || !is_source_extension(&extension)
}

fn is_excluded_assumption_directory(name: &str) -> bool {
    [".agents", ".agents.exm", "spec", "docs", "tests"]
        .iter()
        .any(|excluded| name.eq_ignore_ascii_case(excluded))
}

/// Count literal assumption tags in one UTF-8 file.
pub fn count_assumptions_in_file(path: &Path) -> usize {
    fs::read_to_string(path)
        .map(|contents| count_assumptions_in_text(&contents))
        .unwrap_or(0)
}

/// Count literal assumption tags in text.
pub fn count_assumptions_in_text(text: &str) -> usize {
    text.matches(ASSUMPTION_TAG).count()
}

/// Count assumption tags across every eligible source file in the workspace.
pub fn count_assumptions_in_workspace(root: &Path) -> usize {
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(keep_entry);
    let mut total = 0;
    for entry in builder.build().flatten() {
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let Some(relative) = relative_path(root, entry.path()) else {
            continue;
        };
        if is_excluded_from_assumption_scan(&relative) {
            continue;
        }
        total += count_assumptions_in_file(entry.path());
    }
    total
}

/// Count assumption tags on added lines of a unified Git diff.
pub fn count_added_assumptions(diff: &str) -> usize {
    let mut total = 0;
    let mut current: Option<String> = None;
    let mut in_hunk = false;
    for line in diff.lines() {
        if line.starts_with("diff --git ") {
            in_hunk = false;
            current = None;
            continue;
        }
        if !in_hunk {
            if let Some(rest) = line.strip_prefix("+++ ") {
                current = parse_plus_header(rest);
            } else if line.starts_with("@@") {
                in_hunk = true;
            }
            continue;
        }
        if line.starts_with("@@") {
            continue;
        }
        if let Some(added) = line.strip_prefix('+') {
            if current
                .as_deref()
                .is_some_and(|path| !is_excluded_from_assumption_scan(path))
            {
                total += added.matches(ASSUMPTION_TAG).count();
            }
        }
    }
    total
}

fn parse_plus_header(rest: &str) -> Option<String> {
    let header = rest.trim_end_matches('\r');
    if header == "/dev/null" {
        return None;
    }
    let unquoted = header.trim_matches('"');
    let path = unquoted.strip_prefix("b/").unwrap_or(unquoted);
    Some(path.replace("\\\"", "\"").replace('\\', "/"))
}

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}
