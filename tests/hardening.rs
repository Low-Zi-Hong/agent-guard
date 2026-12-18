//! Regression tests for shrink-only cap enforcement and `--base` checks.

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
        let root = base.join(format!("agent-guard-hardening-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-hardening-{pid}-{nanos}-{id}-home"));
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

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
    }

    fn init_and_commit(&self) {
        self.git(&["init", "-q"]);
        self.commit("init");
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

fn cap_json(file_cap: usize) -> String {
    format!(
        r#"{{
  "limits": {{ "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 }},
  "caps": {{ "files": {{ "src/legacy.js": {file_cap} }}, "functions": {{}}, "markdown": {{}} }},
  "generated": {{}}
}}
"#
    )
}

fn legacy_repo(lines: usize, cap: usize) -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", "max_file_lines = 600\n");
    repo.write(".file-sizes.json", &cap_json(cap));
    repo.write("src/legacy.js", &"value += 1;\n".repeat(lines));
    repo.init_and_commit();
    repo
}

#[test]
fn manual_cap_raise_is_rejected_against_head() {
    let repo = legacy_repo(700, 700);
    repo.write(".file-sizes.json", &cap_json(701));

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL .file-sizes.json:1 ratchet_raise 701/700 → cap raised for src/legacy.js; revert or obtain owner approval\n"
    );
}

#[test]
fn manual_cap_raise_is_rejected_against_explicit_base() {
    let repo = legacy_repo(700, 700);
    repo.write(".file-sizes.json", &cap_json(701));
    repo.commit("raise cap");

    let clean = repo.run(&["check"]);
    assert!(clean.status.success(), "stderr:\n{}", stderr(&clean));
    assert_eq!(stdout(&clean), "OK (0 files checked; use --all in CI)\n");

    let output = repo.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL .file-sizes.json:1 ratchet_raise 701/700 → cap raised for src/legacy.js; revert or obtain owner approval\n"
    );
}

#[test]
fn lowering_or_removing_a_cap_passes() {
    let repo = legacy_repo(700, 700);
    repo.write(".file-sizes.json", &cap_json(650));
    repo.write("src/legacy.js", &"value += 1;\n".repeat(640));

    let lowered = repo.run(&["check"]);
    assert!(lowered.status.success(), "stderr:\n{}", stderr(&lowered));
    assert_eq!(stdout(&lowered), "OK\n");
    assert_eq!(stderr(&lowered), "");

    repo.write(".file-sizes.json", LIMITS_JSON);
    repo.write("src/legacy.js", &"value += 1;\n".repeat(500));

    let removed = repo.run(&["check"]);
    assert!(removed.status.success(), "stderr:\n{}", stderr(&removed));
    assert_eq!(stdout(&removed), "OK\n");
    assert_eq!(stderr(&removed), "");
}

#[test]
fn baseline_refuses_cap_raise_until_allow_raise() {
    let repo = legacy_repo(700, 700);
    repo.write("src/legacy.js", &"value += 1;\n".repeat(701));

    let refused = repo.run(&["baseline"]);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(stdout(&refused), "");
    let message = stderr(&refused);
    assert!(
        message.contains("refusing to raise 1 cap(s): src/legacy.js (700 → 701)"),
        "stderr:\n{message}"
    );
    assert!(message.contains("--allow-raise"), "stderr:\n{message}");
    let unchanged = fs::read_to_string(repo.path(".file-sizes.json")).expect("read baseline");
    assert_eq!(unchanged, cap_json(700));

    let allowed = repo.run(&["baseline", "--allow-raise"]);
    assert!(allowed.status.success(), "stderr:\n{}", stderr(&allowed));
    let updated = fs::read_to_string(repo.path(".file-sizes.json")).expect("read baseline");
    assert!(
        updated.contains("\"src/legacy.js\": 701"),
        "baseline:\n{updated}"
    );
}

#[test]
fn clean_checkout_reports_zero_checked_files() {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo.write("src/app.js", "const value = 1;\n");
    repo.init_and_commit();

    let incremental = repo.run(&["check"]);
    assert!(
        incremental.status.success(),
        "stderr:\n{}",
        stderr(&incremental)
    );
    assert_eq!(
        stdout(&incremental),
        "OK (0 files checked; use --all in CI)\n"
    );
    assert_eq!(stderr(&incremental), "");

    let full = repo.run(&["check", "--all"]);
    assert!(full.status.success(), "stderr:\n{}", stderr(&full));
    assert_eq!(stdout(&full), "OK\n");
}

#[test]
fn base_ref_catches_committed_long_function() {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo.write("src/lib.js", "const value = 1;\n");
    repo.init_and_commit();

    let mut source = String::from("function big() {\n");
    for index in 0..118 {
        source.push_str(&format!("  value += {index};\n"));
    }
    source.push_str("}\n");
    repo.write("src/lib.js", &source);
    repo.commit("add long function");

    let clean = repo.run(&["check"]);
    assert!(clean.status.success(), "stderr:\n{}", stderr(&clean));
    assert_eq!(stdout(&clean), "OK (0 files checked; use --all in CI)\n");

    let output = repo.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/lib.js:1 fn_lines 120/80 → extract helper functions; do not collapse lines\n"
    );
}
