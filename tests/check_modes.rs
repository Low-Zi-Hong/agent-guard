//! End-to-end tests for terse check output, incremental scanning, and opt-in checks.

use std::fs;
use std::io::Write;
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

    fn append(&self, relative: &str, contents: &str) {
        let path = self.path(relative);
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap_or_else(|error| panic!("cannot open {}: {error}", path.display()));
        file.write_all(contents.as_bytes())
            .unwrap_or_else(|error| panic!("cannot append to {}: {error}", path.display()));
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
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n");
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo
}

fn ratchet_test_repo() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", "max_file_lines = 600\n");
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": { "src/legacy.js": 700 }, "functions": {}, "markdown": {} },
  "generated": {}
}
"#,
    );
    repo.write("src/legacy.js", &"value += 1;\n".repeat(700));
    repo.write("src/other.js", &"value += 1;\n".repeat(700));
    repo.init_and_commit();
    repo
}

fn edited_700_line_source(first_line: &str) -> String {
    format!("{first_line}\n{}", "value += 1;\n".repeat(699))
}

#[test]
fn missing_baseline_reports_oversized_file_with_fix_hint() {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n");
    repo.write("src/app.js", &"value += 1;\n".repeat(723));
    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/app.js:1 file_lines 723/600 → split into focused modules; do not minify\n"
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
        "forbidden_paths_mode = \"off\"\nspec_mirror_mode = \"warn\"\nenforce_handoff = true\n",
    );
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "WARN src/lib.rs:1 spec_mirror 0/1 → create spec/lib.md with In/Out/Flow contract\n\
         FAIL .agents/handoff.md:1 handoff 0/1 → create .agents/handoff.md or set enforce_handoff = false\n"
    );

    repo.write(
        "agent-guard.toml",
        "forbidden_paths_mode = \"off\"\nhandoff = true\n",
    );
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        stderr(&output),
        "FAIL .agents/handoff.md:1 handoff 0/1 → create .agents/handoff.md or set enforce_handoff = false\n"
    );
}

#[test]
fn check_all_scans_unchanged_committed_files() {
    let repo = base_repo();
    repo.write("src/app.js", &"value += 1;\n".repeat(723));
    repo.init_and_commit();

    let incremental = repo.run(&["check"]);
    assert!(incremental.status.success(), "stderr:\n{}", stderr(&incremental));
    assert_eq!(stdout(&incremental), "OK\n");
    assert_eq!(
        stderr(&incremental),
        "INFO 0 files checked; use --all in CI\n"
    );

    let full = repo.run(&["check", "--all"]);
    assert_eq!(full.status.code(), Some(1));
    assert_eq!(
        stderr(&full),
        "FAIL src/app.js:1 file_lines 723/600 → split into focused modules; do not minify\n"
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
    assert_eq!(
        stderr(&output),
        "FAIL src/small.js:1 file_lines 650/600 → split into focused modules; do not minify\n\
         FAIL src/untracked.js:1 file_lines 610/600 → split into focused modules; do not minify\n"
    );
}

#[test]
fn incremental_check_measures_whole_file_not_only_added_lines() {
    let repo = base_repo();
    let initial = "value += 1;\n".repeat(590);
    repo.write("src/big.js", &initial);
    repo.init_and_commit();
    repo.append("src/big.js", &"value += 1;\n".repeat(15));

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/big.js:1 file_lines 605/600 → split into focused modules; do not minify\n"
    );
}

#[test]
fn check_skips_deleted_files_in_incremental_scan() {
    let repo = base_repo();
    repo.write("src/gone.js", "const value = 1;\n");
    repo.init_and_commit();
    repo.remove("src/gone.js");

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "INFO 0 files checked; use --all in CI\n"
    );
}

#[test]
fn function_over_limit_uses_start_line_and_fn_lines_contract() {
    let repo = base_repo();
    let mut source = String::from("const value = 1;\n\nfunction big() {\n");
    for index in 0..90 {
        source.push_str(&format!("  value += {index};\n"));
    }
    source.push_str("}\n");
    repo.write("src/big.js", &source);
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/big.js:3 fn_lines 92/80 → extract helper functions; do not collapse lines\n"
    );
}

#[test]
fn markdown_over_limit_uses_md_lines_contract() {
    let repo = base_repo();
    repo.write("src/keep.js", "const keep = 1;\n");
    repo.write("docs.md", &"line\n".repeat(260));
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL docs.md:1 md_lines 260/250 → trim prose or split contract details\n"
    );
}

#[test]
fn ratchet_regression_uses_ratchet_contract() {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n");
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": { "src/app.js": 650 }, "functions": {}, "markdown": {} },
  "generated": {}
}
"#,
    );
    repo.write("src/app.js", &"value += 1;\n".repeat(660));
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/app.js:1 ratchet 660/650 → file exceeds .file-sizes.json cap (650); shrink or revert\n"
    );
}

#[test]
fn function_ratchet_regression_appends_assumptions_after_failure() {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n");
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": {}, "functions": { "src/capped.js::big@4": 85 }, "markdown": {} },
  "generated": {}
}
"#,
    );
    let mut source = String::from(
        "const value = 1;\n// [ASSUMPTION] capped function\n\nfunction big() {\n",
    );
    for index in 0..90 {
        source.push_str(&format!("  value += {index};\n"));
    }
    source.push_str("}\n");
    repo.write("src/capped.js", &source);
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/capped.js:1 ratchet 92/85 → file exceeds .file-sizes.json cap (85); shrink or revert\n\
         INFO assumptions 1 → list and confirm each [ASSUMPTION] in your final report\n"
    );
}

#[test]
fn invalid_baseline_reports_parse_error_contract() {
    let repo = base_repo();
    repo.write("src/keep.js", "const keep = 1;\n");
    repo.write(".file-sizes.json", "{ invalid json\n");
    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL .file-sizes.json:1 parse_error 0/1 → scanner could not parse file; fix syntax or inspect manually\n"
    );
}

#[test]
fn full_scan_reports_assumptions_and_excludes_governance_files() {
    let repo = base_repo();
    repo.write(
        "src/notes.rs",
        "// [ASSUMPTION] cache may be stale\npub fn noop() {}\n",
    );
    repo.write(".agents/rules.md", "[ASSUMPTION] excluded\n");
    repo.write(".agents.exm/rules.md", "[ASSUMPTION] excluded\n");
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n# [ASSUMPTION] excluded\n");
    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "INFO assumptions 1 → list and confirm each [ASSUMPTION] in your final report\n"
    );

    let json = repo.run(&["check", "--all", "--json"]);
    assert!(json.status.success());
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&json)).expect("check --json must stay valid JSON");
    assert_eq!(value["passed"], true);
    assert_eq!(stderr(&json), "");
}

#[test]
fn assumption_scan_ignores_non_source_and_excluded_paths() {
    let repo = base_repo();
    repo.write("src/keep.js", "const keep = 1;\n");
    repo.write("spec/ignored.rs", "// [ASSUMPTION] spec\n");
    repo.write("docs/ignored.js", "// [ASSUMPTION] docs\n");
    repo.write("tests/ignored.rs", "// [ASSUMPTION] tests\n");
    repo.write("notes.md", "<!-- [ASSUMPTION] markdown -->\n");
    repo.write("src/notes.txt", "[ASSUMPTION] unsupported extension\n");
    repo.write(".agents/ignored.js", "// [ASSUMPTION] agents\n");
    repo.write(".agents.exm/ignored.rs", "// [ASSUMPTION] agents exm\n");
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n# [ASSUMPTION] config\n");
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": {}, "functions": {}, "markdown": {} },
  "generated": { "ignored": "[ASSUMPTION] sizes" }
}
"#,
    );

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn incremental_observations_count_only_added_and_untracked_lines() {
    let repo = base_repo();
    repo.write("src/old.js", "// [ASSUMPTION] existing\nconst old = 1;\n");
    repo.write("docs/tracked.js", "const tracked = 1;\n");
    repo.init_and_commit();
    repo.write(
        "src/old.js",
        "// [ASSUMPTION] existing\n// [ASSUMPTION] added\nconst old = 2;\n",
    );
    repo.write("src/new.js", "// [ASSUMPTION] untracked\n");
    repo.write(
        "docs/tracked.js",
        "const tracked = 1;\n// [ASSUMPTION] excluded diff\n",
    );
    repo.write("spec/extra.rs", "// [ASSUMPTION] excluded spec\n");
    repo.write("docs/extra.js", "// [ASSUMPTION] excluded docs\n");
    repo.write("tests/extra.rs", "// [ASSUMPTION] excluded tests\n");
    repo.write("notes.md", "<!-- [ASSUMPTION] excluded markdown -->\n");
    repo.write(".agents/extra.md", "[ASSUMPTION] excluded\n");
    repo.write(".agents.exm/extra.md", "[ASSUMPTION] excluded\n");
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n# [ASSUMPTION] excluded\n");

    let incremental = repo.run(&["check"]);
    assert!(incremental.status.success(), "stderr:\n{}", stderr(&incremental));
    assert_eq!(stdout(&incremental), "OK\n");
    assert_eq!(
        stderr(&incremental),
        "INFO assumptions 2 → list and confirm each [ASSUMPTION] in your final report\n"
    );

    let full = repo.run(&["check", "--all"]);
    assert!(full.status.success(), "stderr:\n{}", stderr(&full));
    assert_eq!(stdout(&full), "OK\n");
    assert_eq!(
        stderr(&full),
        "INFO assumptions 3 → list and confirm each [ASSUMPTION] in your final report\n"
    );
}

#[test]
fn incremental_ratchet_allows_edit_within_cap() {
    let repo = ratchet_test_repo();
    repo.write("src/legacy.js", &edited_700_line_source("const start = 1;"));

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn incremental_ratchet_reports_growth_over_cap() {
    let repo = ratchet_test_repo();
    repo.append("src/legacy.js", &"value += 1;\n".repeat(10));

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/legacy.js:1 ratchet 710/700 → file exceeds .file-sizes.json cap (700); shrink or revert\n"
    );
}

#[test]
fn incremental_ratchet_allows_shrink_and_keeps_baseline() {
    let repo = ratchet_test_repo();
    let before = fs::read_to_string(repo.path(".file-sizes.json")).expect("read baseline");
    repo.write("src/legacy.js", &"value += 1;\n".repeat(650));

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
    let after = fs::read_to_string(repo.path(".file-sizes.json")).expect("read baseline");
    assert_eq!(after, before);
}

#[test]
fn incremental_ratchet_fails_for_edited_uncapped_file() {
    let repo = ratchet_test_repo();
    repo.write("src/other.js", &edited_700_line_source("const other = 1;"));

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/other.js:1 file_lines 700/600 → split into focused modules; do not minify\n"
    );
}
