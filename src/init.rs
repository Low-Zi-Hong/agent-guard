use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::agent_exm;
use crate::forbidden::append_gitignore;
use crate::models::{
    AgentGuardConfig, AppConfig, Config, Limits, AGENT_CONFIG_FILE, CLAUDE_POINTER, CONFIG_FILE,
};
use crate::ratchet::baseline_from_scan;
use crate::scanner::scan_workspace;
use crate::templates::{
    agent_config_template, agent_guard_workflow_template, agents_template, app_readme_template,
    project_readme_template, HANDOFF_TEMPLATE, PRE_COMMIT_HOOK, RULES_TEMPLATE, SKILL_TEMPLATE,
};

/// Options accepted by `agent-guard init`.
#[derive(Debug, Default)]
pub struct InitOptions {
    pub apps: Vec<String>,
    pub force: bool,
    pub run: bool,
}

/// Scaffold governance files, app directories, hooks, and the initial baseline.
pub fn run(options: &InitOptions) -> Result<(), String> {
    let root = env::current_dir()
        .map_err(|error| format!("cannot determine current directory: {error}"))?;
    let project = project_name(&root);
    let apps = build_apps(&root, &options.apps, &project)?;
    let (agent_config, _) =
        AgentGuardConfig::load_or_default(&root.join(AGENT_CONFIG_FILE))?;
    let mut log = Vec::new();
    let mut init_md_ready = false;
    let result = (|| -> Result<(), String> {
        scaffold_governance(&root, &project, &apps, &agent_config, options.force, &mut log)?;
        scaffold_apps(&root, &apps, options.force, &mut log)?;
        append_gitignore(&root, &mut log)?;
        init_md_ready = agent_exm::prepare(&root, options.force, &mut log)?;
        configure_git_hooks(&root, &mut log);
        initialize_baseline(&root, options.force, &mut log)?;
        Ok(())
    })();
    for line in log {
        println!("{line}");
    }
    result?;
    finish_agent_handoff(&root, init_md_ready, options.run)
}

fn finish_agent_handoff(root: &Path, init_md_ready: bool, run: bool) -> Result<(), String> {
    if !init_md_ready {
        if run {
            return Err("cannot run agent: .agents/init.md is not available".to_string());
        }
        return Ok(());
    }
    if run {
        agent_exm::run_agent(root)
    } else {
        agent_exm::print_prompt();
        Ok(())
    }
}

fn project_name(root: &Path) -> String {
    root.file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .unwrap_or("app")
        .to_string()
}

fn build_apps(root: &Path, names: &[String], project: &str) -> Result<Vec<AppConfig>, String> {
    if names.is_empty() {
        return Ok(default_apps(root, project));
    }
    let mut seen = BTreeSet::new();
    let mut apps = Vec::new();
    for name in names {
        let name = name.trim();
        if !valid_app_name(name) {
            return Err(format!(
                "invalid app name `{name}`; use a directory name without separators"
            ));
        }
        if seen.insert(name.to_string()) {
            apps.push(AppConfig::named(name));
        }
    }
    Ok(apps)
}

fn default_apps(root: &Path, project: &str) -> Vec<AppConfig> {
    let Some(src_dir) = detect_source_dir(root) else {
        return Vec::new();
    };
    let mut app = AppConfig::single(project);
    app.src_dir = src_dir.to_string();
    vec![app]
}

fn detect_source_dir(root: &Path) -> Option<&'static str> {
    if root.join("composer.json").is_file() && root.join("artisan").is_file() {
        return Some("app");
    }
    if root.join("src").is_dir() {
        return Some("src");
    }
    None
}

fn valid_app_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.starts_with('.')
        && !name.contains('/')
        && !name.contains('\\')
}

fn scaffold_governance(
    root: &Path,
    project: &str,
    apps: &[AppConfig],
    agent_config: &AgentGuardConfig,
    force: bool,
    log: &mut Vec<String>,
) -> Result<(), String> {
    write(
        root,
        "README.md",
        &project_readme_template(project, apps),
        force,
        log,
    )?;
    write(
        root,
        "AGENTS.md",
        &agents_template(project, apps, agent_config),
        force,
        log,
    )?;
    write(
        root,
        "CLAUDE.md",
        &format!("{CLAUDE_POINTER}\n"),
        force,
        log,
    )?;
    write(
        root,
        AGENT_CONFIG_FILE,
        &agent_config_template(apps),
        force,
        log,
    )?;
    write(root, ".agents/rules.md", RULES_TEMPLATE, force, log)?;
    if agent_config.enforce_handoff {
        write(root, ".agents/handoff.md", HANDOFF_TEMPLATE, force, log)?;
    }
    write(root, ".agents/skills/.gitkeep", "", force, log)?;
    write(
        root,
        ".agents/skills/agent-guard/SKILL.md",
        SKILL_TEMPLATE,
        false,
        log,
    )?;
    write(root, ".agents/archive/.gitkeep", "", force, log)?;
    write(
        root,
        ".github/workflows/agent-guard.yml",
        &agent_guard_workflow_template(),
        force,
        log,
    )?;
    write(root, ".githooks/pre-commit", PRE_COMMIT_HOOK, force, log)?;
    mark_executable(&root.join(".githooks/pre-commit"))?;
    Ok(())
}

fn scaffold_apps(
    root: &Path,
    apps: &[AppConfig],
    force: bool,
    log: &mut Vec<String>,
) -> Result<(), String> {
    for app in apps {
        let source = app.source_dir(root);
        ensure_dir(root, &source, log)?;
        let spec = app.spec_path(root);
        ensure_dir(root, &spec, log)?;
        let keep = format!("{}/.gitkeep", relative_path(root, &spec));
        write(root, &keep, "", force, log)?;
        if app.root != "." {
            let readme = relative_path(root, &app.readme_path(root));
            write(root, &readme, &app_readme_template(app), force, log)?;
        }
    }
    Ok(())
}

fn ensure_dir(root: &Path, path: &Path, log: &mut Vec<String>) -> Result<(), String> {
    let label = relative_path(root, path);
    if path.is_dir() {
        log.push(format!("skipped (exists) {label}/"));
        return Ok(());
    }
    fs::create_dir_all(path)
        .map_err(|error| format!("cannot create {}: {error}", path.display()))?;
    log.push(format!("created {label}/"));
    Ok(())
}

fn write(
    root: &Path,
    relative: &str,
    contents: &str,
    force: bool,
    log: &mut Vec<String>,
) -> Result<(), String> {
    let path = root.join(relative);
    if path.exists() && !force {
        log.push(format!("skipped (exists) {relative}"));
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(&path, contents)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    log.push(format!("created {relative}"));
    Ok(())
}

fn relative_path(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn configure_git_hooks(root: &Path, log: &mut Vec<String>) {
    if !root.join(".git").exists() {
        log.push("skipped git hooks (.git not found)".to_string());
        return;
    }
    let configured = Command::new("git")
        .args(["config", "core.hooksPath", ".githooks"])
        .current_dir(root)
        .status()
        .is_ok_and(|status| status.success());
    if configured {
        log.push("configured git hooks (core.hooksPath = .githooks)".to_string());
    } else {
        log.push(
            "warning: could not configure git hooks; run `git config core.hooksPath .githooks` manually"
                .to_string(),
        );
    }
}

fn initialize_baseline(root: &Path, force: bool, log: &mut Vec<String>) -> Result<(), String> {
    let path = root.join(CONFIG_FILE);
    if path.exists() && !force {
        log.push(format!("skipped (exists) {CONFIG_FILE}"));
        return Ok(());
    }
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
    let scan = scan_workspace(root, &generated);
    let config = baseline_from_scan(&scan, generated, limits);
    config.save(&path)?;
    log.push(format!(
        "created {CONFIG_FILE} ({} file cap(s), {} function cap(s), {} markdown cap(s))",
        config.caps.files.len(),
        config.caps.functions.len(),
        config.caps.markdown.len()
    ));
    Ok(())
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
