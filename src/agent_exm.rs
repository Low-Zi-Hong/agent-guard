//! Local cache, safe unpacking, and agent handoff for the release `agents-exm.zip`.

use std::env;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::{Deserialize, Serialize};

const RELEASE_REPO: &str = "Low-Zi-Hong/agent-guard";
const ASSET_NAME: &str = "agents-exm.zip";
const META_NAME: &str = "agents-exm.json";
const API_BASE_ENV: &str = "GITHUB_API_URL";
const DEFAULT_API_BASE: &str = "https://api.github.com";
const FETCH_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_ARCHIVE_BYTES: u64 = 5 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 10 * 1024 * 1024;
const MAX_ENTRIES: usize = 256;
const ROOT_CONFIG_ENTRY: &str = "agent-guard.toml.exm";
const ROOT_CONFIG_NAME: &str = "agent-guard.toml";

/// Prompt passed to agents so they execute `.agents/init.md`.
pub const INIT_PROMPT: &str =
    "Read .agents/init.md and follow every step to initialize this repository.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct CacheMetadata {
    tag: String,
}

#[derive(Debug, Deserialize)]
struct ReleaseResponse {
    tag_name: String,
    #[serde(default)]
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReleaseInfo {
    tag: String,
    asset_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AgentCli {
    Opencode,
    Claude,
    Codex,
}

impl AgentCli {
    const ALL: [Self; 3] = [Self::Opencode, Self::Claude, Self::Codex];

    fn program(self) -> &'static str {
        match self {
            Self::Opencode => "opencode",
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }

    fn args(self, prompt: &str) -> Vec<String> {
        match self {
            Self::Opencode => vec!["run".to_string(), prompt.to_string()],
            Self::Claude => vec!["-p".to_string(), prompt.to_string()],
            Self::Codex => vec!["exec".to_string(), prompt.to_string()],
        }
    }
}

/// Refresh the cached release when needed, extract into `.agents/`, and report
/// whether `.agents/init.md` is available.
pub fn prepare(root: &Path, force: bool, log: &mut Vec<String>) -> Result<bool, String> {
    let Some(archive) = ensure_cache(log) else {
        ensure_builtin_init(root, log)?;
        return finish_prepare(root.join(".agents/init.md").is_file(), log);
    };
    let dest = root.join(".agents");
    if let Err(error) = extract_archive(&archive, root, &dest, force, log) {
        invalidate_cache(&archive);
        return Err(format!("cannot unpack {}: {error}", archive.display()));
    }
    ensure_builtin_init(root, log)?;
    finish_prepare(root.join(".agents/init.md").is_file(), log)
}

fn ensure_builtin_init(root: &Path, log: &mut Vec<String>) -> Result<(), String> {
    let path = root.join(".agents/init.md");
    if path.is_file() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(&path, crate::templates::INIT_TEMPLATE)
        .map_err(|error| format!("cannot write .agents/init.md: {error}"))?;
    log.push("created .agents/init.md".to_string());
    Ok(())
}

fn finish_prepare(ready: bool, log: &mut Vec<String>) -> Result<bool, String> {
    if !ready {
        log.push("skipped agent prompt (.agents/init.md unavailable)".to_string());
    }
    Ok(ready)
}

/// Print the copy-paste prompt for agents after init.
pub fn print_prompt() {
    println!("Run this prompt with your AI agent:");
    println!("{INIT_PROMPT}");
}

/// Detect a supported agent CLI on PATH and run it with the init prompt.
pub fn run_agent(root: &Path) -> Result<(), String> {
    if !root.join(".agents/init.md").is_file() {
        return Err("cannot run agent: missing .agents/init.md".to_string());
    }
    let Some((cli, program)) = detect_agent() else {
        return Err(
            "no supported local agent CLI found on PATH (tried opencode, claude, codex); \
             rerun without --run to print the prompt"
                .to_string(),
        );
    };
    let status = agent_command(&program, cli, INIT_PROMPT)
        .current_dir(root)
        .status()
        .map_err(|error| format!("cannot run {}: {error}", program.display()))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{} exited with {status}", program.display()))
    }
}

fn ensure_cache(log: &mut Vec<String>) -> Option<PathBuf> {
    let cache_dir = match cache_dir() {
        Ok(dir) => dir,
        Err(error) => {
            log.push(format!("warning: {error}; skipping {ASSET_NAME} cache"));
            return None;
        }
    };
    let archive = cache_dir.join(ASSET_NAME);
    let metadata = cache_dir.join(META_NAME);
    let cached_tag = read_cached_tag(&archive, &metadata);
    let release = match fetch_latest_release() {
        Ok(release) => release,
        Err(error) => {
            log.push(format!("warning: cannot check {ASSET_NAME} release: {error}"));
            return stale_or_none(&archive, log);
        }
    };
    if archive.is_file() && cached_tag.as_deref() == Some(release.tag.as_str()) {
        log.push(format!("using cached {ASSET_NAME} ({})", release.tag));
        return Some(archive);
    }
    match download_asset(&release.asset_url, &archive) {
        Ok(()) => {
            if let Err(error) = write_metadata(&metadata, &release.tag) {
                log.push(format!("warning: cannot write cache metadata: {error}"));
            }
            log.push(format!("downloaded {ASSET_NAME} ({})", release.tag));
            Some(archive)
        }
        Err(error) => {
            log.push(format!("warning: cannot download {ASSET_NAME}: {error}"));
            stale_or_none(&archive, log)
        }
    }
}

fn stale_or_none(archive: &Path, log: &mut Vec<String>) -> Option<PathBuf> {
    if archive.is_file() {
        log.push(format!("using stale cached {ASSET_NAME}"));
        Some(archive.to_path_buf())
    } else {
        None
    }
}

fn read_cached_tag(archive: &Path, metadata: &Path) -> Option<String> {
    if !archive.is_file() {
        return None;
    }
    let raw = fs::read_to_string(metadata).ok()?;
    let parsed: CacheMetadata = serde_json::from_str(&raw).ok()?;
    let tag = parsed.tag.trim();
    (!tag.is_empty()).then(|| tag.to_string())
}

fn write_metadata(path: &Path, tag: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    let mut json = serde_json::to_string_pretty(&CacheMetadata { tag: tag.to_string() })
        .map_err(|error| format!("cannot serialize cache metadata: {error}"))?;
    json.push('\n');
    fs::write(path, json).map_err(|error| format!("cannot write {}: {error}", path.display()))
}

fn cache_dir() -> Result<PathBuf, String> {
    let home = home_dir().ok_or_else(|| {
        "cannot determine home directory; set HOME or USERPROFILE".to_string()
    })?;
    Ok(home.join(".agent-guard").join("cache"))
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("USERPROFILE")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .or_else(windows_home_drive_path)
            .or_else(|| {
                env::var_os("HOME")
                    .filter(|value| !value.is_empty())
                    .map(PathBuf::from)
            })
    }
    #[cfg(not(windows))]
    {
        env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    }
}

#[cfg(windows)]
fn windows_home_drive_path() -> Option<PathBuf> {
    let drive = env::var_os("HOMEDRIVE").filter(|value| !value.is_empty())?;
    let path = env::var_os("HOMEPATH").filter(|value| !value.is_empty())?;
    let mut home = PathBuf::from(drive);
    home.push(path);
    Some(home)
}

fn api_base() -> String {
    env::var(API_BASE_ENV)
        .ok()
        .map(|value| value.trim().trim_end_matches('/').to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| DEFAULT_API_BASE.to_string())
}

fn fetch_latest_release() -> Result<ReleaseInfo, String> {
    let url = format!("{}/repos/{RELEASE_REPO}/releases/latest", api_base());
    let response = http_agent()
        .get(&url)
        .set("User-Agent", "agent-guard")
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|error| format!("cannot fetch {url}: {error}"))?;
    let body = response
        .into_string()
        .map_err(|error| format!("cannot read {url}: {error}"))?;
    parse_release(&body)
}

fn parse_release(body: &str) -> Result<ReleaseInfo, String> {
    let release: ReleaseResponse =
        serde_json::from_str(body).map_err(|error| format!("invalid release JSON: {error}"))?;
    let tag = release.tag_name.trim().to_string();
    if tag.is_empty() {
        return Err("release tag_name is empty".to_string());
    }
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == ASSET_NAME)
        .ok_or_else(|| format!("release {tag} has no {ASSET_NAME} asset"))?;
    let asset_url = asset.browser_download_url.trim().to_string();
    if asset_url.is_empty() {
        return Err(format!("release {tag} has an empty {ASSET_NAME} URL"));
    }
    Ok(ReleaseInfo { tag, asset_url })
}

fn http_agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout(FETCH_TIMEOUT).build()
}

fn download_asset(url: &str, archive: &Path) -> Result<(), String> {
    let response = http_agent()
        .get(url)
        .set("User-Agent", "agent-guard")
        .call()
        .map_err(|error| format!("cannot fetch {url}: {error}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_ARCHIVE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read {url}: {error}"))?;
    if bytes.len() as u64 > MAX_ARCHIVE_BYTES {
        return Err(format!("archive exceeds {MAX_ARCHIVE_BYTES} bytes"));
    }
    let parent = archive
        .parent()
        .ok_or_else(|| format!("invalid cache path {}", archive.display()))?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    let temp = parent.join(format!("{ASSET_NAME}.tmp"));
    fs::write(&temp, &bytes).map_err(|error| format!("cannot write {}: {error}", temp.display()))?;
    if archive.exists() {
        fs::remove_file(archive)
            .map_err(|error| format!("cannot replace {}: {error}", archive.display()))?;
    }
    fs::rename(&temp, archive)
        .map_err(|error| format!("cannot move {}: {error}", temp.display()))
}

fn invalidate_cache(archive: &Path) {
    let _ = fs::remove_file(archive);
    if let Some(parent) = archive.parent() {
        let _ = fs::remove_file(parent.join(META_NAME));
    }
}

fn extract_archive(
    archive: &Path,
    root: &Path,
    dest: &Path,
    force: bool,
    log: &mut Vec<String>,
) -> Result<(), String> {
    let file =
        File::open(archive).map_err(|error| format!("cannot open {}: {error}", archive.display()))?;
    let mut zip =
        zip::ZipArchive::new(file).map_err(|error| format!("invalid zip archive: {error}"))?;
    if zip.len() > MAX_ENTRIES {
        return Err(format!("archive has more than {MAX_ENTRIES} entries"));
    }
    let mut total: u64 = 0;
    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|error| format!("cannot read archive entry {index}: {error}"))?;
        let raw_name = entry.name().to_string();
        if entry.is_dir() {
            relative_entry_name(&raw_name, true)?;
            continue;
        }
        let relative = relative_entry_name(&raw_name, false)?;
        if entry.is_symlink() {
            return Err(format!("archive entry `{raw_name}` is a symlink"));
        }
        let (target, label) = target_path(root, dest, &relative);
        if target.exists() && !force {
            log.push(format!("skipped (exists) {label}"));
            continue;
        }
        let bytes = read_entry(&mut entry, total)?;
        total += bytes.len() as u64;
        write_extracted(&target, &label, &bytes, log)?;
    }
    Ok(())
}

fn relative_entry_name(raw: &str, is_dir: bool) -> Result<String, String> {
    let name = if is_dir {
        raw.trim_end_matches('/')
    } else {
        raw
    };
    if name.is_empty() || name.starts_with('/') || name.contains('\\') || name.contains(':') {
        return Err(format!("unsafe archive entry `{raw}`"));
    }
    if name
        .split('/')
        .any(|part| part.is_empty() || part == "." || part == "..")
    {
        return Err(format!("unsafe archive entry `{raw}`"));
    }
    Ok(name.to_string())
}

fn target_path(root: &Path, dest: &Path, relative: &str) -> (PathBuf, String) {
    if relative == ROOT_CONFIG_ENTRY {
        return (
            root.join(ROOT_CONFIG_NAME),
            ROOT_CONFIG_NAME.to_string(),
        );
    }
    (dest.join(relative), format!(".agents/{relative}"))
}

fn read_entry<R: Read>(reader: R, total: u64) -> Result<Vec<u8>, String> {
    let limit = MAX_EXTRACTED_BYTES.saturating_sub(total);
    let mut bytes = Vec::new();
    reader
        .take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| format!("cannot read archive entry: {error}"))?;
    if bytes.len() as u64 > limit {
        return Err(format!(
            "extracted contents exceed {MAX_EXTRACTED_BYTES} bytes"
        ));
    }
    Ok(bytes)
}

fn write_extracted(
    target: &Path,
    label: &str,
    bytes: &[u8],
    log: &mut Vec<String>,
) -> Result<(), String> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
    }
    fs::write(target, bytes).map_err(|error| format!("cannot write {label}: {error}"))?;
    log.push(format!("created {label}"));
    Ok(())
}

fn detect_agent() -> Option<(AgentCli, PathBuf)> {
    let path_var = env::var_os("PATH")?;
    let dirs: Vec<PathBuf> = env::split_paths(&path_var).collect();
    let exts = program_extensions();
    AgentCli::ALL
        .into_iter()
        .find_map(|cli| locate_program(cli.program(), &dirs, &exts).map(|path| (cli, path)))
}

fn program_extensions() -> Vec<String> {
    #[cfg(windows)]
    {
        let raw = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string());
        let mut exts: Vec<String> = raw
            .split(';')
            .map(str::trim)
            .filter(|ext| !ext.is_empty())
            .map(str::to_string)
            .collect();
        if !exts.iter().any(|ext| ext.eq_ignore_ascii_case(".exe")) {
            exts.push(".EXE".to_string());
        }
        exts
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

fn locate_program(program: &str, dirs: &[PathBuf], exts: &[String]) -> Option<PathBuf> {
    for dir in dirs {
        if exts.is_empty() {
            let candidate = dir.join(program);
            if is_executable_file(&candidate) {
                return Some(candidate);
            }
            continue;
        }
        for ext in exts {
            let candidate = dir.join(format!("{program}{ext}"));
            if candidate.is_file() {
                return Some(candidate);
            }
        }
        let exact = dir.join(program);
        if exact.is_file() {
            return Some(exact);
        }
    }
    None
}

fn is_executable_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .map(|metadata| metadata.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

fn agent_command(program: &Path, cli: AgentCli, prompt: &str) -> Command {
    let args = cli.args(prompt);
    #[cfg(windows)]
    {
        if is_batch_program(program) {
            let shell = env::var_os("ComSpec")
                .unwrap_or_else(|| std::ffi::OsString::from("cmd.exe"));
            let mut command = Command::new(shell);
            command.arg("/C").arg(program).args(args);
            return command;
        }
    }
    let mut command = Command::new(program);
    command.args(args);
    command
}

#[cfg(windows)]
fn is_batch_program(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_release_asset_and_rejects_missing_asset() {
        let body = r#"{
            "tag_name": "v0.1.5",
            "assets": [{
                "name": "agents-exm.zip",
                "browser_download_url": "https://example.test/agents-exm.zip"
            }]
        }"#;
        let release = parse_release(body).expect("release must parse");
        assert_eq!(release.tag, "v0.1.5");
        assert_eq!(release.asset_url, "https://example.test/agents-exm.zip");
        assert!(parse_release(r#"{"tag_name":"v0.1.5","assets":[]}"#).is_err());
        assert!(parse_release(r#"{"tag_name":"","assets":[]}"#).is_err());
    }

    #[test]
    fn rejects_unsafe_entry_names_and_accepts_safe_ones() {
        assert_eq!(
            relative_entry_name("init.md", false).expect("safe file"),
            "init.md"
        );
        assert_eq!(
            relative_entry_name("skills/", true).expect("safe dir"),
            "skills"
        );
        for name in [
            "",
            "../evil.md",
            "/abs.md",
            ".agents/../escape.md",
            "a\\b.md",
            "C:/evil.md",
            "a//b.md",
            "a/./b.md",
        ] {
            assert!(
                relative_entry_name(name, false).is_err(),
                "expected rejection for {name:?}"
            );
        }
    }

    #[test]
    fn maps_root_config_template_outside_agents() {
        let root = Path::new("repo");
        let dest = root.join(".agents");
        let (target, label) = target_path(root, &dest, ROOT_CONFIG_ENTRY);
        assert_eq!(target, root.join(ROOT_CONFIG_NAME));
        assert_eq!(label, ROOT_CONFIG_NAME);
        let (target, label) = target_path(root, &dest, "init.md");
        assert_eq!(target, dest.join("init.md"));
        assert_eq!(label, ".agents/init.md");
    }

    #[test]
    fn builds_non_interactive_agent_arguments() {
        assert_eq!(AgentCli::Opencode.args("p"), vec!["run", "p"]);
        assert_eq!(AgentCli::Claude.args("p"), vec!["-p", "p"]);
        assert_eq!(AgentCli::Codex.args("p"), vec!["exec", "p"]);
    }
}
