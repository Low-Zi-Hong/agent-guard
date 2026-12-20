use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use ignore::{DirEntry, Walk, WalkBuilder};

use crate::cleaner::clean_lines;

const SOURCE_EXTENSIONS: &[&str] = &[
    "rs", "php", "ts", "tsx", "js", "jsx", "mjs", "cjs", "mts", "astro", "py",
];
const EXCLUDED_EXTENSIONS: &[&str] = &[
    "css", "scss", "sass", "less", "styl", "html", "htm", "xhtml", "svg", "png", "jpg",
    "jpeg", "gif", "webp", "bmp", "ico", "woff", "woff2", "ttf", "otf", "eot", "mp3",
    "mp4", "wav", "ogg", "webm", "mov", "avi", "pdf", "zip", "gz", "tgz", "tar", "bz2",
    "xz", "7z", "rar", "jar", "war", "class", "so", "dylib", "dll", "exe", "bin", "wasm",
    "o", "a", "obj", "pdb", "map",
];
const NON_CODE_TEXT_EXTENSIONS: &[&str] = &[
    "md", "markdown", "txt", "text", "rst", "adoc", "toml", "json", "jsonc", "json5",
    "yaml", "yml", "ini", "cfg", "conf", "env", "example", "rules", "webmanifest", "sh",
    "ps1", "lock", "code-workspace", "properties", "csv", "tsv", "xml", "plist", "log",
];

/// Return true when an extension belongs to a supported source language.
pub fn is_source_extension(extension: &str) -> bool {
    SOURCE_EXTENSIONS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(extension))
}

/// Return true when an extension is a code language without function parsing.
pub fn is_unsupported_code_extension(extension: &str) -> bool {
    !is_source_extension(extension)
        && !NON_CODE_TEXT_EXTENSIONS
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
        && !EXCLUDED_EXTENSIONS
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(extension))
}

fn is_excluded_extension(extension: &str) -> bool {
    EXCLUDED_EXTENSIONS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(extension))
}

fn file_name(relative: &str) -> &str {
    relative.rsplit('/').next().unwrap_or(relative)
}

fn is_lockfile(relative: &str) -> bool {
    let name = file_name(relative).to_ascii_lowercase();
    name.ends_with(".lock")
        || name.ends_with(".lockb")
        || name.contains(".lock.")
        || name.contains("-lock.")
        || name == "go.sum"
        || name == "npm-shrinkwrap.json"
        || name == "gradle.lockfile"
}

fn is_generated_asset(relative: &str) -> bool {
    let name = file_name(relative).to_ascii_lowercase();
    name.contains(".min.")
        || name.contains("-min.")
        || name.contains(".bundle.")
        || name.contains(".chunk.")
}

const SKIPPED_DIRS: &[&str] = &[
    ".git",
    "node_modules",
    "vendor",
    "dist",
    "target",
    ".astro",
    "storage",
    "bootstrap",
    ".vs",
    ".vscode",
];

/// Current measurements for every tracked file and function.
#[derive(Debug, Default, Clone)]
pub struct ScanResult {
    pub files: BTreeMap<String, usize>,
    pub functions: BTreeMap<String, usize>,
    pub markdown: BTreeMap<String, usize>,
    pub unsupported: BTreeMap<String, usize>,
}

/// One detected function with its 1-based start line and line span.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionSpan {
    pub name: String,
    pub start_line: usize,
    pub lines: usize,
}

/// Detect every function in one source file.
pub fn function_spans(extension: &str, content: &str) -> Vec<FunctionSpan> {
    let lines: Vec<&str> = content.lines().collect();
    function_spans_from_lines(extension, &lines)
}

fn function_spans_from_lines(extension: &str, lines: &[&str]) -> Vec<FunctionSpan> {
    let cleaned = clean_lines(lines, extension);
    let mut spans = Vec::new();
    if extension == "py" {
        collect_python_spans(&cleaned, &mut spans);
    } else {
        collect_brace_spans(&cleaned, extension, &mut spans);
    }
    spans
}

/// Walk the workspace while honoring `.gitignore`, then measure tracked files.
pub fn scan_workspace(
    root: &Path,
    generated: &BTreeMap<String, serde_json::Value>,
) -> ScanResult {
    scan_workspace_filtered(root, generated, None)
}

/// Build an ignore-aware workspace walker shared by check subsystems.
pub(crate) fn workspace_walk(root: &Path) -> Walk {
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(keep_entry);
    builder.build()
}

/// Walk the workspace and optionally restrict scanning to a set of relative paths.
pub fn scan_workspace_filtered(
    root: &Path,
    generated: &BTreeMap<String, serde_json::Value>,
    changed: Option<&BTreeSet<String>>,
) -> ScanResult {
    let generated_paths: BTreeSet<String> = generated
        .keys()
        .map(|key| key.replace('\\', "/"))
        .collect();
    let mut scan = ScanResult::default();
    for entry in workspace_walk(root) {
        let Ok(entry) = entry else { continue };
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let Some(relative) = relative_path(root, entry.path()) else {
            continue;
        };
        if generated_paths.contains(&relative) {
            continue;
        }
        if changed.is_some_and(|paths| !paths.contains(&relative)) {
            continue;
        }
        let Some(extension) = scanned_extension(&relative) else {
            continue;
        };
        let Ok(content) = fs::read_to_string(entry.path()) else {
            continue;
        };
        if content.contains('\0') {
            continue;
        }
        scan_file(&relative, &extension, &content, &mut scan);
    }
    scan
}

/// Return true when a walker entry should be visited.
pub fn keep_entry(entry: &DirEntry) -> bool {
    let is_directory = entry.file_type().is_some_and(|kind| kind.is_dir());
    if !is_directory {
        return true;
    }
    let name = entry.file_name().to_string_lossy();
    !SKIPPED_DIRS.iter().any(|skipped| *skipped == name.as_ref())
}

pub(crate) fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() { None } else { Some(parts.join("/")) }
}

/// Classify a relative path as a measured text file extension, or skip it.
pub(crate) fn scanned_extension(relative: &str) -> Option<String> {
    if is_lockfile(relative) || is_generated_asset(relative) {
        return None;
    }
    let extension = Path::new(relative)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    if extension == "md" || !is_excluded_extension(&extension) {
        Some(extension)
    } else {
        None
    }
}

fn scan_file(relative: &str, extension: &str, content: &str, scan: &mut ScanResult) {
    let lines: Vec<&str> = content.lines().collect();
    if extension == "md" {
        scan.markdown.insert(relative.to_string(), lines.len());
        return;
    }

    let non_blank = lines.iter().filter(|line| !line.trim().is_empty()).count();
    scan.files.insert(relative.to_string(), non_blank);
    if is_source_extension(extension) {
        for span in function_spans_from_lines(extension, &lines) {
            let key = format!("{relative}::{}@{}", span.name, span.start_line);
            scan.functions.insert(key, span.lines);
        }
    } else if is_unsupported_code_extension(extension) {
        *scan.unsupported.entry(extension.to_string()).or_insert(0) += 1;
    }
}

fn collect_brace_spans(cleaned: &[String], extension: &str, spans: &mut Vec<FunctionSpan>) {
    for (index, line) in cleaned.iter().enumerate() {
        if let Some(name) = function_name(line, extension) {
            if let Some(end) = brace_span(cleaned, index) {
                push_span(spans, name, index, end);
            }
        }
    }
}

fn collect_python_spans(cleaned: &[String], spans: &mut Vec<FunctionSpan>) {
    for (index, line) in cleaned.iter().enumerate() {
        let Some(name) = keyword_name(line, "def") else {
            continue;
        };
        let end = python_body_end(cleaned, index, indentation(line));
        push_span(spans, name, index, end);
    }
}

fn push_span(spans: &mut Vec<FunctionSpan>, name: String, start: usize, end: usize) {
    let lines = end.saturating_sub(start);
    if lines > 0 {
        spans.push(FunctionSpan {
            name,
            start_line: start + 1,
            lines,
        });
    }
}

fn brace_span(cleaned: &[String], start: usize) -> Option<usize> {
    let mut depth = 0isize;
    let mut parentheses = 0isize;
    let mut brackets = 0isize;
    let mut opened = false;
    for (index, line) in cleaned.iter().enumerate().skip(start) {
        for character in line.chars() {
            match character {
                '{' => {
                    depth += 1;
                    opened = true;
                }
                '}' if opened => depth -= 1,
                '(' => parentheses += 1,
                ')' => parentheses -= 1,
                '[' => brackets += 1,
                ']' => brackets -= 1,
                ';' if !opened && parentheses <= 0 && brackets <= 0 => return None,
                _ => {}
            }
        }
        if opened && depth <= 0 {
            return Some(index + 1);
        }
    }
    None
}

fn python_body_end(cleaned: &[String], start: usize, base_indent: usize) -> usize {
    let mut end = start + 1;
    for (index, line) in cleaned.iter().enumerate().skip(start + 1) {
        if line.trim().is_empty() { continue; }
        if indentation(line) <= base_indent { return index; }
        end = index + 1;
    }
    end
}

fn indentation(line: &str) -> usize {
    line.chars()
        .take_while(|character| *character == ' ' || *character == '\t')
        .map(|character| if character == '\t' { 4 } else { 1 })
        .sum()
}

fn function_name(line: &str, extension: &str) -> Option<String> {
    if let Some(name) = keyword_name(line, "fn") {
        return Some(name);
    }
    if let Some(name) = keyword_name(line, "function") {
        return Some(name);
    }
    if let Some(name) = arrow_assignment_name(line) {
        return Some(name);
    }
    if matches!(
        extension,
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "astro"
    ) {
        return method_name(line);
    }
    None
}

fn keyword_name(line: &str, keyword: &str) -> Option<String> {
    let start = find_keyword(line, keyword)?;
    let rest = line[start + keyword.len()..].trim_start();
    let rest = rest
        .trim_start_matches(|character: char| character == '*' || character == '&')
        .trim_start();
    let name: String = rest
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .collect();
    if name.is_empty() { None } else { Some(name) }
}

fn find_keyword(line: &str, keyword: &str) -> Option<usize> {
    let mut search_from = 0;
    while let Some(found) = line[search_from..].find(keyword) {
        let index = search_from + found;
        let before = line[..index].chars().next_back();
        let after = line[index + keyword.len()..].chars().next();
        let before_ok = before.is_none_or(|c| !c.is_alphanumeric() && c != '_');
        let after_ok = after.is_none_or(|c| c.is_whitespace() || c == '*' || c == '&');
        if before_ok && after_ok {
            return Some(index);
        }
        search_from = index + keyword.len();
    }
    None
}

fn arrow_assignment_name(line: &str) -> Option<String> {
    if !line.contains("=>") {
        return None;
    }
    let assignment = assignment_index(line)?;
    let lhs = line[..assignment].trim();
    let candidate = lhs.split(':').next().unwrap_or(lhs).trim();
    let rejects = |character: char| {
        matches!(character, '.' | '(' | ')' | '{' | '}' | '[' | ']' | ',')
    };
    if candidate.chars().any(rejects) {
        return None;
    }
    last_identifier(candidate)
}

fn assignment_index(line: &str) -> Option<usize> {
    let bytes = line.as_bytes();
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'=' {
            continue;
        }
        let previous = index.checked_sub(1).and_then(|offset| bytes.get(offset)).copied();
        let next = bytes.get(index + 1).copied();
        let arrow = matches!(next, Some(b'=' | b'>'));
        let comparison = matches!(previous, Some(b'=' | b'!' | b'<' | b'>'));
        if !arrow && !comparison {
            return Some(index);
        }
    }
    None
}

fn last_identifier(text: &str) -> Option<String> {
    let mut current = String::new();
    let mut found = None;
    for character in text.chars() {
        if character.is_alphanumeric() || character == '_' {
            current.push(character);
        } else if !current.is_empty() {
            found = Some(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        found = Some(current);
    }
    found
}

fn method_name(line: &str) -> Option<String> {
    if line.contains("=>") || !line.contains('{') {
        return None;
    }
    let open = line.find('(')?;
    line[open..].find(')')?;
    let head = line[..open].trim();
    let candidate = head.rsplit(|character: char| character.is_whitespace() || character == '*').next()?;
    if is_identifier(candidate) && !is_reserved(candidate) {
        Some(candidate.to_string())
    } else {
        None
    }
}

fn is_identifier(value: &str) -> bool {
    let mut characters = value.chars();
    let Some(first) = characters.next() else {
        return false;
    };
    let valid_first = first.is_alphabetic() || first == '_' || first == '$';
    valid_first
        && characters.all(|character| {
            character.is_alphanumeric() || character == '_' || character == '$'
        })
}

fn is_reserved(value: &str) -> bool {
    matches!(
        value,
        "if" | "for" | "while" | "switch" | "catch" | "return" | "function" | "with"
            | "else" | "do" | "try" | "finally" | "typeof" | "await" | "yield" | "new"
            | "delete" | "void" | "in" | "of" | "instanceof" | "match" | "loop" | "unsafe"
            | "impl" | "struct" | "enum" | "trait" | "mod" | "use"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hundred_line_function(name: &str) -> String {
        format!("function {name}() {{\n{} }}\n", "  value += 1;\n".repeat(98))
    }
    fn assert_over(source: &str, name: &str) {
        let span = function_spans("js", source).into_iter().find(|s| s.name == name).expect("function span");
        assert_eq!(span.lines, 100);
        assert!(span.lines > 80, "{name} must be OVER");
    }
    #[test]
    fn detects_functions_after_regex_literals_isolated() {
        let a = format!("const a = text.replace(/'/g, \"\");\n{}", hundred_line_function("fnA"));
        let b = format!("const b = text.replace(/[\"']/g, \"\");\n{}", hundred_line_function("fnB"));
        let c = format!("function c(s) {{ return /'/g.test(s); }}\n{}", hundred_line_function("fnC"));
        assert_over(&a, "fnA");
        assert_over(&b, "fnB");
        assert_over(&c, "fnC");
    }
    #[test]
    fn detects_functions_after_regex_literals_combined() {
        let source = format!(
            "const a = text.replace(/'/g, \"\");\n{}\
             const b = text.replace(/[\"']/g, \"\");\n{}\
             function c(s) {{ return /'/g.test(s); }}\n{}",
            hundred_line_function("fnA"), hundred_line_function("fnB"), hundred_line_function("fnC")
        );
        for name in ["fnA", "fnB", "fnC"] { assert_over(&source, name); }
    }
    #[test]
    fn handles_regex_escapes_and_character_classes() {
        let line = "const c = text.replace(/['\"\\/\\\\]/g, \"\");\n";
        assert_over(&format!("{line}{}", hundred_line_function("fnEsc")), "fnEsc");
    }
}
