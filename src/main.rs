mod models;
mod ratchet;
mod scanner;
mod templates;

use std::env;
use std::fs;
use std::path::Path;
use std::process::Command as ProcessCommand;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::models::{Config, CONFIG_FILE};
use crate::ratchet::{baseline_from_scan, evaluate, format_violations};
use crate::scanner::scan_workspace;
use crate::templates::{PRE_COMMIT_HOOK, RULES_TEMPLATE};

#[derive(Debug, Parser)]
#[command(
    name = "agent-guard",
    version,
    about = "Enforce repository size ratchets"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Install the pre-commit hook, agent rules, and initial baseline.
    Init,
    /// Fail when tracked sizes exceed limits or recorded caps.
    Check,
    /// Snapshot current over-limit sizes as shrink-only caps.
    Baseline,
}

fn main() -> ExitCode {
    let command = Cli::parse().command.unwrap_or(Commands::Check);
    match command {
        Commands::Init => run_init(),
        Commands::Check => run_check(),
        Commands::Baseline => run_baseline(),
    }
}

fn run_init() -> ExitCode {
    match initialize() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => fail(&error),
    }
}

fn initialize() -> Result<(), String> {
    let hook = Path::new(".githooks/pre-commit");
    let created_hook = write_if_missing(hook, PRE_COMMIT_HOOK)?;
    mark_executable(hook)?;
    let created_rules = write_if_missing(Path::new(".agents/rules.md"), RULES_TEMPLATE)?;
    let hooks_configured = configure_git_hooks();

    if created_hook {
        println!("Created .githooks/pre-commit.");
    } else {
        println!(".githooks/pre-commit already exists; left unchanged.");
    }
    if created_rules {
        println!("Created .agents/rules.md.");
    } else {
        println!(".agents/rules.md already exists; left unchanged.");
    }
    if hooks_configured {
        println!("Configured git to use .githooks (core.hooksPath).");
    } else {
        println!(
            "Could not configure git hooks; run `git config core.hooksPath .githooks` manually inside a repository."
        );
    }

    if Path::new(CONFIG_FILE).exists() {
        println!("{CONFIG_FILE} already exists; use `agent-guard baseline` to refresh it.");
    } else {
        println!("{}", write_baseline()?);
    }
    Ok(())
}

fn configure_git_hooks() -> bool {
    let inside_repository = ProcessCommand::new("git")
        .args(["rev-parse", "--is-inside-work-tree"])
        .output()
        .is_ok_and(|output| output.status.success());
    if !inside_repository {
        return false;
    }
    ProcessCommand::new("git")
        .args(["config", "core.hooksPath", ".githooks"])
        .status()
        .is_ok_and(|status| status.success())
}

fn write_if_missing(path: &Path, contents: &str) -> Result<bool, String> {
    if path.exists() {
        return Ok(false);
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(path, contents)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    Ok(true)
}

#[cfg(unix)]
fn mark_executable(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let mut permissions = fs::metadata(path)
        .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?
        .permissions();
    permissions.set_mode(permissions.mode() | 0o111);
    fs::set_permissions(path, permissions)
        .map_err(|error| format!("cannot mark {} executable: {error}", path.display()))
}

#[cfg(not(unix))]
fn mark_executable(_path: &Path) -> Result<(), String> {
    Ok(())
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
    let path = Path::new(CONFIG_FILE);
    let generated = if path.exists() {
        Config::load(path)?.generated
    } else {
        Default::default()
    };
    let root = env::current_dir()
        .map_err(|error| format!("cannot determine current directory: {error}"))?;
    let scan = scan_workspace(&root, &generated);
    let config = baseline_from_scan(&scan, generated);
    config.save(path)?;
    Ok(format!(
        "Wrote {CONFIG_FILE}: {} file(s), {} function(s), and {} markdown file(s) grandfathered.",
        config.caps.files.len(),
        config.caps.functions.len(),
        config.caps.markdown.len()
    ))
}

fn run_check() -> ExitCode {
    let path = Path::new(CONFIG_FILE);
    if !path.exists() {
        return fail(&format!(
            "{CONFIG_FILE} is missing; run `agent-guard init` or `agent-guard baseline` first."
        ));
    }
    let config = match Config::load(path) {
        Ok(config) => config,
        Err(error) => return fail(&error),
    };
    let root = match env::current_dir() {
        Ok(root) => root,
        Err(error) => return fail(&format!("cannot determine current directory: {error}")),
    };
    let scan = scan_workspace(&root, &config.generated);
    let violations = evaluate(&config, &scan);
    if violations.is_empty() {
        println!("agent-guard check passed.");
        ExitCode::SUCCESS
    } else {
        eprintln!("{}", format_violations(&violations));
        ExitCode::FAILURE
    }
}

fn fail(message: &str) -> ExitCode {
    eprintln!("agent-guard: {message}");
    ExitCode::FAILURE
}
