/// Syntax-aware line cleaning shared by the scanner.
///
/// Removes comments and blank-string content while preserving the structure
/// that function detectors need (braces, keywords, indentation, and
/// Python indentation for multiline strings).
pub fn clean_lines(lines: &[&str], extension: &str) -> Vec<String> {
    let js_like = matches!(
        extension,
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "astro"
    );
    let mut cleaner = Cleaner {
        block_comment: false,
        quote: None,
        triple: None,
        regex: false,
        regex_class: false,
        regex_allowed: true,
        allow_lifetime: extension == "rs",
        slash_comments: extension != "py",
        regex_literals: js_like,
        allow_triple: extension == "py",
    };
    lines
        .iter()
        .map(|line| cleaner.clean_line(line))
        .collect()
}

const REGEX_KEYWORDS: &[&str] = &[
    "return", "throw", "case", "in", "of", "typeof", "void", "delete", "new", "await", "yield",
];

#[derive(Debug)]
struct Cleaner {
    block_comment: bool,
    quote: Option<char>,
    triple: Option<char>,
    regex: bool,
    regex_class: bool,
    regex_allowed: bool,
    allow_lifetime: bool,
    slash_comments: bool,
    regex_literals: bool,
    allow_triple: bool,
}

impl Cleaner {
    fn clean_line(&mut self, line: &str) -> String {
        let characters: Vec<char> = line.chars().collect();
        let mut cleaned = String::with_capacity(line.len());
        let mut word = String::new();
        let mut index = 0;
        while index < characters.len() {
            if self.block_comment {
                index = self.block_comment_step(&characters, index);
                continue;
            }
            if let Some(quote) = self.triple {
                index = self.triple_step(&characters, index, quote, &mut cleaned);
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
            index = self.normal_step(&characters, index, &mut cleaned, &mut word);
        }
        finish_word(&mut self.regex_allowed, &mut word);
        if self.regex {
            self.regex = false;
            self.regex_class = false;
            self.regex_allowed = false;
        }
        cleaned
    }

    fn normal_step(
        &mut self,
        characters: &[char],
        index: usize,
        cleaned: &mut String,
        word: &mut String,
    ) -> usize {
        let current = characters[index];
        if self.slash_comments && current == '/' && characters.get(index + 1) == Some(&'/') {
            return characters.len();
        }
        if self.slash_comments && current == '/' && characters.get(index + 1) == Some(&'*') {
            self.block_comment = true;
            return index + 2;
        }
        if current == '/' && self.regex_literals {
            finish_word(&mut self.regex_allowed, word);
            if self.regex_allowed {
                self.regex = true;
                self.regex_class = false;
                return index + 1;
            }
        }
        if current == '#' && characters.get(index + 1) != Some(&'[') {
            return characters.len();
        }
        if self.starts_triple_quote(characters, index, current) {
            finish_word(&mut self.regex_allowed, word);
            self.triple = Some(current);
            self.regex_allowed = false;
            return index + 3;
        }
        if current == '"' || current == '`' {
            finish_word(&mut self.regex_allowed, word);
            self.quote = Some(current);
            self.regex_allowed = false;
            return index + 1;
        }
        if current == '\'' {
            return self.single_quote_step(characters, index, cleaned, word);
        }
        if current.is_alphanumeric() || current == '_' || current == '$' {
            word.push(current);
            cleaned.push(current);
            return index + 1;
        }
        if current.is_whitespace() {
            finish_word(&mut self.regex_allowed, word);
            cleaned.push(current);
            return index + 1;
        }
        finish_word(&mut self.regex_allowed, word);
        self.regex_allowed = is_regex_operator(current);
        cleaned.push(current);
        index + 1
    }

    fn starts_triple_quote(&self, characters: &[char], index: usize, current: char) -> bool {
        self.allow_triple
            && (current == '"' || current == '\'')
            && characters.get(index + 1) == Some(&current)
            && characters.get(index + 2) == Some(&current)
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

    fn block_comment_step(&mut self, characters: &[char], index: usize) -> usize {
        if characters[index] == '*' && characters.get(index + 1) == Some(&'/') {
            self.block_comment = false;
            index + 2
        } else {
            index + 1
        }
    }

    fn quote_step(
        &mut self,
        characters: &[char],
        index: usize,
        quote: char,
        cleaned: &mut String,
    ) -> usize {
        let current = characters[index];
        if current == '\\' {
            return (index + 2).min(characters.len());
        }
        if current == quote {
            self.quote = None;
            self.regex_allowed = false;
            cleaned.push_str("\"\"");
            return index + 1;
        }
        index + 1
    }

    fn triple_step(
        &mut self,
        characters: &[char],
        index: usize,
        quote: char,
        cleaned: &mut String,
    ) -> usize {
        let current = characters[index];
        if current == '\\' {
            return (index + 2).min(characters.len());
        }
        if current == quote
            && characters.get(index + 1) == Some(&quote)
            && characters.get(index + 2) == Some(&quote)
        {
            self.triple = None;
            self.regex_allowed = false;
            return index + 3;
        }
        if current.is_whitespace() {
            cleaned.push(current);
        }
        index + 1
    }

    fn regex_step(&mut self, characters: &[char], index: usize, cleaned: &mut String) -> usize {
        let current = characters[index];
        if current == '\\' {
            return (index + 2).min(characters.len());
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
