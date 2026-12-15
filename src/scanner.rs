use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use ignore::{DirEntry, WalkBuilder};

const SOURCE_EXTENSIONS: &[&str] = &["rs", "php", "ts", "tsx", "js", "jsx", "astro", "py"];

/// Return true when an extension belongs to a supported source language.
pub fn is_source_extension(extension: &str) -> bool {
    SOURCE_EXTENSIONS
        .iter()
        .any(|candidate| candidate.eq_ignore_ascii_case(extension))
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
    let cleaned = clean_lines(lines, extension == "rs");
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
    let mut builder = WalkBuilder::new(root);
    builder
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .require_git(false)
        .follow_links(false)
        .filter_entry(keep_entry);

    let generated_paths: BTreeSet<String> = generated
        .keys()
        .map(|key| key.replace('\\', "/"))
        .collect();
    let mut scan = ScanResult::default();
    for entry in builder.build() {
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
        let Some(extension) = file_extension(&relative) else {
            continue;
        };
        let Ok(content) = fs::read_to_string(entry.path()) else {
            continue;
        };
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

fn relative_path(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for component in relative.components() {
        parts.push(component.as_os_str().to_string_lossy().into_owned());
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

fn file_extension(relative: &str) -> Option<String> {
    let extension = Path::new(relative)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    if extension == "md" || is_source_extension(&extension) {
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
    for span in function_spans_from_lines(extension, &lines) {
        scan.functions.insert(
            format!("{relative}::{}@{}", span.name, span.start_line),
            span.lines,
        );
    }
}

fn collect_brace_spans(cleaned: &[String], extension: &str, spans: &mut Vec<FunctionSpan>) {
    for (index, line) in cleaned.iter().enumerate() {
        let Some(name) = function_name(line, extension) else {
            continue;
        };
        if let Some(end) = brace_span(cleaned, index) {
            push_span(spans, name, index, end);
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
        if line.trim().is_empty() {
            continue;
        }
        if indentation(line) <= base_indent {
            return index;
        }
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
    if matches!(extension, "js" | "jsx" | "ts" | "tsx" | "astro") {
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
        let before_ok = line[..index]
            .chars()
            .next_back()
            .is_none_or(|character| !character.is_alphanumeric() && character != '_');
        let after_ok = line[index + keyword.len()..]
            .chars()
            .next()
            .is_none_or(|character| {
                character.is_whitespace() || character == '*' || character == '&'
            });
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
        let previous = index
            .checked_sub(1)
            .and_then(|offset| bytes.get(offset))
            .copied();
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
    let candidate = head
        .rsplit(|character: char| character.is_whitespace() || character == '*')
        .next()?;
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
        "if" | "for"
            | "while"
            | "switch"
            | "catch"
            | "return"
            | "function"
            | "with"
            | "else"
            | "do"
            | "try"
            | "finally"
            | "typeof"
            | "await"
            | "yield"
            | "new"
            | "delete"
            | "void"
            | "in"
            | "of"
            | "instanceof"
            | "match"
            | "loop"
            | "unsafe"
            | "impl"
            | "struct"
            | "enum"
            | "trait"
            | "mod"
            | "use"
    )
}

fn clean_lines(lines: &[&str], allow_lifetime: bool) -> Vec<String> {
    let mut cleaner = Cleaner {
        block_comment: false,
        quote: None,
        allow_lifetime,
    };
    lines
        .iter()
        .map(|line| cleaner.clean_line(line))
        .collect()
}

#[derive(Debug, Default)]
struct Cleaner {
    block_comment: bool,
    quote: Option<char>,
    allow_lifetime: bool,
}

impl Cleaner {
    fn clean_line(&mut self, line: &str) -> String {
        let characters: Vec<char> = line.chars().collect();
        let mut cleaned = String::with_capacity(line.len());
        let mut index = 0;
        while index < characters.len() {
            let current = characters[index];
            if self.block_comment {
                if current == '*' && characters.get(index + 1) == Some(&'/') {
                    self.block_comment = false;
                    index += 2;
                } else {
                    index += 1;
                }
                continue;
            }
            if let Some(quote) = self.quote {
                if current == '\\' {
                    index += 2;
                } else if current == quote {
                    self.quote = None;
                    cleaned.push_str("\"\"");
                    index += 1;
                } else {
                    index += 1;
                }
                continue;
            }
            if current == '/' && characters.get(index + 1) == Some(&'/') {
                break;
            }
            if current == '/' && characters.get(index + 1) == Some(&'*') {
                self.block_comment = true;
                index += 2;
                continue;
            }
            if current == '#' && characters.get(index + 1) != Some(&'[') {
                break;
            }
            if current == '"' || current == '`' {
                self.quote = Some(current);
                index += 1;
                continue;
            }
            if current == '\'' {
                if self.allow_lifetime && !is_char_literal(&characters, index) {
                    cleaned.push(current);
                } else {
                    self.quote = Some(current);
                }
                index += 1;
                continue;
            }
            cleaned.push(current);
            index += 1;
        }
        cleaned
    }
}

fn is_char_literal(characters: &[char], start: usize) -> bool {
    match characters.get(start + 1) {
        Some('\\') => {
            let mut index = start + 2;
            while index < characters.len() {
                if characters[index] == '\'' {
                    return true;
                }
                index += 1;
            }
            false
        }
        Some(_) => characters.get(start + 2) == Some(&'\''),
        None => false,
    }
}
