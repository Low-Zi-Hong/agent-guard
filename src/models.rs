use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

pub const CONFIG_FILE: &str = ".file-sizes.json";
pub const AGENT_CONFIG_FILE: &str = "agent-guard.toml";
pub const CLAUDE_FILE: &str = "CLAUDE.md";
pub const CLAUDE_POINTER: &str =
    "Read AGENTS.md and .agents/rules.md before taking any action.";
pub const MAX_FILE_LINES: usize = 600;
pub const MAX_FUNCTION_LINES: usize = 80;
pub const MAX_MARKDOWN_LINES: usize = 250;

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

/// Spec mirror enforcement level configured in `agent-guard.toml`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SpecMirrorMode {
    Off,
    #[default]
    Warn,
    Error,
}

/// One sub-application entry in `agent-guard.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppConfig {
    pub name: String,
    pub root: String,
    pub src_dir: String,
    pub spec_dir: String,
}

impl AppConfig {
    /// Single-app repository rooted at the workspace.
    pub fn root_app() -> Self {
        Self::single("root")
    }

    /// Single-app repository with a display name.
    pub fn single(name: &str) -> Self {
        Self {
            name: name.to_string(),
            root: ".".to_string(),
            src_dir: "src".to_string(),
            spec_dir: "spec".to_string(),
        }
    }

    /// Multi-app entry rooted at `<name>/`.
    pub fn named(name: &str) -> Self {
        Self {
            name: name.to_string(),
            root: name.to_string(),
            src_dir: "src".to_string(),
            spec_dir: "spec".to_string(),
        }
    }

    pub fn app_dir(&self, workspace: &Path) -> PathBuf {
        workspace.join(&self.root)
    }

    pub fn source_dir(&self, workspace: &Path) -> PathBuf {
        self.app_dir(workspace).join(&self.src_dir)
    }

    pub fn spec_path(&self, workspace: &Path) -> PathBuf {
        self.app_dir(workspace).join(&self.spec_dir)
    }

    pub fn readme_path(&self, workspace: &Path) -> PathBuf {
        self.app_dir(workspace).join("README.md")
    }
}

/// One local-to-remote preset mapping in `agent-guard.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetFileConfig {
    pub local: String,
    pub remote: String,
}

/// GitHub preset synchronization settings in `agent-guard.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetsConfig {
    pub repo: String,
    pub branch: String,
    pub auto_update_on_check: bool,
    pub files: Vec<PresetFileConfig>,
}

impl Default for PresetsConfig {
    fn default() -> Self {
        Self {
            repo: "Low-Zi-Hong/agent-guard".to_string(),
            branch: "main".to_string(),
            auto_update_on_check: false,
            files: Vec::new(),
        }
    }
}

/// Architecture configuration stored in `agent-guard.toml`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AgentGuardConfig {
    pub max_file_lines: usize,
    pub max_function_lines: usize,
    pub max_markdown_lines: usize,
    pub enforce_claude_pointer: bool,
    pub forbid_md_in_src: bool,
    pub spec_mirror_mode: SpecMirrorMode,
    pub presets: PresetsConfig,
    pub apps: Vec<AppConfig>,
}

impl Default for AgentGuardConfig {
    fn default() -> Self {
        Self {
            max_file_lines: MAX_FILE_LINES,
            max_function_lines: MAX_FUNCTION_LINES,
            max_markdown_lines: MAX_MARKDOWN_LINES,
            enforce_claude_pointer: true,
            forbid_md_in_src: true,
            spec_mirror_mode: SpecMirrorMode::Warn,
            presets: PresetsConfig::default(),
            apps: Vec::new(),
        }
    }
}

impl AgentGuardConfig {
    /// Parse `agent-guard.toml`, surfacing readable errors to the CLI.
    pub fn load(path: &Path) -> Result<Self, String> {
        let raw = fs::read_to_string(path)
            .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
        toml::from_str(&raw)
            .map_err(|error| format!("invalid TOML in {}: {error}", path.display()))
    }

    /// Load the TOML configuration and report whether it exists.
    pub fn load_or_default(path: &Path) -> Result<(Self, bool), String> {
        if path.exists() {
            Ok((Self::load(path)?, true))
        } else {
            Ok((Self::default(), false))
        }
    }

    pub fn limits(&self) -> Limits {
        Limits {
            max_file_lines: self.max_file_lines,
            max_function_lines: self.max_function_lines,
            max_markdown_lines: self.max_markdown_lines,
        }
    }

    /// Return configured apps, or the implicit single-app layout.
    pub fn effective_apps(&self) -> Vec<AppConfig> {
        if self.apps.is_empty() {
            vec![AppConfig::root_app()]
        } else {
            self.apps.clone()
        }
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

/// One structured diagnostic emitted by `agent-guard check`.
#[derive(Debug, Clone, Serialize)]
pub struct Finding {
    pub rule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub message: String,
}

impl Finding {
    /// Build a finding with an optional repository-relative path.
    pub fn new(
        rule: impl Into<String>,
        path: Option<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            rule: rule.into(),
            path,
            message: message.into(),
        }
    }

    /// Render a single-line diagnostic for the terminal.
    pub fn format(&self) -> String {
        match &self.path {
            Some(path) => format!("[{}] {}: {}", self.rule, path, self.message),
            None => format!("[{}] {}", self.rule, self.message),
        }
    }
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

    /// Short label for the violation kind.
    pub fn kind_label(&self) -> &'static str {
        match self.kind {
            ViolationKind::New => "NEW",
            ViolationKind::Grew => "GREW",
            ViolationKind::Stale => "STALE CAP",
        }
    }

    /// Short label for the measured scope.
    pub fn scope_label(&self) -> &'static str {
        match self.scope {
            Scope::File => "FILE",
            Scope::Function => "FUNCTION",
            Scope::Markdown => "MARKDOWN",
        }
    }

    /// Explain the breach without the rule prefix or key.
    pub fn detail(&self) -> String {
        let unit = match self.scope {
            Scope::File => "non-blank lines",
            Scope::Function | Scope::Markdown => "lines",
        };
        match self.kind {
            ViolationKind::New => format!(
                "{} {unit} exceeds the {} limit",
                self.current.unwrap_or_default(),
                self.limit
            ),
            ViolationKind::Grew => format!(
                "{} {unit} exceeds its recorded cap of {}",
                self.current.unwrap_or_default(),
                self.cap.unwrap_or_default()
            ),
            ViolationKind::Stale => match self.current {
                Some(current) => format!(
                    "{current} {unit} is within the {} limit; remove this cap from {CONFIG_FILE}",
                    self.limit
                ),
                None => format!("no longer found; remove this cap from {CONFIG_FILE}"),
            },
        }
    }

    /// Convert the violation into a structured check finding.
    pub fn finding(&self) -> Finding {
        Finding::new(
            format!("{} {}", self.kind_label(), self.scope_label()),
            Some(self.key.clone()),
            self.detail(),
        )
    }
}
