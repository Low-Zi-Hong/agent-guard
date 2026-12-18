use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::diagnostics::Diagnostic;
use crate::models::{
    AgentGuardConfig, AppConfig, Finding, SpecMirrorMode, CLAUDE_FILE, CLAUDE_POINTER,
};
use crate::scanner::is_source_extension;

/// One architecture policy failure produced outside the size ratchet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyViolation {
    pub rule: &'static str,
    pub path: String,
    pub message: String,
    pub diagnostic: Option<Diagnostic>,
}

impl PolicyViolation {
    pub fn new(
        rule: &'static str,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            rule,
            path: path.into(),
            message: message.into(),
            diagnostic: None,
        }
    }

    /// Attach terse text-contract fields to this violation.
    pub fn with_diagnostic(mut self, diagnostic: Diagnostic) -> Self {
        self.diagnostic = Some(diagnostic);
        self
    }

    /// Convert the policy violation into a structured check finding.
    pub fn finding(&self) -> Finding {
        let finding = Finding::new(
            self.rule,
            Some(self.path.clone()),
            self.message.clone(),
        );
        match &self.diagnostic {
            Some(diagnostic) => finding.with_diagnostic(diagnostic.clone()),
            None => finding,
        }
    }
}

/// Errors fail the check; warnings are reported but do not change the exit code.
#[derive(Debug, Default)]
pub struct PolicyReport {
    pub errors: Vec<PolicyViolation>,
    pub warnings: Vec<PolicyViolation>,
}

impl PolicyReport {
    pub fn push_error(&mut self, violation: PolicyViolation) {
        self.errors.push(violation);
    }

    pub fn push_warning(&mut self, violation: PolicyViolation) {
        self.warnings.push(violation);
    }
}

/// Run every architecture policy check and collect all findings.
pub fn run_policy_checks(
    root: &Path,
    config: &AgentGuardConfig,
    changed: Option<&BTreeSet<String>>,
) -> PolicyReport {
    let apps = config.effective_apps();
    let mut report = PolicyReport::default();
    check_claude_pointer(root, config.enforce_claude_pointer, changed, &mut report);
    check_source_markdown(root, &apps, config.forbid_md_in_src, changed, &mut report);
    check_spec_mirrors(root, &apps, config.spec_mirror_mode, changed, &mut report);
    check_handoff(root, config.enforce_handoff, changed, &mut report);
    report
}

fn is_selected(changed: Option<&BTreeSet<String>>, relative: &str) -> bool {
    changed.is_none_or(|paths| paths.contains(relative))
}

fn check_claude_pointer(
    root: &Path,
    enabled: bool,
    changed: Option<&BTreeSet<String>>,
    report: &mut PolicyReport,
) {
    if !enabled || !is_selected(changed, CLAUDE_FILE) {
        return;
    }
    let path = root.join(CLAUDE_FILE);
    let diagnostic = Diagnostic::new(
        CLAUDE_FILE,
        1,
        "claude_pointer",
        0,
        1,
        "write the exact one-line pointer to CLAUDE.md",
    );
    match fs::read_to_string(&path) {
        Ok(contents) if contents.trim() == CLAUDE_POINTER => {}
        Ok(_) => report.push_error(
            PolicyViolation::new(
                "CLAUDE",
                CLAUDE_FILE,
                format!("must contain exactly one line: {CLAUDE_POINTER}"),
            )
            .with_diagnostic(diagnostic),
        ),
        Err(_) => report.push_error(
            PolicyViolation::new(
                "CLAUDE",
                CLAUDE_FILE,
                format!("missing required pointer: {CLAUDE_POINTER}"),
            )
            .with_diagnostic(diagnostic),
        ),
    }
}

fn check_source_markdown(
    root: &Path,
    apps: &[AppConfig],
    enabled: bool,
    changed: Option<&BTreeSet<String>>,
    report: &mut PolicyReport,
) {
    if !enabled {
        return;
    }
    for app in apps {
        let source_dir = app.source_dir(root);
        let mut files = Vec::new();
        if let Err(error) = collect_files(&source_dir, &mut files) {
            let label = display_path(root, &source_dir);
            report.push_error(
                PolicyViolation::new("SRC", label.clone(), error).with_diagnostic(
                    Diagnostic::new(
                        label,
                        1,
                        "src_error",
                        0,
                        1,
                        "fix source directory access and rerun",
                    ),
                ),
            );
            continue;
        }
        files.sort();
        for file in files {
            let display = display_path(root, &file);
            if !is_selected(changed, &display) {
                continue;
            }
            if is_markdown(&file) {
                report.push_error(
                    PolicyViolation::new(
                        "SRC",
                        display.clone(),
                        "Markdown is not allowed in source directories",
                    )
                    .with_diagnostic(Diagnostic::new(
                        display,
                        1,
                        "md_in_src",
                        1,
                        0,
                        "move markdown out of source directory",
                    )),
                );
            }
        }
    }
}

fn check_spec_mirrors(
    root: &Path,
    apps: &[AppConfig],
    mode: SpecMirrorMode,
    changed: Option<&BTreeSet<String>>,
    report: &mut PolicyReport,
) {
    if mode == SpecMirrorMode::Off {
        return;
    }
    let strict = mode == SpecMirrorMode::Error;
    for app in apps {
        let source_dir = app.source_dir(root);
        let spec_dir = app.spec_path(root);
        let mut files = Vec::new();
        if let Err(error) = collect_files(&source_dir, &mut files) {
            let label = display_path(root, &source_dir);
            let violation = PolicyViolation::new("SPEC", label.clone(), error).with_diagnostic(
                Diagnostic::new(
                    label,
                    1,
                    "spec_error",
                    0,
                    1,
                    "fix source directory access and rerun",
                ),
            );
            push_spec(report, strict, violation);
            continue;
        }
        files.sort();
        for file in files {
            let display = display_path(root, &file);
            if !is_selected(changed, &display) || !is_primary_source(&file) {
                continue;
            }
            let Ok(relative) = file.strip_prefix(&source_dir) else {
                continue;
            };
            let mirror = spec_dir.join(relative).with_extension("md");
            if !mirror.exists() {
                let mirror_display = display_path(root, &mirror);
                let violation = PolicyViolation::new(
                    "SPEC",
                    display.clone(),
                    format!("missing mirrored spec {mirror_display}"),
                )
                .with_diagnostic(Diagnostic::new(
                    display,
                    1,
                    "spec_mirror",
                    0,
                    1,
                    format!("create {mirror_display} with In/Out/Flow contract"),
                ));
                push_spec(report, strict, violation);
            }
        }
    }
}

fn check_handoff(
    root: &Path,
    enabled: bool,
    changed: Option<&BTreeSet<String>>,
    report: &mut PolicyReport,
) {
    if !enabled {
        return;
    }
    let relative = ".agents/handoff.md";
    if !is_selected(changed, relative) {
        return;
    }
    if !root.join(relative).is_file() {
        report.push_error(
            PolicyViolation::new(
                "HANDOFF",
                relative,
                "missing handoff log; create it or set enforce_handoff = false",
            )
            .with_diagnostic(Diagnostic::new(
                relative,
                1,
                "handoff",
                0,
                1,
                "create .agents/handoff.md or set enforce_handoff = false",
            )),
        );
    }
}

fn push_spec(report: &mut PolicyReport, strict: bool, violation: PolicyViolation) {
    if strict {
        report.push_error(violation);
    } else {
        report.push_warning(violation);
    }
}

fn collect_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries = fs::read_dir(dir)
        .map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
    for entry in entries {
        let entry = entry.map_err(|error| format!("cannot read {}: {error}", dir.display()))?;
        let path = entry.path();
        let file_type = entry
            .file_type()
            .map_err(|error| format!("cannot inspect {}: {error}", path.display()))?;
        if file_type.is_dir() {
            collect_files(&path, out)?;
        } else if file_type.is_file() {
            out.push(path);
        }
    }
    Ok(())
}

fn is_markdown(path: &Path) -> bool {
    path.extension()
        .and_then(|value| value.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("md"))
}

fn is_primary_source(path: &Path) -> bool {
    let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
        return false;
    };
    if !is_source_extension(extension) {
        return false;
    }
    let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
        return false;
    };
    if name.starts_with('.') {
        return false;
    }
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if stem.starts_with("test_")
        || stem.ends_with("_test")
        || stem.ends_with(".test")
        || stem.ends_with(".spec")
    {
        return false;
    }
    !path
        .components()
        .any(|component| matches!(component.as_os_str().to_str(), Some("test" | "tests")))
}

fn display_path(root: &Path, path: &Path) -> String {
    let relative = path.strip_prefix(root).unwrap_or(path);
    let text = relative.to_string_lossy().replace('\\', "/");
    if text.is_empty() {
        ".".to_string()
    } else {
        text
    }
}
