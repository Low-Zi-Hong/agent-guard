//! End-to-end tests for terse check output, incremental scanning, and opt-in checks.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const POINTER: &str = "Read AGENTS.md and .agents/rules.md before taking any action.";

const LIMITS_JSON: &str = r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": {}, "functions": {}, "markdown": {} },
  "generated": {}
}
"#;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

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
        let root = base.join(format!("agent-guard-modes-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-modes-{pid}-{nanos}-{id}-home"));
        fs::create_dir_all(&root).expect("cannot create temporary repository");
        fs::create_dir_all(&home).expect("cannot create temporary home");
        Self { root, home }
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

    fn remove(&self, relative: &str) {
        fs::remove_file(self.path(relative)).expect("cannot remove test file");
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_agent-guard"))
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .output()
            .expect("cannot execute agent-guard")
    }

    fn git(&self, args: &[&str]) {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .env("GIT_AUTHOR_NAME", "agent-guard-test")
            .env("GIT_AUTHOR_EMAIL", "test@example.com")
            .env("GIT_COMMITTER_NAME", "agent-guard-test")
            .env("GIT_COMMITTER_EMAIL", "test@example.com")
            .output()
            .expect("cannot run git");
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn init_and_commit(&self) {
        self.git(&["init", "-q"]);
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", "init"]);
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

fn base_repo() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo
}

#[test]
fn missing_baseline_reports_oversized_file_with_fix_hint() {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("src/app.js", &"value += 1;\n".repeat(723));
    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert!(
        stderr(&output).contains(
            "src/app.js: 723 lines (max 600) — split into focused modules; do not minify"
        ),
        "unexpected stderr:\n{}",
        stderr(&output)
    );
}

#[test]
fn css_and_html_are_excluded_from_line_limits() {
    let repo = base_repo();
    let mut css = String::new();
    for index in 0..175 {
        css.push_str(&format!(".rule{index} {{\n  color: red;\n  margin: 0;\n}}\n"));
    }
    css.push_str("/* end */\n");
    repo.write("src/style.css", &css);
    repo.write("src/page.html", &"<div>content</div>\n".repeat(701));
    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output).trim(), "OK");
    assert_eq!(stderr(&output), "");
}

#[test]
fn spec_mirror_and_handoff_checks_are_opt_in() {
    let repo = base_repo();
    repo.write("src/lib.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output).trim(), "OK");
    assert_eq!(stderr(&output), "");

    repo.write(
        "agent-guard.toml",
        "spec_mirror_mode = \"warn\"\nenforce_handoff = true\n",
    );
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(text.contains("src/lib.rs: missing mirrored spec spec/lib.md"), "{text}");
    assert!(text.contains(".agents/handoff.md: missing handoff log"), "{text}");

    repo.write("agent-guard.toml", "handoff = true\n");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains(".agents/handoff.md: missing handoff log"));
}

#[test]
fn check_all_scans_unchanged_committed_files() {
    let repo = base_repo();
    repo.write("src/app.js", &"value += 1;\n".repeat(723));
    repo.init_and_commit();

    let incremental = repo.run(&["check"]);
    assert!(incremental.status.success(), "stderr:\n{}", stderr(&incremental));
    assert_eq!(stdout(&incremental).trim(), "OK");

    let full = repo.run(&["check", "--all"]);
    assert_eq!(full.status.code(), Some(1));
    assert!(
        stderr(&full).contains("src/app.js: 723 lines (max 600)"),
        "unexpected stderr:\n{}",
        stderr(&full)
    );
}

#[test]
fn check_default_scans_changed_and_untracked_files() {
    let repo = base_repo();
    repo.write("src/small.js", "const value = 1;\n");
    repo.init_and_commit();
    repo.write("src/small.js", &"value += 1;\n".repeat(650));
    repo.write("src/untracked.js", &"value += 1;\n".repeat(610));

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(&output);
    assert!(text.contains("src/small.js: 650 lines (max 600)"), "{text}");
    assert!(text.contains("src/untracked.js: 610 lines (max 600)"), "{text}");
}

#[test]
fn check_skips_deleted_files_in_incremental_scan() {
    let repo = base_repo();
    repo.write("src/gone.js", "const value = 1;\n");
    repo.init_and_commit();
    repo.remove("src/gone.js");

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output).trim(), "OK");
    assert_eq!(stderr(&output), "");
}
