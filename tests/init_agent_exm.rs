//! End-to-end tests for the cached `agents-exm.zip` init flow.

use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

const PROMPT: &str = "Read .agents/init.md and follow every step to initialize this repository.";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct ServerState {
    tag: String,
    archive: Vec<u8>,
    api_hits: usize,
    download_hits: usize,
}

struct ReleaseServer {
    addr: SocketAddr,
    state: Arc<Mutex<ServerState>>,
}

impl ReleaseServer {
    fn start(tag: &str, archive: Vec<u8>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("cannot bind release server");
        let addr = listener.local_addr().expect("cannot read release address");
        let state = Arc::new(Mutex::new(ServerState {
            tag: tag.to_string(),
            archive,
            api_hits: 0,
            download_hits: 0,
        }));
        let thread_state = Arc::clone(&state);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(stream) = stream else {
                    continue;
                };
                let _ = handle_request(stream, addr, &thread_state);
            }
        });
        Self { addr, state }
    }

    fn url(&self) -> String {
        format!("http://{}", self.addr)
    }

    fn set_release(&self, tag: &str, archive: Vec<u8>) {
        let mut state = self.state.lock().expect("cannot lock server state");
        state.tag = tag.to_string();
        state.archive = archive;
    }

    fn hits(&self) -> (usize, usize) {
        let state = self.state.lock().expect("cannot lock server state");
        (state.api_hits, state.download_hits)
    }
}

fn handle_request(
    mut stream: TcpStream,
    addr: SocketAddr,
    state: &Arc<Mutex<ServerState>>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    loop {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..read]);
        if request.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&request);
    let path = text
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .unwrap_or("");
    let (status, content_type, body) = if path.ends_with("/releases/latest") {
        let mut guard = state.lock().expect("cannot lock server state");
        guard.api_hits += 1;
        let download_url = format!("http://{addr}/download/agents-exm.zip");
        let body = format!(
            "{{\"tag_name\":\"{}\",\"assets\":[{{\"name\":\"agents-exm.zip\",\"browser_download_url\":\"{}\"}}]}}",
            guard.tag, download_url
        );
        ("200 OK", "application/json", body.into_bytes())
    } else if path == "/download/agents-exm.zip" {
        let mut guard = state.lock().expect("cannot lock server state");
        guard.download_hits += 1;
        ("200 OK", "application/zip", guard.archive.clone())
    } else {
        ("404 Not Found", "text/plain", b"not found".to_vec())
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}

fn build_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, contents) in entries {
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        writer.start_file(*name, options).expect("cannot start zip entry");
        writer.write_all(contents).expect("cannot write zip entry");
    }
    writer.finish().expect("cannot finish zip").into_inner()
}

struct TestRepo {
    root: PathBuf,
    home: PathBuf,
}

impl TestRepo {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock is before the UNIX epoch")
            .as_nanos();
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let base = std::env::temp_dir();
        let root = base.join(format!("agent-guard-exm-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-exm-{pid}-{nanos}-{id}-home"));
        fs::create_dir_all(&root).expect("cannot create temporary repository");
        fs::create_dir_all(&home).expect("cannot create temporary home");
        Self { root, home }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).expect("cannot read test file")
    }

    fn cache_dir(&self) -> PathBuf {
        self.home.join(".agent-guard").join("cache")
    }

    fn run(&self, args: &[&str], api_url: &str, env: &[(&str, &str)]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_agent-guard"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("GITHUB_API_URL", api_url);
        for (key, value) in env {
            command.env(key, value);
        }
        command.output().expect("cannot execute agent-guard")
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_passes(output: &Output) {
    assert!(
        output.status.success(),
        "expected success, got {:?}\nstdout:\n{}\nstderr:\n{}",
        output.status.code(),
        stdout(output),
        stderr(output)
    );
}

fn assert_fails(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(1),
        "expected exit code 1\nstdout:\n{}\nstderr:\n{}",
        stdout(output),
        stderr(output)
    );
}

fn assert_contains(haystack: &str, needle: &str) {
    assert!(
        haystack.contains(needle),
        "expected {needle:?} in output:\n{haystack}"
    );
}

fn closed_api_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("cannot bind loopback port");
    let port = listener.local_addr().expect("cannot read loopback address").port();
    drop(listener);
    format!("http://127.0.0.1:{port}")
}

fn basic_zip(init_md: &str) -> Vec<u8> {
    build_zip(&[("init.md", init_md.as_bytes())])
}

#[test]
fn init_caches_release_asset_and_extracts_templates() {
    let archive = build_zip(&[
        ("init.md", b"# Blueprint\nExecute every step.\n"),
        ("rules.md", b"release rules\n"),
        ("skills/agent-guard/SKILL.md", b"release skill\n"),
        ("agent-guard.toml.exm", b"# example config\n"),
    ]);
    let server = ReleaseServer::start("v0.3.0", archive.clone());
    let repo = TestRepo::new();
    let output = repo.run(&["init"], &server.url(), &[]);
    assert_passes(&output);

    assert_eq!(repo.read(".agents/init.md"), "# Blueprint\nExecute every step.\n");
    assert_contains(&repo.read(".agents/rules.md"), "# Agent Rules");
    assert_contains(&repo.read("agent-guard.toml"), "max_file_lines = 600");
    assert!(!repo.path(".agents/agent-guard.toml").exists());
    assert_eq!(server.hits(), (1, 1));
    assert_eq!(
        fs::read(repo.cache_dir().join("agents-exm.zip")).expect("cached archive"),
        archive
    );
    let metadata = fs::read_to_string(repo.cache_dir().join("agents-exm.json"))
        .expect("cache metadata");
    assert_contains(&metadata, "\"tag\": \"v0.3.0\"");

    let text = stdout(&output);
    assert_contains(&text, "downloaded agents-exm.zip (v0.3.0)");
    assert_contains(&text, "created .agents/init.md");
    assert_contains(&text, "skipped (exists) .agents/rules.md");
    assert_contains(&text, "skipped (exists) agent-guard.toml");
    assert_contains(&text, "Run this prompt with your AI agent:");
    assert_contains(&text, PROMPT);
}

#[test]
fn init_reuses_cache_for_same_release_tag() {
    let server = ReleaseServer::start("v0.2.0", basic_zip("# Cached\n"));
    let repo = TestRepo::new();
    assert_passes(&repo.run(&["init"], &server.url(), &[]));
    let output = repo.run(&["init"], &server.url(), &[]);
    assert_passes(&output);
    assert_eq!(server.hits(), (2, 1));
    let text = stdout(&output);
    assert_contains(&text, "using cached agents-exm.zip (v0.2.0)");
    assert_contains(&text, "skipped (exists) .agents/init.md");
    assert_contains(&text, PROMPT);
}

#[test]
fn init_refreshes_cache_when_release_tag_changes_and_force_overwrites() {
    let first = build_zip(&[
        ("init.md", b"# Old blueprint\n"),
        ("agent-guard.toml.exm", b"# old config\n"),
    ]);
    let server = ReleaseServer::start("v0.2.0", first);
    let repo = TestRepo::new();
    assert_passes(&repo.run(&["init"], &server.url(), &[]));
    assert_eq!(repo.read(".agents/init.md"), "# Old blueprint\n");

    let second = build_zip(&[
        ("init.md", b"# New blueprint\n"),
        ("agent-guard.toml.exm", b"# new config\n"),
    ]);
    server.set_release("v0.3.0", second);
    let output = repo.run(&["init"], &server.url(), &[]);
    assert_passes(&output);
    assert_eq!(server.hits(), (2, 2));
    let text = stdout(&output);
    assert_contains(&text, "downloaded agents-exm.zip (v0.3.0)");
    assert_contains(&text, "skipped (exists) .agents/init.md");
    assert_contains(&text, "skipped (exists) agent-guard.toml");
    assert_eq!(repo.read(".agents/init.md"), "# Old blueprint\n");
    assert_contains(&repo.read("agent-guard.toml"), "max_file_lines = 600");
    let metadata = fs::read_to_string(repo.cache_dir().join("agents-exm.json"))
        .expect("cache metadata");
    assert_contains(&metadata, "\"tag\": \"v0.3.0\"");

    let forced = repo.run(&["init", "--force"], &server.url(), &[]);
    assert_passes(&forced);
    assert_eq!(server.hits(), (3, 2));
    let text = stdout(&forced);
    assert_contains(&text, "using cached agents-exm.zip (v0.3.0)");
    assert_contains(&text, "created .agents/init.md");
    assert_contains(&text, "created agent-guard.toml");
    assert_eq!(repo.read(".agents/init.md"), "# New blueprint\n");
    assert_eq!(repo.read("agent-guard.toml"), "# new config\n");
}

#[test]
fn init_uses_stale_cache_when_release_check_fails() {
    let server = ReleaseServer::start("v0.2.0", basic_zip("# Stale blueprint\n"));
    let repo = TestRepo::new();
    assert_passes(&repo.run(&["init"], &server.url(), &[]));
    fs::remove_file(repo.path(".agents/init.md")).expect("remove extracted init.md");

    let output = repo.run(&["init"], &closed_api_url(), &[]);
    assert_passes(&output);
    let text = stdout(&output);
    assert_contains(&text, "warning: cannot check agents-exm.zip release:");
    assert_contains(&text, "using stale cached agents-exm.zip");
    assert_eq!(repo.read(".agents/init.md"), "# Stale blueprint\n");
    assert_contains(&text, PROMPT);
}

#[test]
fn init_succeeds_offline_without_cache_and_uses_embedded_init() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"], &closed_api_url(), &[]);
    assert_passes(&output);
    let text = stdout(&output);
    assert_contains(&text, "warning: cannot check agents-exm.zip release:");
    assert_contains(&text, "created .agents/init.md");
    assert_contains(&text, "Run this prompt with your AI agent:");
    assert_contains(&text, PROMPT);
    let canonical = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".agents.exm/init.md");
    let expected = fs::read(canonical).expect("read canonical init blueprint");
    assert_eq!(
        fs::read(repo.path(".agents/init.md")).expect("read embedded init blueprint"),
        expected
    );
    assert!(!repo.cache_dir().join("agents-exm.zip").exists());
    assert!(repo.path("CLAUDE.md").is_file());
}

#[test]
fn init_rejects_unsafe_archive_entries_and_invalidates_cache() {
    let archive = build_zip(&[
        ("../escape.md", b"# Escape\n"),
        ("init.md", b"# Blueprint\n"),
    ]);
    let server = ReleaseServer::start("v0.2.0", archive);
    let repo = TestRepo::new();
    let output = repo.run(&["init"], &server.url(), &[]);
    assert_fails(&output);
    assert_contains(&stderr(&output), "unsafe archive entry `../escape.md`");
    assert!(!repo.path("escape.md").exists());
    assert!(!repo.path(".agents/escape.md").exists());
    assert!(!repo.path(".agents/init.md").exists());
    assert!(!repo.cache_dir().join("agents-exm.zip").exists());
    assert!(!repo.cache_dir().join("agents-exm.json").exists());
}

#[test]
fn init_rejects_corrupt_cached_archive() {
    let server = ReleaseServer::start("v0.2.0", b"not a zip archive".to_vec());
    let repo = TestRepo::new();
    let output = repo.run(&["init"], &server.url(), &[]);
    assert_fails(&output);
    assert_contains(&stderr(&output), "invalid zip archive");
    assert!(!repo.path(".agents/init.md").exists());
    assert!(!repo.cache_dir().join("agents-exm.zip").exists());
}

#[test]
fn init_run_fails_without_supported_agent_cli() {
    let server = ReleaseServer::start("v0.2.0", basic_zip("# Blueprint\n"));
    let repo = TestRepo::new();
    let empty_bin = repo.home.join("empty-bin");
    fs::create_dir_all(&empty_bin).expect("cannot create empty bin directory");
    let path = empty_bin.to_string_lossy().into_owned();
    let output = repo.run(&["init", "--run"], &server.url(), &[("PATH", &path)]);
    assert_fails(&output);
    assert_contains(&stderr(&output), "no supported local agent CLI found on PATH");
    assert_contains(&stderr(&output), "opencode, claude, codex");
    assert!(repo.path(".agents/init.md").is_file());
}

#[test]
fn init_run_launches_detected_agent_cli_with_prompt() {
    let server = ReleaseServer::start("v0.2.0", basic_zip("# Blueprint\n"));
    let repo = TestRepo::new();
    let fake_bin = repo.home.join("fake-bin");
    fs::create_dir_all(&fake_bin).expect("cannot create fake bin directory");
    let args_file = repo.home.join("agent-args.txt");
    write_fake_agent(&fake_bin);
    let path = fake_bin.to_string_lossy().into_owned();
    let args_path = args_file.to_string_lossy().into_owned();
    let output = repo.run(
        &["init", "--run"],
        &server.url(),
        &[("PATH", &path), ("AGENT_OUT", &args_path)],
    );
    assert_passes(&output);
    assert!(!stdout(&output).contains("Run this prompt with your AI agent:"));
    let recorded = fs::read_to_string(&args_file).expect("cannot read fake agent arguments");
    assert_contains(&recorded, PROMPT);
    #[cfg(unix)]
    assert_contains(&recorded, "run\n");
    #[cfg(windows)]
    assert_contains(&recorded, "run ");
}

#[cfg(unix)]
fn write_fake_agent(dir: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;

    let script = dir.join("opencode");
    fs::write(
        &script,
        "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$AGENT_OUT\"\n",
    )
    .expect("cannot write fake agent");
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
        .expect("cannot mark fake agent executable");
}

#[cfg(windows)]
fn write_fake_agent(dir: &std::path::Path) {
    let script = dir.join("opencode.cmd");
    fs::write(&script, "@echo off\r\n> \"%AGENT_OUT%\" echo %*\r\n")
        .expect("cannot write fake agent");
}
