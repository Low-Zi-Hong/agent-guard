mod checks;
mod count;
mod init;
mod models;
mod presets;
mod ratchet;
mod scanner;
mod templates;

use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use serde::Serialize;

use crate::checks::{run_policy_checks, PolicyViolation};
use crate::init::InitOptions;
use crate::models::{AgentGuardConfig, Config, Finding, Limits, AGENT_CONFIG_FILE, CONFIG_FILE};
use crate::ratchet::{baseline_from_scan, evaluate};
use crate::scanner::scan_workspace;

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
    },
    /// Run size ratchets and architecture checks.
    Check {
        /// Pull newer preset Markdown files before running checks.
        #[arg(long)]
        sync: bool,
        /// Emit structured JSON for agents and scripts.
        #[arg(long)]
        json: bool,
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
    });
    match command {
        Commands::Init { apps, force } => run_init(apps, force),
        Commands::Check { sync, json } => run_check(sync, json),
        Commands::Count { paths, json } => run_count(paths, json),
        Commands::Baseline => run_baseline(),
        Commands::Update { dry_run } => run_update(dry_run),
    }
}

fn run_init(apps: Option<String>, force: bool) -> ExitCode {
    let options = InitOptions {
        apps: split_apps(apps.as_deref()),
        force,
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

fn run_check(sync: bool, json: bool) -> ExitCode {
    let root = match env::current_dir() {
        Ok(root) => root,
        Err(error) => return fail(&format!("cannot determine current directory: {error}")),
    };
    let (agent_config, agent_present) =
        match AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE)) {
            Ok(result) => result,
            Err(error) => return fail(&error),
        };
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
    check_ratchet(&root, &agent_config, agent_present, &mut errors);
    let report = run_policy_checks(&root, &agent_config);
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
    errors: &mut Vec<Finding>,
) {
    let path = root.join(CONFIG_FILE);
    if !path.exists() {
        errors.push(Finding::new(
            "RATCHET",
            Some(CONFIG_FILE.to_string()),
            "missing; run `agent-guard init` or `agent-guard baseline`",
        ));
        return;
    }
    let mut config = match Config::load(&path) {
        Ok(config) => config,
        Err(error) => {
            errors.push(Finding::new(
                "RATCHET",
                Some(CONFIG_FILE.to_string()),
                error,
            ));
            return;
        }
    };
    if agent_present {
        config.limits = agent_config.limits();
    }
    let scan = scan_workspace(root, &config.generated);
    for violation in evaluate(&config, &scan) {
        errors.push(violation.finding());
    }
}

fn print_report(errors: &[Finding], warnings: &[Finding]) -> ExitCode {
    for warning in warnings {
        eprintln!("warning: {}", warning.format());
    }
    if errors.is_empty() {
        if warnings.is_empty() {
            println!("agent-guard check passed.");
        } else {
            println!(
                "agent-guard check passed with {} warning(s).",
                warnings.len()
            );
        }
        ExitCode::SUCCESS
    } else {
        eprintln!(
            "agent-guard check failed with {} violation(s):",
            errors.len()
        );
        for error in errors {
            eprintln!("  - {}", error.format());
        }
        eprintln!(
            "Fix the violations above; use `agent-guard baseline` only for intentional legacy debt."
        );
        ExitCode::FAILURE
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
