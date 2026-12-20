mod agent_exm;
mod checks;
mod cleaner;
mod count;
mod diagnostics;
mod forbidden;
mod init;
mod line_length;
mod models;
mod presets;
mod ratchet;
mod scanner;
mod tamper;
mod templates;

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

use clap::{Parser, Subcommand};
use serde::Serialize;

use crate::checks::{run_policy_checks, PolicyViolation};
use crate::diagnostics::{
    count_added_assumptions, count_assumptions_in_file, count_assumptions_in_workspace,
    is_excluded_from_assumption_scan, print_report, Diagnostic,
};
use crate::init::InitOptions;
use crate::models::{AgentGuardConfig, Config, Finding, Limits, AGENT_CONFIG_FILE, CONFIG_FILE};
use crate::ratchet::{baseline_from_scan, evaluate, raise_refusal};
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
        /// Inspect files changed since this Git ref and compare the baseline to it.
        #[arg(long, value_name = "REF")]
        base: Option<String>,
        /// Show verbose INFO summaries during incremental checks.
        #[arg(long)]
        verbose: bool,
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
    Baseline {
        /// Allow raising existing shrink-only caps.
        #[arg(long)]
        allow_raise: bool,
    },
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
        base: None,
        verbose: false,
    });
    match command {
        Commands::Init { apps, force, run } => run_init(apps, force, run),
        Commands::Check { sync, json, all, base, verbose } => {
            run_check(sync, json, all, base, verbose)
        }
        Commands::Count { paths, json } => run_count(paths, json),
        Commands::Baseline { allow_raise } => run_baseline(allow_raise),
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
        Err(error) => fail_with_config(&error),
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
        Err(error) => fail_with_config(&error),
    }
}

fn run_check(sync: bool, json: bool, all: bool, base: Option<String>, verbose: bool) -> ExitCode {
    let root = match env::current_dir() {
        Ok(root) => root,
        Err(error) => return fail(&format!("cannot determine current directory: {error}")),
    };
    let reference = base.as_deref();
    if let Some(reference) = reference {
        if !git_ref_exists(&root, reference) {
            return fail(&format!("cannot resolve --base ref `{reference}`"));
        }
    }
    let (agent_config, agent_present) =
        match AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE)) {
            Ok(result) => result,
            Err(error) => return fail_with_config(&error),
        };
    let changed = if all {
        None
    } else {
        changed_files(&root, reference)
    };
    let mut messages = Vec::new();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut infos = Vec::new();
    sync_presets(
        &root,
        &agent_config,
        sync,
        &mut messages,
        &mut errors,
        &mut warnings,
    );
    infos.extend(presets::drift_infos(&root));
    let unsupported = check_ratchet(
        &root,
        &agent_config,
        agent_present,
        changed.as_ref(),
        all,
        &mut errors,
        &mut warnings,
        &mut infos,
    );
    tamper::check_cap_raises(&root, reference, &agent_config, agent_present, &mut errors, &mut infos);
    let report = run_policy_checks(&root, &agent_config, changed.as_ref());
    warnings.extend(report.warnings.iter().map(PolicyViolation::finding));
    errors.extend(report.errors.iter().map(PolicyViolation::finding));
    infos.extend(report.infos);
    let assumptions = if json {
        0
    } else {
        assumption_count(&root, all, changed.as_ref(), reference)
    };
    let empty_incremental = changed.as_ref().is_some_and(BTreeSet::is_empty);
    finish_check(
        json,
        &messages,
        &errors,
        &warnings,
        assumptions,
        empty_incremental,
        &unsupported,
        &infos,
        all || verbose,
    )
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
    let diagnostic = Diagnostic::new(
        preset_path(&message),
        1,
        "preset",
        0,
        1,
        "fix preset configuration or network access, then rerun",
    );
    Finding::new("PRESET", None, message).with_diagnostic(diagnostic)
}

fn preset_path(message: &str) -> String {
    message
        .split_once(": ")
        .map(|(path, _)| path.trim())
        .filter(|path| !path.is_empty() && !path.contains(' '))
        .unwrap_or(AGENT_CONFIG_FILE)
        .to_string()
}

fn preset_offline_warning(message: String) -> Finding {
    let finding = preset_finding(message);
    let wrapped = format!("sync failed; continuing offline: {}", finding.message);
    let Finding {
        rule,
        path,
        diagnostic,
        ..
    } = finding;
    Finding {
        rule,
        path,
        message: wrapped,
        diagnostic,
    }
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
    assumptions: usize,
    empty_incremental: bool,
    unsupported: &BTreeMap<String, usize>,
    infos: &[String],
    show_skipped: bool,
) -> ExitCode {
    if json {
        return print_check_json(messages, errors, warnings);
    }
    for message in messages {
        println!("{message}");
    }
    print_report(
        errors,
        warnings,
        assumptions,
        empty_incremental,
        unsupported,
        infos,
        show_skipped,
    )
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
            Err(error) => return fail_with_config(&error),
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
    all: bool,
    errors: &mut Vec<Finding>,
    warnings: &mut Vec<Finding>,
    infos: &mut Vec<String>,
) -> BTreeMap<String, usize> {
    let path = root.join(CONFIG_FILE);
    let mut config = if path.exists() {
        match Config::load(&path) {
            Ok(config) => config,
            Err(error) => {
                errors.push(
                    Finding::new("RATCHET", Some(CONFIG_FILE.to_string()), error)
                        .with_diagnostic(Diagnostic::new(
                            CONFIG_FILE,
                            1,
                            "parse_error",
                            0,
                            1,
                            "scanner could not parse file; fix syntax or inspect manually",
                        )),
                );
                return BTreeMap::new();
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
    let line_report = line_length::report(root, &config.generated, changed, agent_config, all);
    errors.extend(line_report.errors);
    warnings.extend(line_report.warnings);
    infos.extend(line_report.infos);
    scan.unsupported
}

pub(crate) fn is_git_repo(root: &Path) -> bool {
    Command::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .current_dir(root)
        .output()
        .ok()
        .is_some_and(|output| {
            output.status.success() && String::from_utf8_lossy(&output.stdout).trim() == "true"
        })
}

pub(crate) fn git_ref_exists(root: &Path, reference: &str) -> bool {
    Command::new("git")
        .args(["rev-parse", "--verify", "--quiet", reference])
        .current_dir(root)
        .output()
        .is_ok_and(|output| output.status.success())
}

pub(crate) fn git_lines(root: &Path, args: &[&str]) -> Option<Vec<String>> {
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

fn changed_files(root: &Path, base: Option<&str>) -> Option<BTreeSet<String>> {
    if !is_git_repo(root) {
        return None;
    }
    let reference = base.unwrap_or("HEAD");
    let changed = git_lines(root, &["diff", "--name-only", reference])?;
    let untracked = git_lines(root, &["ls-files", "--others", "--exclude-standard"])?;
    Some(
        changed
            .into_iter()
            .chain(untracked)
            .filter(|path| root.join(path).is_file())
            .collect(),
    )
}

pub(crate) fn git_raw(root: &Path, args: &[&str]) -> Option<String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn assumption_count(
    root: &Path,
    all: bool,
    changed: Option<&BTreeSet<String>>,
    base: Option<&str>,
) -> usize {
    if all || changed.is_none() {
        return count_assumptions_in_workspace(root);
    }
    let reference = base.unwrap_or("HEAD");
    let mut total = git_raw(root, &["diff", "--unified=0", "--no-color", reference])
        .map(|diff| count_added_assumptions(&diff))
        .unwrap_or(0);
    let untracked = git_lines(root, &["ls-files", "--others", "--exclude-standard"])
        .unwrap_or_default();
    for relative in untracked {
        if changed.is_some_and(|paths| !paths.contains(&relative)) {
            continue;
        }
        if is_excluded_from_assumption_scan(&relative) {
            continue;
        }
        let path = root.join(&relative);
        if path.is_file() {
            total += count_assumptions_in_file(&path);
        }
    }
    total
}

fn scope_config(config: &mut Config, changed: &BTreeSet<String>) {
    config.caps.files.retain(|key, _| changed.contains(key));
    config.caps.markdown.retain(|key, _| changed.contains(key));
    config.caps.functions.retain(|key, _| function_scope_changed(changed, key));
}

fn function_scope_changed(changed: &BTreeSet<String>, key: &str) -> bool {
    key.rsplit_once("::").is_some_and(|(path, _)| changed.contains(path))
}

fn run_baseline(allow_raise: bool) -> ExitCode {
    match write_baseline(allow_raise) {
        Ok(summary) => {
            println!("{summary}");
            ExitCode::SUCCESS
        }
        Err(error) => fail_with_config(&error),
    }
}

fn write_baseline(allow_raise: bool) -> Result<String, String> {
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
    if !allow_raise {
        if let Some(previous) = &existing {
            if let Some(error) = raise_refusal(previous, &config) {
                return Err(error);
            }
        }
        if let Some(error) = tamper::baseline_head_raise_refusal(&root, &config) {
            return Err(error);
        }
        if let Some(error) = tamper::baseline_new_file_refusal(&root, existing.as_ref(), &config)
        {
            return Err(error);
        }
    }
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

fn fail_with_config(message: &str) -> ExitCode {
    if message.starts_with("CONFIG ") {
        eprintln!("{message}");
        ExitCode::from(2)
    } else {
        fail(message)
    }
}
