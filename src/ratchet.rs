use std::collections::BTreeMap;

use serde_json::Value;

use crate::diagnostics::Diagnostic;
use crate::models::{
    Caps, Config, Finding, Limits, Scope, Violation, ViolationKind, CONFIG_FILE,
};
use crate::scanner::ScanResult;

/// One existing cap that grew between two baselines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapRaise {
    pub scope: Scope,
    pub key: String,
    pub previous: usize,
    pub current: usize,
}

impl CapRaise {
    /// Build the terse `ratchet_raise` finding emitted by `check`.
    pub fn finding(&self) -> Finding {
        Finding::new("RATCHET RAISE", Some(CONFIG_FILE.to_string()), self.detail())
            .with_diagnostic(Diagnostic::new(
                CONFIG_FILE,
                1,
                "ratchet_raise",
                self.current,
                self.previous,
                format!(
                    "cap raised for {}; revert or obtain owner approval",
                    self.key
                ),
            ))
    }

    fn detail(&self) -> String {
        format!(
            "{} cap for {} raised from {} to {} lines",
            scope_name(self.scope),
            self.key,
            self.previous,
            self.current
        )
    }

    fn refusal_detail(&self) -> String {
        format!("{} ({} → {})", self.key, self.previous, self.current)
    }
}

/// Compare two baselines and return every existing cap that was increased.
pub fn cap_raises(previous: &Config, current: &Config) -> Vec<CapRaise> {
    let mut raises = Vec::new();
    collect_raises(
        &mut raises,
        Scope::File,
        &previous.caps.files,
        &current.caps.files,
    );
    collect_raises(
        &mut raises,
        Scope::Function,
        &previous.caps.functions,
        &current.caps.functions,
    );
    collect_raises(
        &mut raises,
        Scope::Markdown,
        &previous.caps.markdown,
        &current.caps.markdown,
    );
    raises
}

/// Build a refusal message when `baseline` would raise an existing cap.
pub fn raise_refusal(previous: &Config, current: &Config) -> Option<String> {
    let raises = cap_raises(previous, current);
    if raises.is_empty() {
        return None;
    }
    let details: Vec<String> = raises.iter().map(CapRaise::refusal_detail).collect();
    Some(format!(
        "refusing to raise {} cap(s): {}; pass --allow-raise to override",
        raises.len(),
        details.join(", ")
    ))
}

fn collect_raises(
    raises: &mut Vec<CapRaise>,
    scope: Scope,
    previous: &BTreeMap<String, usize>,
    current: &BTreeMap<String, usize>,
) {
    for (key, &old) in previous {
        let Some(&new) = current.get(key) else {
            continue;
        };
        if new > old {
            raises.push(CapRaise {
                scope,
                key: key.clone(),
                previous: old,
                current: new,
            });
        }
    }
}

fn scope_name(scope: Scope) -> &'static str {
    match scope {
        Scope::File => "file",
        Scope::Function => "function",
        Scope::Markdown => "markdown",
    }
}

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
