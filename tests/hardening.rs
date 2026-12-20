//! Regression tests for shrink-only caps, `--base` checks, and hardening guards.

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

fn clean_repo() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n");
    repo.write(".file-sizes.json", LIMITS_JSON);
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
        "FAIL .file-sizes.json:1 cap_raised 701/700 → cap raised for src/legacy.js; revert or obtain owner approval\n"
    );
}

#[test]
fn manual_cap_raise_is_rejected_against_explicit_base() {
    let repo = legacy_repo(700, 700);
    repo.write(".file-sizes.json", &cap_json(701));
    repo.commit("raise cap");

    let clean = repo.run(&["check"]);
    assert!(clean.status.success(), "stderr:\n{}", stderr(&clean));
    assert_eq!(stdout(&clean), "OK\n");
    assert_eq!(
        stderr(&clean),
        "INFO 0 files checked; use --all in CI\n"
    );

    let output = repo.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL .file-sizes.json:1 cap_raised 701/700 → cap raised for src/legacy.js; revert or obtain owner approval\n"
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
    assert_eq!(stdout(&incremental), "OK\n");
    assert_eq!(
        stderr(&incremental),
        "INFO 0 files checked; use --all in CI\n"
    );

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
    assert_eq!(stdout(&clean), "OK\n");
    assert_eq!(
        stderr(&clean),
        "INFO 0 files checked; use --all in CI\n"
    );

    let output = repo.run(&["check", "--base", "HEAD~1"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/lib.js:1 fn_lines 120/80 → extract helper functions; do not collapse lines\n"
    );
}

#[test]
fn modern_js_and_ts_extensions_get_full_checks() {
    for extension in ["mjs", "cjs", "mts"] {
        let repo = clean_repo();
        let mut source = String::from("function big() {\n");
        for index in 0..98 {
            source.push_str(&format!("  value += {index};\n"));
        }
        source.push_str("}\n");
        source.push_str(&"value += 1;\n".repeat(600));
        repo.write(&format!("src/module.{extension}"), &source);

        let output = repo.run(&["check", "--all"]);
        assert_eq!(
            output.status.code(),
            Some(1),
            "missing failure for .{extension}: {}",
            stderr(&output)
        );
        assert_eq!(stdout(&output), "");
        assert_eq!(
            stderr(&output),
            format!(
                "FAIL src/module.{extension}:1 file_lines 700/600 → split into focused modules; do not minify\n\
                 FAIL src/module.{extension}:1 fn_lines 100/80 → extract helper functions; do not collapse lines\n"
            )
        );
    }
}

#[test]
fn unsupported_languages_emit_one_skipped_summary() {
    let repo = clean_repo();
    repo.write("src/a.go", "package main\n");
    repo.write("src/b.go", "package main\n");
    repo.write("src/C.java", "class C {}\n");
    repo.write("src/App.vue", "<template />\n");
    repo.write("src/run.sh", "echo ok\n");

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "INFO skipped 4 unsupported files (.go ×2, .java ×1, .vue ×1)\n"
    );

    let json = repo.run(&["check", "--all", "--json"]);
    assert!(json.status.success(), "stderr:\n{}", stderr(&json));
    assert_eq!(stderr(&json), "");
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&json)).expect("check --json must stay valid JSON");
    assert_eq!(value["passed"], true);
}

#[test]
fn unsupported_language_files_get_language_agnostic_file_limits() {
    let repo = clean_repo();
    repo.write("src/tool.go", &"value += 1\n".repeat(700));

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/tool.go:1 file_lines 700/600 → split into focused modules; do not minify\n\
         INFO skipped 1 unsupported files (.go ×1)\n"
    );
}

#[test]
fn minified_line_fails_while_urls_comments_ignores_and_assets_pass() {
    let repo = clean_repo();
    repo.write(
        "agent-guard.toml",
        "forbidden_paths_mode = \"off\"\nmax_line_length = 200\n\
         line_length_ignore = [\"src/generated/*\", \"allow-long-line\"]\n",
    );
    let comment = format!("// {}", "comment ".repeat(30));
    let url_line = format!(
        "const endpoint = \"https://example.com/{}\";",
        "a".repeat(180)
    );
    let ignored = format!(
        "const marker = \"allow-long-line\"; // {}",
        "x".repeat(190)
    );
    let minified = format!("function compact(){{{}}}", "value+=1;".repeat(40));
    let actual = minified.chars().count();
    let source = format!("{comment}\n{url_line}\n{ignored}\n{minified}\n");
    repo.write("src/app.js", &source);
    repo.write(
        "src/generated/huge.js",
        &format!("const huge = \"{}\";\n", "x".repeat(250)),
    );
    repo.write(
        "src/bundle.min.js",
        &format!("const minified = \"{}\";\n", "x".repeat(250)),
    );
    repo.write(
        "package-lock.json",
        &format!("{{\n{}\n}}\n", "  \"x\": 1,\n".repeat(700)),
    );

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        format!(
            "FAIL src/app.js:4 line_length {actual}/200 → split the line; do not minify\n"
        )
    );
}

#[test]
fn custom_max_line_length_is_applied() {
    let repo = clean_repo();
    repo.write(
        "agent-guard.toml",
        "forbidden_paths_mode = \"off\"\nmax_line_length = 60\n",
    );
    let long_line = format!("const compact = \"{}\";", "x".repeat(60));
    repo.write("src/app.js", &format!("{long_line}\n"));

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1), "stderr:\n{}", stderr(&output));
    assert_eq!(
        stderr(&output),
        format!(
            "FAIL src/app.js:1 line_length {}/60 → split the line; do not minify\n",
            long_line.chars().count()
        )
    );
}

#[test]
fn python_multiline_docstrings_do_not_hide_functions() {
    for quote in ["\"\"\"", "'''"] {
        let other = if quote == "\"\"\"" { "'''" } else { "\"\"\"" };
        let repo = clean_repo();
        let mut source = String::from("def long_function():\n");
        source.push_str(&format!(
            "    {quote}Docstring with 'single' and \"double\" # comment\n"
        ));
        source.push_str(&format!(
            "    still inside {other} with # and // markers\n"
        ));
        source.push_str(&format!("    {quote}\n"));
        while source.lines().count() < 99 {
            source.push_str("    value += 1\n");
        }
        source.push_str("    return value\n");
        repo.write("src/lib.py", &source);

        let count = repo.run(&["count", "src/lib.py", "--json"]);
        assert!(count.status.success(), "count stderr:\n{}", stderr(&count));
        let value: serde_json::Value =
            serde_json::from_str(&stdout(&count)).expect("count --json must be valid JSON");
        let functions = value["files"][0]["functions"]
            .as_array()
            .expect("functions array");
        assert_eq!(functions.len(), 1, "quote {quote}");
        assert_eq!(functions[0]["name"], "long_function");
        assert_eq!(functions[0]["lines"], 100);
        assert_eq!(functions[0]["status"], "OVER");

        let check = repo.run(&["check", "--all"]);
        assert_eq!(check.status.code(), Some(1), "quote {quote}");
        assert_eq!(stdout(&check), "");
        assert_eq!(
            stderr(&check),
            "FAIL src/lib.py:1 fn_lines 100/80 → extract helper functions; do not collapse lines\n"
        );
    }
}
