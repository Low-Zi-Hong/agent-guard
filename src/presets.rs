use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use crate::models::{PresetFileConfig, PresetsConfig};

pub const PRESET_HEADER_PREFIX: &str = "<!-- agent-guard-preset:";
pub const PRESET_HEADER_SUFFIX: &str = "-->";
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
const BUILTIN_PRESETS: [(&str, &str); 2] = [
    (".agents/rules.md", crate::templates::RULES_TEMPLATE),
    (".agents/init.md", crate::templates::INIT_TEMPLATE),
];

/// Semantic version stored in a managed preset header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PresetVersion {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl PresetVersion {
    /// Parse exactly three dot-separated decimal components.
    pub fn parse(value: &str) -> Result<Self, String> {
        let mut parts = value.split('.');
        let major = parse_component(parts.next(), value)?;
        let minor = parse_component(parts.next(), value)?;
        let patch = parse_component(parts.next(), value)?;
        if parts.next().is_some() {
            return Err(format!(
                "invalid preset version `{value}`; expected <major>.<minor>.<patch>"
            ));
        }
        Ok(Self {
            major,
            minor,
            patch,
        })
    }
}

impl std::fmt::Display for PresetVersion {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

fn parse_component(part: Option<&str>, whole: &str) -> Result<u64, String> {
    let part = part.ok_or_else(|| {
        format!("invalid preset version `{whole}`; expected <major>.<minor>.<patch>")
    })?;
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(format!(
            "invalid preset version `{whole}`; expected <major>.<minor>.<patch>"
        ));
    }
    part.parse::<u64>()
        .map_err(|_| format!("invalid preset version `{whole}`; number is too large"))
}

/// Parsed `<!-- agent-guard-preset: <name>@<version> -->` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresetHeader {
    pub name: String,
    pub version: PresetVersion,
}

impl PresetHeader {
    /// Parse the header from the first non-empty line, allowing a UTF-8 BOM.
    pub fn parse(contents: &str) -> Result<Self, String> {
        let first = contents
            .lines()
            .find(|line| !line.trim_start_matches('\u{feff}').trim().is_empty())
            .unwrap_or_default();
        let first = first.trim_start_matches('\u{feff}').trim();
        let inner = first
            .strip_prefix(PRESET_HEADER_PREFIX)
            .and_then(|rest| rest.strip_suffix(PRESET_HEADER_SUFFIX))
            .ok_or_else(|| "missing preset header on line 1".to_string())?;
        let (name, version) = inner.split_once('@').ok_or_else(|| {
            "preset header must use `<name>@<major>.<minor>.<patch>`".to_string()
        })?;
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_whitespace) {
            return Err(
                "preset header name must be non-empty and contain no whitespace".to_string(),
            );
        }
        Ok(Self {
            name: name.to_string(),
            version: PresetVersion::parse(version.trim())?,
        })
    }
}

/// Why a local preset file must be replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteReason {
    Missing,
    InvalidLocal,
    Older { local: PresetVersion },
}

/// Comparison result for one local and remote preset file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PresetDecision {
    Write {
        reason: WriteReason,
        remote: PresetHeader,
    },
    Current,
    LocalAhead {
        local: PresetHeader,
        remote: PresetHeader,
    },
}

/// Messages and diagnostics produced by one preset synchronization pass.
#[derive(Debug, Default)]
pub struct PresetReport {
    pub messages: Vec<String>,
    pub warnings: Vec<String>,
    pub errors: Vec<String>,
}

/// Compare every configured local preset with its remote counterpart.
pub fn sync(root: &Path, presets: &PresetsConfig, dry_run: bool) -> PresetReport {
    let mut report = PresetReport::default();
    if presets.files.is_empty() {
        return report;
    }
    let agent = build_agent();
    for file in &presets.files {
        sync_file(root, presets, file, &agent, dry_run, &mut report);
    }
    report
}

/// Report local built-in preset files whose header version is behind the embedded copy.
pub fn drift_infos(root: &Path) -> Vec<String> {
    let mut infos = Vec::new();
    for (relative, builtin) in BUILTIN_PRESETS {
        let Ok(local) = fs::read_to_string(root.join(relative)) else {
            continue;
        };
        let (Ok(local), Ok(builtin)) = (PresetHeader::parse(&local), PresetHeader::parse(builtin))
        else {
            continue;
        };
        if local.name == builtin.name && local.version < builtin.version {
            infos.push(format!(
                "INFO preset {}@{} is behind {}; run agent-guard update",
                local.name, local.version, builtin.version
            ));
        }
    }
    infos
}

fn sync_file(
    root: &Path,
    presets: &PresetsConfig,
    file: &PresetFileConfig,
    agent: &ureq::Agent,
    dry_run: bool,
    report: &mut PresetReport,
) {
    let local_path = match local_path(root, &file.local) {
        Ok(path) => path,
        Err(error) => {
            report
                .errors
                .push(format!("[PRESET] {}: {error}", file.local));
            return;
        }
    };
    let remote_text = match fetch_remote(agent, presets, file) {
        Ok(text) => text,
        Err(error) => {
            report
                .errors
                .push(format!("[PRESET] {}: {error}", file.local));
            return;
        }
    };
    let local_text = match read_local(&local_path) {
        Ok(text) => text,
        Err(error) => {
            report
                .errors
                .push(format!("[PRESET] {}: {error}", file.local));
            return;
        }
    };
    let decision = match decide(local_text.as_deref(), &remote_text) {
        Ok(decision) => decision,
        Err(error) => {
            report
                .errors
                .push(format!("[PRESET] {}: {error}", file.local));
            return;
        }
    };
    apply_decision(file, &local_path, &remote_text, decision, dry_run, report);
}

fn decide(local: Option<&str>, remote: &str) -> Result<PresetDecision, String> {
    let remote_header = PresetHeader::parse(remote)
        .map_err(|error| format!("remote preset is invalid: {error}"))?;
    let Some(local) = local else {
        return Ok(PresetDecision::Write {
            reason: WriteReason::Missing,
            remote: remote_header,
        });
    };
    let Ok(local_header) = PresetHeader::parse(local) else {
        return Ok(PresetDecision::Write {
            reason: WriteReason::InvalidLocal,
            remote: remote_header,
        });
    };
    if local_header.version < remote_header.version {
        return Ok(PresetDecision::Write {
            reason: WriteReason::Older {
                local: local_header.version,
            },
            remote: remote_header,
        });
    }
    if local_header.version > remote_header.version {
        return Ok(PresetDecision::LocalAhead {
            local: local_header,
            remote: remote_header,
        });
    }
    Ok(PresetDecision::Current)
}

fn apply_decision(
    file: &PresetFileConfig,
    local_path: &Path,
    remote_text: &str,
    decision: PresetDecision,
    dry_run: bool,
    report: &mut PresetReport,
) {
    match decision {
        PresetDecision::Write { reason, remote } => {
            let action = match (&reason, dry_run) {
                (WriteReason::Missing, false) => "created",
                (WriteReason::Missing, true) => "would create",
                (_, false) => "updated",
                (_, true) => "would update",
            };
            let detail = match reason {
                WriteReason::Missing => format!("{}@{}", remote.name, remote.version),
                WriteReason::InvalidLocal => format!(
                    "replaced invalid local header with {}@{}",
                    remote.name, remote.version
                ),
                WriteReason::Older { local } => {
                    format!("{} {} -> {}", remote.name, local, remote.version)
                }
            };
            report
                .messages
                .push(format!("[PRESET] {action} {} ({detail})", file.local));
            if !dry_run {
                write_local(local_path, &file.local, remote_text, report);
            }
        }
        PresetDecision::Current => {}
        PresetDecision::LocalAhead { local, remote } => report.warnings.push(format!(
            "[PRESET] {}: local {}@{} is newer than remote {}@{}; keeping local",
            file.local, local.name, local.version, remote.name, remote.version
        )),
    }
}

fn write_local(path: &Path, label: &str, contents: &str, report: &mut PresetReport) {
    if let Some(parent) = path.parent() {
        if let Err(error) = fs::create_dir_all(parent) {
            report.errors.push(format!(
                "[PRESET] {label}: cannot create {}: {error}",
                parent.display()
            ));
            return;
        }
    }
    if let Err(error) = fs::write(path, contents) {
        report
            .errors
            .push(format!("[PRESET] {label}: cannot write file: {error}"));
    }
}

fn read_local(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(contents) => Ok(Some(contents)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn local_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    validate_relative(relative, "local path")?;
    Ok(root.join(relative))
}

fn validate_relative(value: &str, label: &str) -> Result<(), String> {
    if value.is_empty() {
        return Err(format!("{label} must not be empty"));
    }
    if value.starts_with('/') || value.contains('\\') || value.contains(':') {
        return Err(format!(
            "{label} `{value}` must be a relative forward-slash path"
        ));
    }
    if value
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!(
            "{label} `{value}` must not contain empty, `.` or `..` segments"
        ));
    }
    if Path::new(value).components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(format!("{label} `{value}` must not escape the repository"));
    }
    Ok(())
}

fn build_agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(FETCH_TIMEOUT).build()
}

fn fetch_remote(
    agent: &ureq::Agent,
    presets: &PresetsConfig,
    file: &PresetFileConfig,
) -> Result<String, String> {
    validate_relative(&file.remote, "remote path")?;
    let url = preset_url(presets, &file.remote)?;
    let response = agent
        .get(&url)
        .call()
        .map_err(|error| format!("cannot fetch {url}: {error}"))?;
    response
        .into_string()
        .map_err(|error| format!("cannot read {url}: {error}"))
}

fn preset_url(presets: &PresetsConfig, remote: &str) -> Result<String, String> {
    let repo = presets.repo.trim().trim_matches('/');
    let branch = presets.branch.trim().trim_matches('/');
    if repo.is_empty() || branch.is_empty() {
        return Err("presets.repo and presets.branch must not be empty".to_string());
    }
    if repo.chars().any(char::is_whitespace) || branch.chars().any(char::is_whitespace) {
        return Err("presets.repo and presets.branch must not contain whitespace".to_string());
    }
    Ok(format!(
        "https://raw.githubusercontent.com/{repo}/{branch}/{remote}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const REMOTE: &str = "<!-- agent-guard-preset: rules.md@1.2.3 -->\n# Rules\n";

    fn temp_dir(label: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock is before the UNIX epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "agent-guard-preset-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("cannot create temporary directory");
        path
    }

    #[test]
    fn parses_a_header_from_line_one() {
        let header = PresetHeader::parse(REMOTE).expect("header must parse");
        assert_eq!(header.name, "rules.md");
        assert_eq!(
            header.version,
            PresetVersion {
                major: 1,
                minor: 2,
                patch: 3
            }
        );
        let with_bom = format!("\u{feff}{REMOTE}");
        assert!(PresetHeader::parse(&with_bom).is_ok());
        let after_blank = format!("\n\n{REMOTE}");
        assert!(PresetHeader::parse(&after_blank).is_ok());
    }

    #[test]
    fn rejects_missing_or_malformed_headers() {
        for value in [
            "",
            "<!-- agent-guard-preset: rules.md@1.2 -->\n",
            "<!-- agent-guard-preset: rules.md@1.2.3.4 -->\n",
            "<!-- agent-guard-preset: rules.md@1..3 -->\n",
            "<!-- agent-guard-preset: rules.md@a.2.3 -->\n",
            "<!-- agent-guard-preset: rules.md -->\n",
            "<!-- agent-guard-preset: @1.2.3 -->\n",
        ] {
            assert!(
                PresetHeader::parse(value).is_err(),
                "expected rejection for {value:?}"
            );
        }
    }

    #[test]
    fn compares_versions_numerically() {
        let older = PresetVersion::parse("0.0.9").expect("version");
        let newer = PresetVersion::parse("0.0.10").expect("version");
        assert!(older < newer);
        assert_ne!(older.to_string(), newer.to_string());
    }

    #[test]
    fn decides_to_write_for_missing_invalid_and_older_files() {
        let missing = decide(None, REMOTE).expect("decision");
        assert_eq!(
            missing,
            PresetDecision::Write {
                reason: WriteReason::Missing,
                remote: PresetHeader::parse(REMOTE).expect("header"),
            }
        );

        let invalid = decide(Some("# no header\n"), REMOTE).expect("decision");
        assert!(matches!(
            invalid,
            PresetDecision::Write {
                reason: WriteReason::InvalidLocal,
                ..
            }
        ));

        let older = "<!-- agent-guard-preset: rules.md@1.2.2 -->\n# Rules\n";
        let decision = decide(Some(older), REMOTE).expect("decision");
        assert!(matches!(
            decision,
            PresetDecision::Write {
                reason: WriteReason::Older { local },
                ..
            } if local == (PresetVersion { major: 1, minor: 2, patch: 2 })
        ));
    }

    #[test]
    fn keeps_equal_and_newer_local_files() {
        assert_eq!(
            decide(Some(REMOTE), REMOTE).expect("decision"),
            PresetDecision::Current
        );
        let newer = "<!-- agent-guard-preset: rules.md@1.2.4 -->\n# Rules\n";
        assert!(matches!(
            decide(Some(newer), REMOTE).expect("decision"),
            PresetDecision::LocalAhead { .. }
        ));
    }

    #[test]
    fn dry_run_reports_without_writing_and_sync_writes() {
        let root = temp_dir("write");
        let local = root.join(".agents/rules.md");
        let file = PresetFileConfig {
            local: ".agents/rules.md".to_string(),
            remote: ".agents.exm/rules.md".to_string(),
        };
        let mut report = PresetReport::default();
        let decision = decide(None, REMOTE).expect("decision");
        apply_decision(&file, &local, REMOTE, decision, true, &mut report);
        assert!(!local.exists());
        assert!(report.messages[0].contains("would create"));

        let decision = decide(None, REMOTE).expect("decision");
        apply_decision(&file, &local, REMOTE, decision, false, &mut report);
        assert_eq!(
            fs::read_to_string(&local).expect("cannot read local preset"),
            REMOTE
        );
        assert!(report.messages[1].contains("created"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn builds_a_raw_github_url() {
        let presets = PresetsConfig::default();
        assert_eq!(
            preset_url(&presets, ".agents.exm/rules.md").expect("url"),
            "https://raw.githubusercontent.com/Low-Zi-Hong/agent-guard/main/.agents.exm/rules.md"
        );
    }

    #[test]
    fn rejects_unsafe_relative_paths() {
        for value in [
            "",
            "/absolute/rules.md",
            "../escape.md",
            ".agents/../rules.md",
            ".agents\\rules.md",
            "C:/rules.md",
            ".agents//rules.md",
            ".agents/./rules.md",
        ] {
            assert!(
                validate_relative(value, "path").is_err(),
                "expected rejection for {value:?}"
            );
        }
        assert!(validate_relative(".agents/rules.md", "path").is_ok());
    }

    #[test]
    fn preset_defaults_match_the_contract() {
        let presets = PresetsConfig::default();
        assert_eq!(presets.repo, "Low-Zi-Hong/agent-guard");
        assert_eq!(presets.branch, "main");
        assert!(!presets.auto_update_on_check);
        assert!(presets.files.is_empty());
    }
}
