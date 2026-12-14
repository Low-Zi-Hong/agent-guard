use std::collections::{BTreeMap, HashSet};
use std::env;
use std::fs;
use std::path::Path;
use std::process;

const CONFIG_FILE: &str = ".file-sizes.json";
const MAX_FILE: usize = 600;
const MAX_FUNC: usize = 80;
const MAX_MD: usize = 150;

#[derive(Default)]
struct Baseline {
    files: BTreeMap<String, usize>,
    functions: BTreeMap<String, usize>,
    markdown: BTreeMap<String, usize>,
    generated: HashSet<String>,
}

fn is_ignored_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "node_modules" | "vendor" | "dist" | ".astro"
            | "storage" | "bootstrap" | ".vs" | ".vscode" | "target"
    )
}

fn walk_repo(dir: &Path, root: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        if path.is_dir() {
            if !is_ignored_dir(&name) {
                walk_repo(&path, root, out);
            }
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn strip_line_noise(line: &str) -> String {
    let no_comment = line.split("//").next().unwrap_or("").split('#').next().unwrap_or("");
    let mut out = String::with_capacity(no_comment.len());
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in no_comment.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q { quote = None; }
        } else if ch == '"' || ch == '\'' || ch == '`' {
            quote = Some(ch);
            out.push_str("\"\"");
        } else {
            out.push(ch);
        }
    }
    out
}

fn extract_fn_name(clean: &str) -> Option<String> {
    if let Some(idx) = clean.find("function ") {
        let rest = clean[idx + 9..].trim_start();
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !name.is_empty() { return Some(name); }
    }
    if let Some(idx) = clean.find("fn ") {
        let rest = clean[idx + 3..].trim_start();
        let name: String = rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if !name.is_empty() { return Some(name); }
    }
    if clean.contains("=>") && clean.contains('=') {
        let lhs = clean.split('=').next()?.trim();
        let name = lhs.split_whitespace().last()?;
        if name.chars().all(|c| c.is_alphanumeric() || c == '_') && !name.is_empty() {
            return Some(name.to_string());
        }
    }
    None
}

fn scan_functions(rel: &str, lines: &[&str], out: &mut BTreeMap<String, usize>) {
    let mut in_block_comment = false;
    for (i, raw) in lines.iter().enumerate() {
        if in_block_comment {
            if raw.contains("*/") { in_block_comment = false; }
            continue;
        }
        if raw.contains("/*") && !raw.contains("*/") {
            in_block_comment = true;
            continue;
        }
        let clean = strip_line_noise(raw);
        let Some(name) = extract_fn_name(&clean) else { continue };
        if !clean.contains('{') { continue; }

        let mut depth: isize = 0;
        let mut end = i;
        for (j, scan_raw) in lines.iter().enumerate().skip(i) {
            for ch in strip_line_noise(scan_raw).chars() {
                if ch == '{' { depth += 1; } else if ch == '}' { depth -= 1; }
            }
            end = j;
            if depth <= 0 { break; }
        }
        out.insert(format!("{rel}::{name}@{}", i + 1), end - i + 1);
    }
}

fn scan_current(generated: &HashSet<String>) -> Baseline {
    let root = env::current_dir().expect("Failed to read current dir");
    let mut paths = Vec::new();
    walk_repo(&root, &root, &mut paths);
    paths.sort();

    let mut data = Baseline::default();
    for rel in paths {
        if generated.contains(&rel) { continue; }
        let ext = Path::new(&rel).extension().and_then(|s| s.to_str()).unwrap_or("");
        let Ok(content) = fs::read_to_string(&rel) else { continue };
        let lines: Vec<&str> = content.lines().collect();

        if ext.eq_ignore_ascii_case("md") {
            data.markdown.insert(rel, lines.len());
        } else if matches!(ext, "php" | "ts" | "tsx" | "js" | "jsx" | "astro" | "rs") {
            let non_blank = lines.iter().filter(|l| !l.trim().is_empty()).count();
            data.files.insert(rel.clone(), non_blank);
            scan_functions(&rel, &lines, &mut data.functions);
        }
    }
    data
}

fn format_map(map: &BTreeMap<String, usize>) -> String {
    if map.is_empty() { return "{}".to_string(); }
    let items: Vec<String> = map.iter().map(|(k, v)| format!("      \"{k}\": {v}")).collect();
    format!("{{\n{}\n    }}", items.join(",\n"))
}

fn save_baseline(b: &Baseline) {
    let gen: Vec<String> = b.generated.iter().map(|k| format!("    \"{k}\": \"generated\"")).collect();
    let gen_block = if gen.is_empty() { "{}".to_string() } else { format!("{{\n{}\n  }}", gen.join(",\n")) };
    let json = format!(
        "{{\n  \"limits\": {{ \"maxFileLines\": {MAX_FILE}, \"maxFunctionLines\": {MAX_FUNC}, \"maxMarkdownLines\": {MAX_MD} }},\n  \"caps\": {{\n    \"files\": {},\n    \"functions\": {},\n    \"markdown\": {}\n  }},\n  \"generated\": {gen_block}\n}}\n",
        format_map(&b.files), format_map(&b.functions), format_map(&b.markdown)
    );
    fs::write(CONFIG_FILE, json).expect("Failed to write .file-sizes.json");
}

fn load_baseline() -> Baseline {
    let raw = fs::read_to_string(CONFIG_FILE).unwrap_or_else(|_| {
        eprintln!("Missing {CONFIG_FILE}. Run with --init-baseline first.");
        process::exit(1);
    });
    let mut b = Baseline::default();
    let mut section = "";
    for line in raw.lines().map(str::trim) {
        if line.starts_with("\"files\":") { section = "files"; continue; }
        if line.starts_with("\"functions\":") { section = "functions"; continue; }
        if line.starts_with("\"markdown\":") { section = "markdown"; continue; }
        if line.starts_with("\"generated\":") { section = "generated"; continue; }
        if line.starts_with('}') { section = ""; continue; }

        if let Some((k_part, v_part)) = line.split_once(':') {
            let key = k_part.trim().trim_matches('"').to_string();
            let val_str = v_part.trim().trim_end_matches(',').trim();
            if section == "generated" {
                b.generated.insert(key);
            } else if let Ok(val) = val_str.parse::<usize>() {
                match section {
                    "files" => { b.files.insert(key, val); }
                    "functions" => { b.functions.insert(key, val); }
                    "markdown" => { b.markdown.insert(key, val); }
                    _ => {}
                }
            }
        }
    }
    b
}

fn check_section(label: &str, cur: &BTreeMap<String, usize>, caps: &BTreeMap<String, usize>, limit: usize, errs: &mut Vec<String>) {
    for (k, &count) in cur {
        match caps.get(k) {
            None if count > limit => errs.push(format!("[NEW {label}] {k}: {count} lines (limit: {limit})")),
            Some(&cap) if count > cap => errs.push(format!("[GREW {label}] {k}: {count} lines (cap: {cap})")),
            _ => {}
        }
    }
    for (k, &cap) in caps {
        match cur.get(k) {
            None => errs.push(format!("[STALE CAP {label}] {k} deleted (cap was {cap}); remove from {CONFIG_FILE}")),
            Some(&c) if c <= limit => errs.push(format!("[STALE CAP {label}] {k} shrunk to {c} (<= {limit}); remove from {CONFIG_FILE}")),
            _ => {}
        }
    }
}

fn main() {
    let init = env::args().any(|a| a == "--init-baseline");
    if init {
        let existing = if Path::new(CONFIG_FILE).exists() { load_baseline() } else { Baseline::default() };
        let cur = scan_current(&existing.generated);
        let next = Baseline {
            files: cur.files.into_iter().filter(|(_, v)| *v > MAX_FILE).collect(),
            functions: cur.functions.into_iter().filter(|(_, v)| *v > MAX_FUNC).collect(),
            markdown: cur.markdown.into_iter().filter(|(_, v)| *v > MAX_MD).collect(),
            generated: existing.generated,
        };
        save_baseline(&next);
        println!("Initialized {CONFIG_FILE} -> files: {}, functions: {}, markdown: {}", next.files.len(), next.functions.len(), next.markdown.len());
        return;
    }

    let baseline = load_baseline();
    let cur = scan_current(&baseline.generated);
    let mut errs = Vec::new();
    check_section("FILE", &cur.files, &baseline.files, MAX_FILE, &mut errs);
    check_section("FUNC", &cur.functions, &baseline.functions, MAX_FUNC, &mut errs);
    check_section("MD", &cur.markdown, &baseline.markdown, MAX_MD, &mut errs);

    if !errs.is_empty() {
        eprintln!("File size ratchet failed ({} issue(s)):", errs.len());
        for e in errs { eprintln!("  - {e}"); }
        process::exit(1);
    }
    println!("File size ratchet passed.");
}