use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::Command;

use crate::checks::{PolicyReport, PolicyViolation};
use crate::diagnostics::Diagnostic;
use crate::models::{AgentGuardConfig, ForbiddenPathsMode};

/// Tool-specific paths forbidden from being Git-tracked.
pub const DEFAULT_FORBIDDEN_PATHS: &[&str] = &[
    ".claude/",
    ".cursor/",
    ".gemini/",
    ".junie/",
    ".windsurf/",
    ".roo/",
    ".continue/",
    ".agent/",
    ".clinerules",
    ".cursorrules",
    ".windsurfrules",
    ".github/copilot-instructions.md",
    "AGENT.md",
    ".aider*",
];

const RULE: &str = "FORBIDDEN";
const RULE_ID: &str = "forbidden_path";
const HINT: &str = "git rm --cached it and add to .gitignore";
const SKIPPED_INFO: &str = "INFO forbidden_paths skipped (not a git repository)";
const GEMINI_FILE: &str = "GEMINI.md";

/// Report every Git-tracked path matching the forbidden list.
pub fn check(root: &Path, config: &AgentGuardConfig, report: &mut PolicyReport) {
    let mode = config.forbidden_paths_mode;
    if mode == ForbiddenPathsMode::Off {
        return;
    }
    let Some(tracked) = tracked_files(root) else {
        report.push_info(SKIPPED_INFO);
        return;
    };
    let patterns = forbidden_patterns(config);
    for path in tracked {
        if allowed(&path, &config.forbidden_paths_allow) {
            continue;
        }
        if !patterns.iter().any(|pattern| matches_pattern(pattern, &path)) {
            continue;
        }
        let violation = PolicyViolation::new(
            RULE,
            path.clone(),
            format!("forbidden path `{path}` is tracked; untrack it and add it to .gitignore"),
        )
        .with_diagnostic(Diagnostic::new(path, 1, RULE_ID, 1, 0, HINT));
        if mode == ForbiddenPathsMode::Error {
            report.push_error(violation);
        } else {
            report.push_warning(violation);
        }
    }
}

fn tracked_files(root: &Path) -> Option<Vec<String>> {
    let output = Command::new("git")
        .args(["ls-files"])
        .current_dir(root)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut files: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(String::from)
        .collect();
    files.sort();
    files.dedup();
    Some(files)
}

fn forbidden_patterns(config: &AgentGuardConfig) -> Vec<String> {
    let mut patterns: Vec<String> = DEFAULT_FORBIDDEN_PATHS
        .iter()
        .map(|entry| entry.to_string())
        .collect();
    if !config
        .effective_pointer_files()
        .iter()
        .any(|file| file == GEMINI_FILE)
    {
        patterns.push(GEMINI_FILE.to_string());
    }
    patterns.extend(config.forbidden_paths_extra.iter().cloned());
    patterns
}

fn allowed(path: &str, allow: &[String]) -> bool {
    allow.iter().any(|pattern| matches_pattern(pattern, path))
}

fn matches_pattern(pattern: &str, path: &str) -> bool {
    let pattern = normalize(pattern);
    let path = normalize(path);
    if pattern.is_empty() {
        return false;
    }
    if let Some(directory) = pattern.strip_suffix('/') {
        if directory.contains('/') {
            return path == directory || path.starts_with(&format!("{directory}/"));
        }
        return path.split('/').any(|part| part == directory);
    }
    if pattern.contains('/') {
        if has_wildcard(&pattern) {
            return wildcard_match(&pattern, &path);
        }
        return path == pattern;
    }
    let name = path.rsplit('/').next().unwrap_or(&path);
    if has_wildcard(&pattern) {
        wildcard_match(&pattern, name)
    } else {
        name == pattern
    }
}

fn normalize(value: &str) -> String {
    value
        .replace('\\', "/")
        .trim_start_matches("./")
        .to_string()
}

fn has_wildcard(pattern: &str) -> bool {
    pattern.contains('*') || pattern.contains('?')
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut pattern_index, mut text_index) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while text_index < text.len() {
        let matches = pattern_index < pattern.len()
            && (pattern[pattern_index] == '?' || pattern[pattern_index] == text[text_index]);
        if matches {
            pattern_index += 1;
            text_index += 1;
        } else if pattern_index < pattern.len() && pattern[pattern_index] == '*' {
            star = Some(pattern_index);
            mark = text_index;
            pattern_index += 1;
        } else if let Some(star_index) = star {
            pattern_index = star_index + 1;
            mark += 1;
            text_index = mark;
        } else {
            return false;
        }
    }
    while pattern_index < pattern.len() && pattern[pattern_index] == '*' {
        pattern_index += 1;
    }
    pattern_index == pattern.len()
}

/// Append default forbidden paths to `.gitignore` without duplicating lines.
pub fn append_gitignore(root: &Path, log: &mut Vec<String>) -> Result<(), String> {
    let path = root.join(".gitignore");
    let existed = path.exists();
    let existing = if existed {
        fs::read_to_string(&path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?
    } else {
        String::new()
    };
    let existing_lines: BTreeSet<&str> = existing
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let missing: Vec<&str> = DEFAULT_FORBIDDEN_PATHS
        .iter()
        .copied()
        .filter(|entry| !existing_lines.contains(entry))
        .collect();
    if missing.is_empty() {
        log.push("skipped (exists) .gitignore".to_string());
        return Ok(());
    }
    let mut updated = existing;
    if !updated.is_empty() && !updated.ends_with('\n') {
        updated.push('\n');
    }
    for entry in missing {
        updated.push_str(entry);
        updated.push('\n');
    }
    fs::write(&path, updated)
        .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
    log.push(format!(
        "{} .gitignore",
        if existed { "updated" } else { "created" }
    ));
    Ok(())
}
