use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::diagnostics::Diagnostic;
use crate::models::{AgentGuardConfig, Finding};
use crate::scanner;

const RULE: &str = "LINE LENGTH";
const RULE_ID: &str = "line_length";
const HINT: &str = "split the line; do not minify";
const EXEMPT_MARKERS: &[&str] = &["class=", "className=", "http://", "https://"];

/// Detect code lines longer than `max_line_length` in the selected workspace scope.
pub fn findings(
    root: &Path,
    generated: &BTreeMap<String, serde_json::Value>,
    changed: Option<&BTreeSet<String>>,
    config: &AgentGuardConfig,
) -> Vec<Finding> {
    let limit = config.max_line_length;
    if limit == 0 {
        return Vec::new();
    }
    let generated_paths: BTreeSet<String> = generated
        .keys()
        .map(|key| key.replace('\\', "/"))
        .collect();
    let mut candidates = Vec::new();
    for entry in scanner::workspace_walk(root) {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let Some(relative) = scanner::relative_path(root, entry.path()) else {
            continue;
        };
        if !selected(&relative, &generated_paths, changed) || !is_checked_code(&relative) {
            continue;
        }
        candidates.push((relative, entry.into_path()));
    }
    candidates.sort_by(|left, right| left.0.cmp(&right.0));
    let mut findings = Vec::new();
    for (relative, path) in candidates {
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if content.contains('\0') {
            continue;
        }
        check_content(
            &relative,
            &content,
            limit,
            &config.line_length_ignore,
            &mut findings,
        );
    }
    findings
}

fn selected(
    relative: &str,
    generated: &BTreeSet<String>,
    changed: Option<&BTreeSet<String>>,
) -> bool {
    !generated.contains(relative) && changed.is_none_or(|paths| paths.contains(relative))
}

fn is_checked_code(relative: &str) -> bool {
    scanner::scanned_extension(relative)
        .is_some_and(|extension| scanner::is_source_extension(&extension))
}

fn check_content(
    relative: &str,
    content: &str,
    limit: usize,
    patterns: &[String],
    findings: &mut Vec<Finding>,
) {
    let mut first: Option<(usize, usize)> = None;
    let mut more = 0usize;
    for (offset, line) in content.lines().enumerate() {
        let actual = line.chars().count();
        if actual <= limit || should_skip_line(relative, line, patterns) {
            continue;
        }
        if first.is_none() {
            first = Some((offset + 1, actual));
        } else {
            more += 1;
        }
    }
    let Some((line_number, actual)) = first else {
        return;
    };
    let message = format!("line {line_number} is {actual} characters (max {limit}, {more} more)");
    let diagnostic =
        Diagnostic::new(relative, line_number, RULE_ID, actual, limit, HINT).with_more(more);
    findings.push(
        Finding::new(RULE, Some(relative.to_string()), message).with_diagnostic(diagnostic),
    );
}

fn should_skip_line(relative: &str, line: &str, patterns: &[String]) -> bool {
    if is_comment_line(line.trim_start()) || line_exempt(line) {
        return true;
    }
    patterns.iter().any(|pattern| {
        pattern_matches(pattern, relative) || pattern_matches(pattern, line)
    })
}

fn line_exempt(line: &str) -> bool {
    EXEMPT_MARKERS
        .iter()
        .any(|marker| line.contains(marker))
}

fn is_comment_line(trimmed: &str) -> bool {
    (trimmed.starts_with('#')
        && !trimmed.starts_with("#[")
        && !trimmed.starts_with("#!["))
        || trimmed.starts_with("//")
        || trimmed.starts_with("/*")
        || trimmed.starts_with("*/")
        || trimmed.starts_with("<!--")
        || trimmed.starts_with("--")
        || trimmed == "*"
        || trimmed.starts_with("* ")
}

fn pattern_matches(pattern: &str, text: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    if pattern.contains('*') || pattern.contains('?') {
        wildcard_match(pattern, text)
    } else {
        text.contains(pattern)
    }
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.chars().collect();
    let text: Vec<char> = text.chars().collect();
    let (mut pattern_index, mut text_index) = (0, 0);
    let (mut star, mut mark) = (None, 0);
    while text_index < text.len() {
        if pattern_index < pattern.len()
            && (pattern[pattern_index] == '?' || pattern[pattern_index] == text[text_index])
        {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wildcard_patterns_match_paths_and_lines() {
        assert!(wildcard_match("*.min.js", "src/app.min.js"));
        assert!(wildcard_match("src/*", "src/app.js"));
        assert!(!wildcard_match("*.ts", "src/app.js"));
        assert!(pattern_matches("generated", "src/generated/code.js"));
        assert!(pattern_matches("// eslint", "  // eslint-disable-line"));
    }

    #[test]
    fn tailwind_and_url_lines_are_exempt() {
        assert!(line_exempt("const el = <div className=\"p-4 text-sm\" />;"));
        assert!(line_exempt("const html = '<div class=\"flex items-center\">';"));
        assert!(line_exempt(
            "const url = \"https://example.com/abcdefghijklmnopqrstuvwxyz\";"
        ));
        assert!(line_exempt("const url = \"http://example.com/abcdef\";"));
        assert!(!line_exempt("const value = \"short\"; // padded code"));
    }

    #[test]
    fn comments_are_recognized_as_skippable() {
        for line in ["// comment", "  /* block", " * continuation", "# note", "-- sql"] {
            assert!(is_comment_line(line.trim_start()), "expected comment: {line}");
        }
        assert!(!is_comment_line("const value = 1;"));
    }
}
