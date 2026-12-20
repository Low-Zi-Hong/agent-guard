//! Acceptance tests for v0.1.5 Part A: app path handling, config errors, and init defaults.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const POINTER: &str = "Read AGENTS.md and .agents/rules.md before taking any action.";
const WARN_SUFFIX: &str =
    " → human: edit [[apps]] in agent-guard.toml (agents must not edit it)\n";
const CONFIG_SUFFIX: &str = " → human must fix; agents must not edit this file\n";

static COUNTER: AtomicUsize = AtomicUsize::new(0);

struct TestRepo {
    root: PathBuf,
    home: PathBuf,
    api_url: String,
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
        let root = base.join(format!("agent-guard-v015-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-v015-{pid}-{nanos}-{id}-home"));
        fs::create_dir_all(&root).expect("cannot create temporary repository");
        fs::create_dir_all(&home).expect("cannot create temporary home");
        Self {
            root,
            home,
            api_url: closed_api_url(),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn write(&self, relative: &str, contents: &str) {
        let path = self.path(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("cannot create parent directory");
        }
        fs::write(&path, contents).expect("cannot write test file");
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative)).expect("cannot read test file")
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_agent-guard"))
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("GITHUB_API_URL", &self.api_url)
            .output()
            .expect("cannot execute agent-guard")
    }
}

impl Drop for TestRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
        let _ = fs::remove_dir_all(&self.home);
    }
}

fn closed_api_url() -> String {
    let listener =
        std::net::TcpListener::bind("127.0.0.1:0").expect("cannot bind a loopback port");
    let port = listener
        .local_addr()
        .expect("cannot read the loopback address")
        .port();
    drop(listener);
    format!("http://127.0.0.1:{port}")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn repo_with_config(toml: &str) -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", toml);
    repo
}

#[test]
fn missing_app_root_is_silent_when_spec_mode_is_off() {
    let repo = repo_with_config(
        "spec_mirror_mode = \"off\"\nforbidden_paths_mode = \"off\"\n\n[[apps]]\nname = \"api\"\nroot = \"api\"\n\
         src_dir = \"src\"\nspec_dir = \"spec\"\n",
    );
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(0), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn missing_app_root_warns_when_spec_mode_is_error() {
    let repo = repo_with_config(
        "spec_mirror_mode = \"error\"\nforbidden_paths_mode = \"off\"\n\n[[apps]]\nname = \"api\"\nroot = \"api\"\n\
         src_dir = \"src\"\nspec_dir = \"spec\"\n",
    );
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(0), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    let expected = format!("WARN apps.api src_dir 'api/src' not found{WARN_SUFFIX}");
    assert_eq!(stderr(&output), expected);
}

#[test]
fn missing_src_dir_under_existing_root_warns_in_warn_mode() {
    let repo = repo_with_config(
        "spec_mirror_mode = \"warn\"\nforbidden_paths_mode = \"off\"\n\n[[apps]]\nname = \"api\"\nroot = \"api\"\n\
         src_dir = \"app\"\nspec_dir = \"spec\"\n",
    );
    fs::create_dir_all(repo.path("api")).expect("cannot create app root");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(0), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    let expected = format!("WARN apps.api src_dir 'api/app' not found{WARN_SUFFIX}");
    assert_eq!(stderr(&output), expected);
}

#[test]
fn missing_default_src_dir_warns_without_configuring_apps() {
    let repo = repo_with_config("forbidden_paths_mode = \"off\"\nspec_mirror_mode = \"error\"\n");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(0), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    let expected = format!("WARN apps.root src_dir 'src' not found{WARN_SUFFIX}");
    assert_eq!(stderr(&output), expected);
    assert!(!stderr(&output).contains("src_error"));
    assert!(!stderr(&output).contains("src_unreadable"));
}

#[test]
fn unknown_enum_value_exits_two_with_config_diagnostic() {
    let repo = repo_with_config("max_file_lines = 600\nspec_mirror_mode = \"bogus\"\n");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(2), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    let error = stderr(&output);
    assert!(
        error.starts_with("CONFIG agent-guard.toml:2 "),
        "stderr:\n{error}"
    );
    assert!(error.ends_with(CONFIG_SUFFIX), "stderr:\n{error}");
}

#[test]
fn malformed_toml_exits_two_with_config_diagnostic() {
    let repo = repo_with_config("spec_mirror_mode = [\n");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(2), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    let error = stderr(&output);
    assert!(
        error.starts_with("CONFIG agent-guard.toml:"),
        "stderr:\n{error}"
    );
    assert!(error.ends_with(CONFIG_SUFFIX), "stderr:\n{error}");
}

#[test]
fn ordinary_policy_failure_still_exits_one() {
    let repo = TestRepo::new();
    repo.write("agent-guard.toml", "spec_mirror_mode = \"off\"\n");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    assert!(
        stderr(&output).starts_with("FAIL CLAUDE.md:1 claude_pointer 0/1 "),
        "stderr:\n{}",
        stderr(&output)
    );
}

#[test]
fn init_detects_laravel_app_source_dir() {
    let repo = TestRepo::new();
    repo.write("composer.json", "{}\n");
    repo.write("artisan", "#!/usr/bin/env php\n");
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let config = repo.read("agent-guard.toml");
    assert!(config.contains("src_dir = \"app\""), "config:\n{config}");
    assert!(!config.contains("src_dir = \"src\""), "config:\n{config}");
    assert!(repo.path("app").is_dir(), "missing app/");
    assert!(repo.path("spec").is_dir(), "missing spec/");
    assert!(!repo.path("src").exists(), "src/ must not be created");
}

#[test]
fn init_without_source_dir_skips_empty_dirs_and_apps_block() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert!(!repo.path("src").exists(), "src/ must not be created");
    assert!(!repo.path("spec").exists(), "spec/ must not be created");
    let config = repo.read("agent-guard.toml");
    assert!(!config.contains("[[apps]]"), "config:\n{config}");
    assert!(!config.contains("src_dir"), "config:\n{config}");
    assert!(repo.path("AGENTS.md").is_file(), "missing AGENTS.md");
    assert!(repo.path("CLAUDE.md").is_file(), "missing CLAUDE.md");
}

#[test]
fn init_with_existing_src_keeps_src_layout_and_creates_spec() {
    let repo = TestRepo::new();
    fs::create_dir_all(repo.path("src")).expect("cannot create src");
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let config = repo.read("agent-guard.toml");
    assert!(config.contains("src_dir = \"src\""), "config:\n{config}");
    assert!(config.contains("[[apps]]"), "config:\n{config}");
    assert!(repo.path("src").is_dir(), "missing src/");
    assert!(repo.path("spec").is_dir(), "missing spec/");
}
