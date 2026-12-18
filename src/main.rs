mod agent_exm;
mod checks;
mod count;
mod init;
mod models;
mod presets;
mod ratchet;
mod scanner;
mod templates;

use std::collections::BTreeSet;
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use serde::Serialize;

use crate::checks::{run_policy_checks, PolicyViolation};
use crate::init::InitOptions;
use crate::models::{AgentGuardConfig, Config, Finding, Limits, AGENT_CONFIG_FILE, CONFIG_FILE};
use crate::ratchet::{baseline_from_scan, evaluate};
use crate::scanner::{scan_workspace, scan_workspace_filtered};

#[derive(Debug, Parser)]
#[command(
    name = "agent-guard",
    version,
    about = "Scaffold and enforce repository architecture guards"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Scaffold governance files and an initial baseline.
    Init {
        /// Comma-separated sub-application names (e.g. backend,web,admin).
        #[arg(long, value_name = "APPS")]
        apps: Option<String>,
        /// Overwrite existing files.
        #[arg(long)]
        force: bool,
        /// Run a detected local agent CLI with `.agents/init.md`.
        #[arg(long)]
        run: bool,
    },
    /// Run size ratchets and architecture checks.
    Check {
        /// Pull newer preset Markdown files before running checks.
        #[arg(long)]
        sync: bool,
        /// Emit structured JSON for agents and scripts.
        #[arg(long)]
        json: bool,
        /// Scan the entire repository instead of changed and untracked files.
        #[arg(long)]
        all: bool,
    },
    /// Count lines and functions in files or directories.
    #[command(alias = "countline")]
    Count {
        /// Files or directories to measure.
        #[arg(value_name = "PATHS")]
        paths: Vec<PathBuf>,
        /// Emit structured JSON for agents and scripts.
        #[arg(long)]
        json: bool,
    },
    /// Snapshot current over-limit sizes as shrink-only caps.
    Baseline,
    /// Pull newer managed preset Markdown files from GitHub.
    Update {
        /// Report pending updates without writing files.
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> ExitCode {
    let command = Cli::parse().command.unwrap_or(Commands::Check {
        sync: false,
        json: false,
        all: false,
    });
    match command {
        Commands::Init { apps, force, run } => run_init(apps, force, run),
        Commands::Check { sync, json, all } => run_check(sync, json, all),
        Commands::Count { paths, json } => run_count(paths, json),
        Commands::Baseline => run_baseline(),
        Commands::Update { dry_run } => run_update(dry_run),
    }
}

fn run_init(apps: Option<String>, force: bool, run: bool) -> ExitCode {
    let options = InitOptions {
        apps: split_apps(apps.as_deref()),
        force,
        run,
    };
    match init::run(&options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error),
    }
}

fn split_apps(value: Option<&str>) -> Vec<String> {
    value
        .map(|text| {
            text.split(',')
                .map(str::trim)
                .filter(|name| !name.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn run_count(paths: Vec<PathBuf>, json: bool) -> ExitCode {
    match count::run(&paths, json) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => fail(&error),
    }
}

fn run_check(sync: bool, json: bool, all: bool) -> ExitCode {
    let root = match env::current_dir() {
        Ok(root) => root,
        Err(error) => return fail(&format!("cannot determine current directory: {error}")),
    };
    let (agent_config, agent_present) =
        match AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE)) {
            Ok(result) => result,
            Err(error) => return fail(&error),
        };
    let changed = if all { None } else { changed_files(&root) };
    let mut messages = Vec::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    sync_presets(
        &root,
        &agent_config,
        sync,
        &mut messages,
        &mut errors,
        &mut warnings,
    );
    check_ratchet(&root, &agent_config, agent_present, changed.as_ref(), &mut errors);
    let report = run_policy_checks(&root, &agent_config, changed.as_ref());
    warnings.extend(report.warnings.iter().map(PolicyViolation::finding));
    errors.extend(report.errors.iter().map(PolicyViolation::finding));
    finish_check(json, &messages, &errors, &warnings)
}

fn sync_presets(
    root: &Path,
    config: &AgentGuardConfig,
    explicit: bool,
    messages: &mut Vec<String>,
    errors: &mut Vec<Finding>,
    warnings: &mut Vec<Finding>,
) {
    if !explicit && !config.presets.auto_update_on_check {
        return;
    }
    let report = presets::sync(root, &config.presets, false);
    messages.extend(report.messages);
    if explicit {
        errors.extend(report.errors.into_iter().map(preset_finding));
    } else {
        warnings.extend(report.errors.into_iter().map(preset_offline_warning));
    }
    warnings.extend(report.warnings.into_iter().map(preset_finding));
}

fn preset_finding(message: String) -> Finding {
    let message = message
        .strip_prefix("[PRESET] ")
        .unwrap_or(&message)
        .to_string();
    Finding::new("PRESET", None, message)
}

fn preset_offline_warning(message: String) -> Finding {
    let Finding {
        rule,
        path,
        message,
    } = preset_finding(message);
    Finding::new(
        rule,
        path,
        format!("sync failed; continuing offline: {message}"),
    )
}

#[derive(Serialize)]
struct CheckJson<'a> {
    passed: bool,
    errors: &'a [Finding],
    warnings: &'a [Finding],
    messages: &'a [String],
}

fn finish_check(
    json: bool,
    messages: &[String],
    errors: &[Finding],
    warnings: &[Finding],
) -> ExitCode {
    if json {
        return print_check_json(messages, errors, warnings);
    }
    for message in messages {
        println!("{message}");
    }
    print_report(errors, warnings)
}

fn print_check_json(
    messages: &[String],
    errors: &[Finding],
    warnings: &[Finding],
) -> ExitCode {
    let report = CheckJson {
        passed: errors.is_empty(),
        errors,
        warnings,
        messages,
    };
    match serde_json::to_string_pretty(&report) {
        Ok(json) => {
            println!("{json}");
            if report.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => fail(&format!("cannot serialize check report: {error}")),
    }
}

fn run_update(dry_run: bool) -> ExitCode {
    let root = match env::current_dir() {
        Ok(root) => root,
        Err(error) => return fail(&format!("cannot determine current directory: {error}")),
    };
    let (agent_config, present) =
        match AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE)) {
            Ok(result) => result,
            Err(error) => return fail(&error),
        };
    if !present {
        eprintln!("warning: {AGENT_CONFIG_FILE} not found; no presets configured");
    }
    if agent_config.presets.files.is_empty() {
        println!("no preset files configured in {AGENT_CONFIG_FILE}.");
        return ExitCode::SUCCESS;
    }
    let report = presets::sync(&root, &agent_config.presets, dry_run);
    for message in &report.messages {
        println!("{message}");
    }
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    if report.errors.is_empty() {
        if report.messages.is_empty() && report.warnings.is_empty() {
            println!("presets are up to date.");
        }
        ExitCode::SUCCESS
    } else {
        for error in &report.errors {
            eprintln!("error: {error}");
        }
        ExitCode::FAILURE
    }
}

fn check_ratchet(
    root: &Path,
    agent_config: &AgentGuardConfig,
    agent_present: bool,
    changed: Option<&BTreeSet<String>>,
    errors: &mut Vec<Finding>,
) {
    let path = root.join(CONFIG_FILE);
    let mut config = if path.exists() {
        match Config::load(&path) {
            Ok(config) => config,
            Err(error) => {
                errors.push(Finding::new("RATCHET", Some(CONFIG_FILE.to_string()), error));
                return;
            }
        }
    } else {
        Config::default()
    };
    if agent_present {
        config.limits = agent_config.limits();
    }
    if let Some(changed) = changed {
        scope_config(&mut config, changed);
    }
    let scan = scan_workspace_filtered(root, &config.generated, changed);
    for violation in evaluate(&config, &scan) {
        errors.push(violation.finding());
    }
}

fn is_git_repo(root: &Path) -> bool {
    Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(root)
        .output()
        .ok()
        .is_some_and(|output| {
            output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "true"
        })
}

fn git_lines(root: &Path, args: &[&str]) -> Option<Vec<String>> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Some(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(String::from).collect())
}

fn changed_files(root: &Path) -> Option<BTreeSet<String>> {
    if !is_git_repo(root) {
        return None;
    }
    let changed = git_lines(root, &["diff", "--name-only", "HEAD"])?;
    let untracked = git_lines(root, &["ls-files", "--others", "--exclude-standard"])?;
    Some(
        changed
            .into_iter()
            .chain(untracked)
            .filter(|path| root.join(path).is_file())
            .collect(),
    )
}

fn scope_config(config: &mut Config, changed: &BTreeSet<String>) {
    config.caps.files.retain(|key, _| changed.contains(key));
    config.caps.markdown.retain(|key, _| changed.contains(key));
    config.caps.functions.retain(|key, _| function_scope_changed(changed, key));
}

fn function_scope_changed(changed: &BTreeSet<String>, key: &str) -> bool {
    key.rsplit_once("::").is_some_and(|(path, _)| changed.contains(path))
}

fn print_report(errors: &[Finding], warnings: &[Finding]) -> ExitCode {
    for warning in warnings {
        eprintln!("warning: {}", issue_line(warning));
    }
    if errors.is_empty() {
        println!("OK");
        ExitCode::SUCCESS
    } else {
        for error in errors {
            eprintln!("{}", issue_line(error));
        }
        ExitCode::FAILURE
    }
}

fn issue_line(finding: &Finding) -> String {
    let target = finding.path.as_deref().unwrap_or(&finding.rule);
    format!("{target}: {} — {}", finding.message, issue_hint(&finding.rule))
}

fn issue_hint(rule: &str) -> &'static str {
    if rule.contains("STALE CAP") {
        return "remove the stale entry from .file-sizes.json";
    }
    match rule {
        "CLAUDE" => "write the exact one-line pointer to CLAUDE.md",
        "SRC" => "move Markdown files out of the source directory",
        "SPEC" => "create the mirrored spec file or set spec_mirror_mode = \"off\"",
        "HANDOFF" => "create .agents/handoff.md or set enforce_handoff = false",
        "RATCHET" => "fix or regenerate .file-sizes.json with agent-guard baseline",
        "PRESET" => "fix preset configuration or network access, then rerun",
        _ if rule.ends_with("FUNCTION") => "split the function into smaller helpers; do not minify",
        _ if rule.ends_with("MARKDOWN") => "shorten or split the document; do not minify",
        _ if rule.ends_with("FILE") => "split into focused modules; do not minify",
        _ => "fix the reported issue",
    }
}

fn run_baseline() -> ExitCode {
    match write_baseline() {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => fail(&error),
    }
}

fn write_baseline() -> Result<String, String> {
    let root = env::current_dir()
        .map_err(|error| format!("cannot determine current directory: {error}"))?;
    let path = root.join(CONFIG_FILE);
    let (agent_config, agent_present) =
        AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE))?;
    let existing = if path.exists() {
        Some(Config::load(&path)?)
    } else {
        None
    };
    let generated = existing
        .as_ref()
        .map(|config| config.generated.clone())
        .unwrap_or_default();
    let limits = if agent_present {
        agent_config.limits()
    } else if let Some(config) = &existing {
        config.limits.clone()
    } else {
        Limits::default()
    };
    let scan = scan_workspace(&root, &generated);
    let config = baseline_from_scan(&scan, generated, limits);
    config.save(&path)?;
    Ok(format!(
        "Wrote {CONFIG_FILE}: {} file(s), {} function(s), and {} markdown file(s) grandfathered.",
        config.caps.files.len(),
        config.caps.functions.len(),
        config.caps.markdown.len()
    ))
}

fn fail(message: &str) -> ExitCode {
    eprintln!("agent-guard: {message}");
    ExitCode::FAILURE
}
