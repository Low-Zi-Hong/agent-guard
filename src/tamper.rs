use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::diagnostics::Diagnostic;
use crate::models::{
    AgentGuardConfig, Config, Finding, ForbiddenPathsMode, LineLengthMode, SpecMirrorMode,
    AGENT_CONFIG_FILE, CONFIG_FILE,
};
use crate::ratchet::cap_raises;

/// Git-tree file list at `HEAD`, or `None` when `HEAD` cannot be resolved.
pub fn head_files(root: &Path) -> Option<BTreeSet<String>> {
    let lines = crate::git_lines(root, &["ls-tree", "-r", "--name-only", "HEAD"])?;
    Some(lines.into_iter().collect())
}

/// Fail when caps or `max_*` thresholds were raised relative to Git.
pub fn check_cap_raises(
    root: &Path,
    base: Option<&str>,
    toml_config: &AgentGuardConfig,
    agent_present: bool,
    errors: &mut Vec<Finding>,
    infos: &mut Vec<String>,
) {
    let Some(head) = head_files(root) else {
        return;
    };
    let reference = base.unwrap_or("HEAD");
    check_baseline_tamper(root, reference, &head, errors);
    if !agent_present {
        return;
    }
    check_config_loosening(root, reference, toml_config, errors);
    if !allow_raise_env(infos) {
        check_limit_raises(root, reference, toml_config, errors);
    }
}

fn check_baseline_tamper(
    root: &Path,
    reference: &str,
    head: &BTreeSet<String>,
    errors: &mut Vec<Finding>,
) {
    let previous = previous_config(root, reference).unwrap_or_default();
    let path = root.join(CONFIG_FILE);
    if !path.exists() {
        return;
    }
    let Ok(current) = Config::load(&path) else {
        return;
    };
    for raise in cap_raises(&previous, &current) {
        errors.push(raise.finding());
    }
    for key in new_cap_keys(&previous, &current) {
        if !head.contains(&cap_source_path(&key)) {
            errors.push(cap_added_finding(&key));
        }
    }
}

fn previous_config(root: &Path, reference: &str) -> Option<Config> {
    let object = format!("{reference}:{CONFIG_FILE}");
    let raw = crate::git_raw(root, &["show", &object])?;
    serde_json::from_str::<Config>(&raw).ok()
}

fn new_cap_keys(previous: &Config, current: &Config) -> Vec<String> {
    let mut keys = Vec::new();
    collect_new_keys(&previous.caps.files, &current.caps.files, &mut keys);
    collect_new_keys(
        &previous.caps.functions,
        &current.caps.functions,
        &mut keys,
    );
    collect_new_keys(
        &previous.caps.markdown,
        &current.caps.markdown,
        &mut keys,
    );
    keys
}

fn collect_new_keys(
    previous: &BTreeMap<String, usize>,
    current: &BTreeMap<String, usize>,
    keys: &mut Vec<String>,
) {
    for key in current.keys() {
        if !previous.contains_key(key) {
            keys.push(key.clone());
        }
    }
}

fn cap_source_path(key: &str) -> String {
    match key.rsplit_once("::") {
        Some((path, _)) => path.to_string(),
        None => key.to_string(),
    }
}

fn cap_added_finding(key: &str) -> Finding {
    let source = cap_source_path(key);
    Finding::new(
        "CAP ADDED",
        Some(CONFIG_FILE.to_string()),
        format!("cap entry for new file {source} is not allowed"),
    )
    .with_diagnostic(Diagnostic::new(
        CONFIG_FILE,
        1,
        "cap_added",
        1,
        0,
        "remove the cap; new files must stay within limits",
    ))
}

fn check_config_loosening(
    root: &Path,
    reference: &str,
    current: &AgentGuardConfig,
    errors: &mut Vec<Finding>,
) {
    let previous = previous_toml(root, reference).unwrap_or_default();
    for field in config_loosenings(&previous, current) {
        errors.push(config_loosened_finding(field));
    }
}

fn config_loosenings(previous: &AgentGuardConfig, current: &AgentGuardConfig) -> Vec<&'static str> {
    let mut fields = Vec::new();
    if loosened(
        previous.line_length_mode == LineLengthMode::Error,
        current.line_length_mode == LineLengthMode::Error,
    ) {
        fields.push("line_length_mode");
    }
    if loosened(
        previous.forbidden_paths_mode == ForbiddenPathsMode::Error,
        current.forbidden_paths_mode == ForbiddenPathsMode::Error,
    ) {
        fields.push("forbidden_paths_mode");
    }
    if loosened(
        previous.spec_mirror_mode == SpecMirrorMode::Error,
        current.spec_mirror_mode == SpecMirrorMode::Error,
    ) {
        fields.push("spec_mirror_mode");
    }
    if has_added(&previous.forbidden_paths_allow, &current.forbidden_paths_allow) {
        fields.push("forbidden_paths_allow");
    }
    if has_added(&previous.line_length_ignore, &current.line_length_ignore) {
        fields.push("line_length_ignore");
    }
    if has_removed(&previous.pointer_files, &current.pointer_files) {
        fields.push("pointer_files");
    }
    if previous.enforce_claude_pointer && !current.enforce_claude_pointer {
        fields.push("enforce_claude_pointer");
    }
    fields
}

fn loosened(previous_was_error: bool, current_is_error: bool) -> bool {
    previous_was_error && !current_is_error
}

fn has_added(previous: &[String], current: &[String]) -> bool {
    let previous: BTreeSet<&str> = previous.iter().map(String::as_str).collect();
    current.iter().any(|entry| !previous.contains(entry.as_str()))
}

fn has_removed(previous: &[String], current: &[String]) -> bool {
    let current: BTreeSet<&str> = current.iter().map(String::as_str).collect();
    previous.iter().any(|entry| !current.contains(entry.as_str()))
}

fn config_loosened_finding(field: &str) -> Finding {
    Finding::new(
        "CONFIG LOOSENED",
        Some(AGENT_CONFIG_FILE.to_string()),
        format!("{field} was loosened"),
    )
    .with_diagnostic(Diagnostic::new(
        AGENT_CONFIG_FILE,
        1,
        "config_loosened",
        1,
        0,
        format!("revert {field} in {AGENT_CONFIG_FILE} or obtain owner approval"),
    ))
}

fn allow_raise_env(infos: &mut Vec<String>) -> bool {
    if !std::env::var("AGENT_GUARD_ALLOW_RAISE").is_ok_and(|value| value == "1") {
        return false;
    }
    if ci_env() {
        infos.push("INFO ALLOW_RAISE ignored in CI".to_string());
        return false;
    }
    true
}

fn ci_env() -> bool {
    ["CI", "GITHUB_ACTIONS"]
        .iter()
        .any(|key| std::env::var(key).is_ok_and(|value| value == "true"))
}

fn check_limit_raises(
    root: &Path,
    reference: &str,
    current: &AgentGuardConfig,
    errors: &mut Vec<Finding>,
) {
    let previous = previous_toml(root, reference).unwrap_or_default();
    for (field, old, new) in limit_raises(&previous, current) {
        errors.push(limit_raised_finding(field, old, new));
    }
}

fn previous_toml(root: &Path, reference: &str) -> Option<AgentGuardConfig> {
    let object = format!("{reference}:{AGENT_CONFIG_FILE}");
    let raw = crate::git_raw(root, &["show", &object])?;
    toml::from_str::<AgentGuardConfig>(&raw).ok()
}

fn limit_raises(
    previous: &AgentGuardConfig,
    current: &AgentGuardConfig,
) -> Vec<(&'static str, usize, usize)> {
    let fields = [
        (
            "max_file_lines",
            previous.max_file_lines,
            current.max_file_lines,
        ),
        (
            "max_function_lines",
            previous.max_function_lines,
            current.max_function_lines,
        ),
        (
            "max_markdown_lines",
            previous.max_markdown_lines,
            current.max_markdown_lines,
        ),
        (
            "max_line_length",
            previous.max_line_length,
            current.max_line_length,
        ),
    ];
    fields
        .into_iter()
        .filter(|(field, old, new)| limit_raised(field, *old, *new))
        .collect()
}

fn limit_raised(field: &str, old: usize, new: usize) -> bool {
    if field == "max_line_length" && old > 0 && new == 0 {
        return true;
    }
    new > old
}

fn limit_raised_finding(field: &str, old: usize, new: usize) -> Finding {
    Finding::new(
        "LIMIT RAISED",
        Some(AGENT_CONFIG_FILE.to_string()),
        format!("{field} raised from {old} to {new}"),
    )
    .with_diagnostic(Diagnostic::new(
        AGENT_CONFIG_FILE,
        1,
        "limit_raised",
        new,
        old,
        format!("revert {field} or set AGENT_GUARD_ALLOW_RAISE=1"),
    ))
}

/// Refuse baseline changes that raise caps recorded in the `HEAD` baseline.
pub fn baseline_head_raise_refusal(root: &Path, candidate: &Config) -> Option<String> {
    let raw = crate::git_raw(root, &["show", &format!("HEAD:{CONFIG_FILE}")])?;
    let previous: Config = serde_json::from_str(&raw).ok()?;
    crate::ratchet::raise_refusal(&previous, candidate)
}

/// Refuse baseline entries that cap new files absent from `HEAD`.
pub fn baseline_new_file_refusal(
    root: &Path,
    previous: Option<&Config>,
    candidate: &Config,
) -> Option<String> {
    let head = head_files(root)?;
    let mut blocked = Vec::new();
    collect_blocked(&candidate.caps.files, previous, &head, &mut blocked);
    collect_blocked(&candidate.caps.functions, previous, &head, &mut blocked);
    collect_blocked(&candidate.caps.markdown, previous, &head, &mut blocked);
    if !blocked.is_empty() {
        blocked.sort();
        blocked.dedup();
        return Some(format!(
            "refusing to add cap(s) for new file(s) absent from HEAD: {}; pass --allow-raise to override",
            blocked.join(", ")
        ));
    }
    let mut above_head = Vec::new();
    collect_above_head(&candidate.caps.files, previous, root, &mut above_head);
    collect_above_head(&candidate.caps.functions, previous, root, &mut above_head);
    collect_above_head(&candidate.caps.markdown, previous, root, &mut above_head);
    if above_head.is_empty() {
        return None;
    }
    above_head.sort();
    above_head.dedup();
    Some(format!(
        "refusing to add cap(s) above file line count in HEAD: {}; pass --allow-raise to override",
        above_head.join(", ")
    ))
}

fn collect_above_head(
    current: &BTreeMap<String, usize>,
    previous: Option<&Config>,
    root: &Path,
    blocked: &mut Vec<String>,
) {
    for (key, cap) in current {
        if previous.is_some_and(|config| has_cap(config, key)) {
            continue;
        }
        let source = cap_source_path(key);
        let Some(lines) = head_line_count(root, &source) else {
            continue;
        };
        if *cap > lines {
            blocked.push(format!("{source} ({cap} > {lines})"));
        }
    }
}

fn head_line_count(root: &Path, source: &str) -> Option<usize> {
    let raw = crate::git_raw(root, &["show", &format!("HEAD:{source}")])?;
    if source.ends_with(".md") {
        return Some(raw.lines().count());
    }
    Some(raw.lines().filter(|line| !line.trim().is_empty()).count())
}

fn collect_blocked(
    current: &BTreeMap<String, usize>,
    previous: Option<&Config>,
    head: &BTreeSet<String>,
    blocked: &mut Vec<String>,
) {
    for key in current.keys() {
        let existed = match previous {
            Some(config) => has_cap(config, key),
            None => false,
        };
        if existed {
            continue;
        }
        let source = cap_source_path(key);
        if !head.contains(&source) {
            blocked.push(source);
        }
    }
}

fn has_cap(config: &Config, key: &str) -> bool {
    config.caps.files.contains_key(key)
        || config.caps.functions.contains_key(key)
        || config.caps.markdown.contains_key(key)
}
