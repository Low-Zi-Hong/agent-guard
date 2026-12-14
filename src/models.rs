use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const CONFIG_FILE: &str = ".file-sizes.json";
pub const MAX_FILE_LINES: usize = 600;
pub const MAX_FUNCTION_LINES: usize = 80;
pub const MAX_MARKDOWN_LINES: usize = 150;

/// Hard limits mirrored into `.file-sizes.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Limits {
    pub max_file_lines: usize,
    pub max_function_lines: usize,
    pub max_markdown_lines: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_file_lines: MAX_FILE_LINES,
            max_function_lines: MAX_FUNCTION_LINES,
            max_markdown_lines: MAX_MARKDOWN_LINES,
        }
    }
}

/// Grandfathered entries that may stay above the hard limits.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Caps {
    #[serde(default)]
    pub files: BTreeMap<String, usize>,
    #[serde(default)]
    pub functions: BTreeMap<String, usize>,
    #[serde(default)]
    pub markdown: BTreeMap<String, usize>,
}

/// Persisted configuration stored in `.file-sizes.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub limits: Limits,
    #[serde(default)]
    pub caps: Caps,
    #[serde(default)]
    pub generated: BTreeMap<String, serde_json::Value>,
}

impl Config {
    /// Load the configuration, surfacing readable errors to the CLI.
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        serde_json::from_str(&raw)
            .map_err(|error| format!("invalid JSON in {}: {error}", path.display()))
    }

    /// Write pretty JSON with a trailing newline.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut json = serde_json::to_string_pretty(self)
            .map_err(|error| format!("cannot serialize configuration: {error}"))?;
        json.push('\n');
        fs::write(path, json)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))
    }
}

/// Kind of ratchet failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum ViolationKind {
    New,
    Grew,
    Stale,
}

/// Metric family that produced a violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Scope {
    File,
    Function,
    Markdown,
}

/// One actionable ratchet failure.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Violation {
    pub kind: ViolationKind,
    pub scope: Scope,
    pub key: String,
    pub current: Option<usize>,
    pub cap: Option<usize>,
    pub limit: usize,
}

impl Violation {
    /// Build a violation with explicit current and cap values.
    pub fn new(
        kind: ViolationKind,
        scope: Scope,
        key: impl Into<String>,
        current: Option<usize>,
        cap: Option<usize>,
        limit: usize,
    ) -> Self {
        Self {
            kind,
            scope,
            key: key.into(),
            current,
            cap,
            limit,
        }
    }

    /// Render a single-line diagnostic for the terminal.
    pub fn message(&self) -> String {
        let label = match self.kind {
            ViolationKind::New => "NEW",
            ViolationKind::Grew => "GREW",
            ViolationKind::Stale => "STALE CAP",
        };
        let scope = match self.scope {
            Scope::File => "FILE",
            Scope::Function => "FUNCTION",
            Scope::Markdown => "MARKDOWN",
        };
        let unit = match self.scope {
            Scope::File => "non-blank lines",
            Scope::Function | Scope::Markdown => "lines",
        };
        match self.kind {
            ViolationKind::New => format!(
                "[{label} {scope}] {}: {} {unit} exceeds the {} limit",
                self.key,
                self.current.unwrap_or_default(),
                self.limit
            ),
            ViolationKind::Grew => format!(
                "[{label} {scope}] {}: {} {unit} exceeds its recorded cap of {}",
                self.key,
                self.current.unwrap_or_default(),
                self.cap.unwrap_or_default()
            ),
            ViolationKind::Stale => match self.current {
                Some(current) => format!(
                    "[{label} {scope}] {}: {} {unit} is within the {} limit; remove this cap from {CONFIG_FILE}",
                    self.key, current, self.limit
                ),
                None => format!(
                    "[{label} {scope}] {}: no longer found; remove this cap from {CONFIG_FILE}",
                    self.key
                ),
            },
        }
    }
}
