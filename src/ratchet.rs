use std::collections::BTreeMap;

use serde_json::Value;

use crate::models::{Caps, Config, Limits, Scope, Violation, ViolationKind};
use crate::scanner::ScanResult;

/// Compare current measurements against limits and grandfathered caps.
pub fn evaluate(config: &Config, scan: &ScanResult) -> Vec<Violation> {
    let mut violations = Vec::new();
    compare(
        &mut violations,
        Scope::File,
        &scan.files,
        &config.caps.files,
        config.limits.max_file_lines,
    );
    compare(
        &mut violations,
        Scope::Function,
        &scan.functions,
        &config.caps.functions,
        config.limits.max_function_lines,
    );
    compare(
        &mut violations,
        Scope::Markdown,
        &scan.markdown,
        &config.caps.markdown,
        config.limits.max_markdown_lines,
    );
    violations
}

fn compare(
    violations: &mut Vec<Violation>,
    scope: Scope,
    current: &BTreeMap<String, usize>,
    caps: &BTreeMap<String, usize>,
    limit: usize,
) {
    for (key, &count) in current {
        match caps.get(key) {
            Some(&cap) if count > cap => violations.push(Violation::new(
                ViolationKind::Grew,
                scope,
                key.clone(),
                Some(count),
                Some(cap),
                limit,
            )),
            Some(&cap) if count <= limit => violations.push(Violation::new(
                ViolationKind::Stale,
                scope,
                key.clone(),
                Some(count),
                Some(cap),
                limit,
            )),
            None if count > limit => violations.push(Violation::new(
                ViolationKind::New,
                scope,
                key.clone(),
                Some(count),
                None,
                limit,
            )),
            _ => {}
        }
    }
    for (key, &cap) in caps {
        if !current.contains_key(key) {
            violations.push(Violation::new(
                ViolationKind::Stale,
                scope,
                key.clone(),
                None,
                Some(cap),
                limit,
            ));
        }
    }
}

/// Build a fresh baseline from the current scan, ignoring everything within limits.
pub fn baseline_from_scan(
    scan: &ScanResult,
    generated: BTreeMap<String, Value>,
    limits: Limits,
) -> Config {
    let caps = Caps {
        files: over_limit(&scan.files, limits.max_file_lines),
        functions: over_limit(&scan.functions, limits.max_function_lines),
        markdown: over_limit(&scan.markdown, limits.max_markdown_lines),
    };
    Config {
        limits,
        caps,
        generated,
    }
}

fn over_limit(entries: &BTreeMap<String, usize>, limit: usize) -> BTreeMap<String, usize> {
    entries
        .iter()
        .filter(|(_, count)| **count > limit)
        .map(|(key, count)| (key.clone(), *count))
        .collect()
}
