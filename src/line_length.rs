use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::diagnostics::Diagnostic;
use crate::models::{AgentGuardConfig, Finding, LineLengthMode};
use crate::scanner;

const RULE: &str = "LINE LENGTH";
const RULE_ID: &str = "line_length";
const HINT: &str = "split the line; do not minify";
const EXEMPT_MARKERS: &[&str] = &[
    "class=", "className=", "class:list", "cva(", "cn(", "clsx(", "twMerge(",
    "http://", "https://", "data:", "base64,", "d=\"",
];

/// Findings and INFO lines produced by the line-length policy.
#[derive(Debug, Default)]
pub struct LineLengthReport {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
    pub infos: Vec<String>,
}

/// Detect code lines longer than `max_line_length` in the selected workspace scope.
pub fn report(
    root: &Path,
    generated: &BTreeMap<String, serde_json::Value>,
    changed: Option<&BTreeSet<String>>,
    config: &AgentGuardConfig,
    report_unmatched: bool,
) -> LineLengthReport {
    let limit = config.max_line_length;
    if limit == 0 || config.line_length_mode == LineLengthMode::Off {
        return LineLengthReport::default();
    }
    let patterns = &config.line_length_ignore;
    let mut matched = vec![false; patterns.len()];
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
    let mut report = LineLengthReport::default();
    for (relative, path) in candidates {
        for (index, pattern) in patterns.iter().enumerate() {
            if path_matches(pattern, &relative) {
                matched[index] = true;
            }
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        if content.contains('\0') {
            continue;
        }
        let finding = check_content(&relative, &content, limit, patterns, &mut matched);
        if let Some(finding) = finding {
            match config.line_length_mode {
                LineLengthMode::Warn => report.warnings.push(finding),
                LineLengthMode::Error => report.errors.push(finding),
                LineLengthMode::Off => {}
            }
        }
    }
    if report_unmatched {
        push_unmatched(&mut report.infos, patterns, &matched);
    }
    report
}

fn push_unmatched(infos: &mut Vec<String>, patterns: &[String], matched: &[bool]) {
    for (pattern, used) in patterns.iter().zip(matched) {
        if !used {
            infos.push(format!(
                "INFO line_length_ignore pattern '{pattern}' matched no files"
            ));
        }
    }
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
    matched: &mut [bool],
) -> Option<Finding> {
    let mut first: Option<(usize, usize)> = None;
    let mut more = 0usize;
    for (offset, line) in content.lines().enumerate() {
        for (index, pattern) in patterns.iter().enumerate() {
            if line_matches(pattern, line) {
                matched[index] = true;
            }
        }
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
    let (line_number, actual) = first?;
    let message = format!("line {line_number} is {actual} characters (max {limit}, {more} more)");
    let diagnostic =
        Diagnostic::new(relative, line_number, RULE_ID, actual, limit, HINT).with_more(more);
    Some(Finding::new(RULE, Some(relative.to_string()), message).with_diagnostic(diagnostic))
}

fn should_skip_line(relative: &str, line: &str, patterns: &[String]) -> bool {
    if is_comment_line(line.trim_start()) || line_exempt(line) {
        return true;
    }
    patterns.iter().any(|pattern| {
        path_matches(pattern, relative) || line_matches(pattern, line)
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

fn path_matches(pattern: &str, relative: &str) -> bool {
    let normalized = pattern.replace('\\', "/");
    let pattern = normalized.trim_end_matches('/');
    if pattern.is_empty() {
        return false;
    }
    let relative = relative.replace('\\', "/");
    if pattern.contains('*') || pattern.contains('?') {
        return glob_match(pattern, &relative);
    }
    relative == pattern
        || relative
            .strip_prefix(pattern)
            .is_some_and(|rest| rest.starts_with('/'))
}

fn line_matches(pattern: &str, line: &str) -> bool {
    if pattern.is_empty() {
        return false;
    }
    if pattern.contains('*') || pattern.contains('?') {
        wildcard_match(pattern, line)
    } else {
        line.contains(pattern)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobToken {
    Literal(char),
    Any,
    Star,
    GlobStar,
    GlobStarDir,
}

fn tokenize_glob(pattern: &str) -> Vec<GlobToken> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        match chars[index] {
            '*' => {
                let mut end = index + 1;
                while end < chars.len() && chars[end] == '*' {
                    end += 1;
                }
                if end - index >= 2 {
                    if end < chars.len() && chars[end] == '/' {
                        tokens.push(GlobToken::GlobStarDir);
                        end += 1;
                    } else {
                        tokens.push(GlobToken::GlobStar);
                    }
                } else {
                    tokens.push(GlobToken::Star);
                }
                index = end;
            }
            '?' => {
                tokens.push(GlobToken::Any);
                index += 1;
            }
            character => {
                tokens.push(GlobToken::Literal(character));
                index += 1;
            }
        }
    }
    tokens
}

fn glob_match(pattern: &str, text: &str) -> bool {
    let tokens = tokenize_glob(&pattern.replace('\\', "/"));
    let chars: Vec<char> = text.replace('\\', "/").chars().collect();
    let mut next = vec![false; chars.len() + 1];
    next[chars.len()] = true;
    for token in tokens.iter().rev() {
        let mut current = vec![false; chars.len() + 1];
        for index in (0..=chars.len()).rev() {
            current[index] = match token {
                GlobToken::Literal(character) => {
                    index < chars.len()
                        && chars[index] == *character
                        && next[index + 1]
                }
                GlobToken::Any => {
                    index < chars.len() && chars[index] != '/' && next[index + 1]
                }
                GlobToken::Star => {
                    next[index]
                        || (index < chars.len()
                            && chars[index] != '/'
                            && current[index + 1])
                }
                GlobToken::GlobStar => {
                    next[index] || (index < chars.len() && current[index + 1])
                }
                GlobToken::GlobStarDir => {
                    next[index]
                        || next_directory_match(&current, &chars, index)
                }
            };
        }
        next = current;
    }
    next[0]
}

fn next_directory_match(current: &[bool], chars: &[char], start: usize) -> bool {
    let mut index = start;
    while index < chars.len() && chars[index] != '/' {
        index += 1;
    }
    index < chars.len() && current[index + 1]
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
        assert!(glob_match("*.min.js", "app.min.js"));
        assert!(!glob_match("*.min.js", "src/app.min.js"));
        assert!(glob_match("src/*", "src/app.js"));
        assert!(!glob_match("src/*", "src/nested/app.js"));
        assert!(glob_match("src/**/*.ts", "src/app.ts"));
        assert!(glob_match("src/**/*.ts", "src/nested/app.ts"));
        assert!(path_matches("src/generated", "src/generated/a.ts"));
        assert!(path_matches("src/generated/", "src/generated/a.ts"));
        assert!(!path_matches("src/generated", "src/generated2/a.ts"));
        assert!(!path_matches("src/generated", "other/src/generated/a.ts"));
        assert!(path_matches("src/**/*.ts", "src/nested/deep/a.ts"));
        assert!(path_matches("src/**/fixtures/*.ts", "src/fixtures/a.ts"));
        assert!(line_matches("// eslint", "  // eslint-disable-line"));
    }

    #[test]
    fn tailwind_and_url_lines_are_exempt() {
        assert!(line_exempt("const el = <div className=\"p-4 text-sm\" />;"));
        assert!(line_exempt("const html = '<div class=\"flex items-center\">';"));
        assert!(line_exempt(
            "const el = cva(\"flex items-center justify-between\");"
        ));
        assert!(line_exempt(
            "const svg = '<path d=\"M0 0 L100 100 L200 200\" />';"
        ));
        assert!(line_exempt(
            "const url = \"https://example.com/abcdefghijklmnopqrstuvwxyz\";"
        ));
        assert!(line_exempt("const url = \"http://example.com/abcdef\";"));
        assert!(line_exempt("const data = \"data:image/png;base64,AAAA\";"));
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
