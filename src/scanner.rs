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

/// Walk the workspace and optionally restrict scanning to a set of relative paths.
pub fn scan_workspace_filtered(
    root: &Path,
    generated: &BTreeMap<String, serde_json::Value>,
    changed: Option<&BTreeSet<String>>,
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
        if changed.is_some_and(|paths| !paths.contains(&relative)) {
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
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    if parts.is_empty() { None } else { Some(parts.join("/")) }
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
        let key = format!("{relative}::{}@{}", span.name, span.start_line);
        scan.functions.insert(key, span.lines);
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

fn clean_lines(lines: &[&str], extension: &str) -> Vec<String> {
    let mut cleaner = Cleaner {
        block_comment: false,
        quote: None,
        regex: false,
        regex_class: false,
        regex_allowed: true,
        allow_lifetime: extension == "rs",
        regex_literals: matches!(extension, "js" | "jsx" | "ts" | "tsx" | "astro"),
    };
    lines.iter().map(|line| cleaner.clean_line(line)).collect()
}

const REGEX_KEYWORDS: &[&str] = &[
    "return", "throw", "case", "in", "of", "typeof", "void", "delete", "new", "await", "yield",
];

#[derive(Debug)]
struct Cleaner {
    block_comment: bool,
    quote: Option<char>,
    regex: bool,
    regex_class: bool,
    regex_allowed: bool,
    allow_lifetime: bool,
    regex_literals: bool,
}

impl Cleaner {
    fn clean_line(&mut self, line: &str) -> String {
        let characters: Vec<char> = line.chars().collect();
        let mut cleaned = String::with_capacity(line.len());
        let mut word = String::new();
        let mut index = 0;
        while index < characters.len() {
            let current = characters[index];
            if self.block_comment {
                index = self.block_comment_step(&characters, index);
                continue;
            }
            if let Some(quote) = self.quote {
                index = self.quote_step(&characters, index, quote, &mut cleaned);
                continue;
            }
            if self.regex {
                index = self.regex_step(&characters, index, &mut cleaned);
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
            if current == '/' && self.regex_literals {
                finish_word(&mut self.regex_allowed, &mut word);
                if self.regex_allowed {
                    self.regex = true;
                    self.regex_class = false;
                    index += 1;
                    continue;
                }
            }
            if current == '#' && characters.get(index + 1) != Some(&'[') {
                break;
            }
            if current == '"' || current == '`' {
                finish_word(&mut self.regex_allowed, &mut word);
                self.quote = Some(current);
                self.regex_allowed = false;
                index += 1;
                continue;
            }
            if current == '\'' {
                index = self.single_quote_step(&characters, index, &mut cleaned, &mut word);
                continue;
            }
            if current.is_alphanumeric() || current == '_' || current == '$' {
                word.push(current);
                cleaned.push(current);
                index += 1;
                continue;
            }
            if current.is_whitespace() {
                finish_word(&mut self.regex_allowed, &mut word);
                cleaned.push(current);
                index += 1;
                continue;
            }
            finish_word(&mut self.regex_allowed, &mut word);
            self.regex_allowed = is_regex_operator(current);
            cleaned.push(current);
            index += 1;
        }
        finish_word(&mut self.regex_allowed, &mut word);
        if self.regex {
            self.regex = false;
            self.regex_class = false;
            self.regex_allowed = false;
        }
        cleaned
    }

    fn block_comment_step(&mut self, characters: &[char], index: usize) -> usize {
        if characters[index] == '*' && characters.get(index + 1) == Some(&'/') {
            self.block_comment = false;
            index + 2
        } else {
            index + 1
        }
    }

    fn quote_step(&mut self, characters: &[char], index: usize, quote: char, cleaned: &mut String) -> usize {
        let current = characters[index];
        if current == '\\' {
            return index + 2;
        }
        if current == quote {
            self.quote = None;
            self.regex_allowed = false;
            cleaned.push_str("\"\"");
            return index + 1;
        }
        index + 1
    }

    fn single_quote_step(
        &mut self,
        characters: &[char],
        index: usize,
        cleaned: &mut String,
        word: &mut String,
    ) -> usize {
        finish_word(&mut self.regex_allowed, word);
        if self.allow_lifetime && !is_char_literal(characters, index) {
            cleaned.push('\'');
        } else {
            self.quote = Some('\'');
            self.regex_allowed = false;
        }
        index + 1
    }

    fn regex_step(&mut self, characters: &[char], index: usize, cleaned: &mut String) -> usize {
        let current = characters[index];
        if current == '\\' {
            return index + 2;
        }
        if self.regex_class {
            if current == ']' {
                self.regex_class = false;
            }
            return index + 1;
        }
        match current {
            '[' => {
                self.regex_class = true;
                index + 1
            }
            '/' => {
                self.regex = false;
                self.regex_allowed = false;
                cleaned.push_str("\"\"");
                index + 1
            }
            _ => index + 1,
        }
    }
}

fn finish_word(regex_allowed: &mut bool, word: &mut String) {
    if word.is_empty() {
        return;
    }
    *regex_allowed = REGEX_KEYWORDS.contains(&word.as_str());
    word.clear();
}

fn is_regex_operator(character: char) -> bool {
    matches!(
        character,
        '(' | '[' | '{' | ',' | ';' | '=' | ':' | '!' | '?' | '+' | '-' | '*' | '%' | '&'
            | '|' | '^' | '~'
    )
}

fn is_char_literal(characters: &[char], start: usize) -> bool {
    match characters.get(start + 1) {
        Some('\\') => characters[start + 2..].contains(&'\''),
        Some(_) => characters.get(start + 2) == Some(&'\''),
        None => false,
    }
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
