//! Regression tests for the finalized v0.1.4 scope items.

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

const FORBIDDEN_ENTRIES: &[&str] = &[
    ".claude/",
    ".cursor/",
    ".gemini/",
    ".junie/",
    ".windsurf/",
    ".roo/",
    ".continue/",
    ".agent/",
    ".clinerules",
    ".cursorrules",
    ".windsurfrules",
    ".github/copilot-instructions.md",
    "AGENT.md",
    ".aider*",
];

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
        let root = base.join(format!("agent-guard-v014-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-v014-{pid}-{nanos}-{id}-home"));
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
        self.run_env(args, &[])
    }

    fn run_env(&self, args: &[&str], env: &[(&str, &str)]) -> Output {
        self.command(args, env)
            .output()
            .expect("cannot execute agent-guard")
    }

    fn command(&self, args: &[&str], env: &[(&str, &str)]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_agent-guard"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("GITHUB_API_URL", &self.api_url);
        for (key, value) in env {
            command.env(key, value);
        }
        command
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

fn base_repo(toml: &str) -> TestRepo {
    let repo = TestRepo::new();
    fs::create_dir_all(repo.path("src")).expect("cannot create src directory");
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    let toml = if toml.contains("forbidden_paths_mode") {
        toml.to_string()
    } else {
        format!("forbidden_paths_mode = \"off\"\n{toml}")
    };
    repo.write("agent-guard.toml", &toml);
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo
}

fn six_line_spec() -> String {
    "# lib\n\n## add\n\n- Input: two numbers\n- Output: sum\n- Flow: add\n- Helpers: none\n".to_string()
}

#[test]
fn forbidden_paths_reports_tracked_tool_files_and_allows_agents() {
    let repo = base_repo("forbidden_paths_mode = \"error\"\n");
    repo.write(".claude/settings.json", "{}\n");
    repo.write(".agent/state.txt", "state\n");
    repo.write(".aider.conf.yml", "model: x\n");
    repo.write("AGENT.md", "duplicate\n");
    repo.write(".github/copilot-instructions.md", "instructions\n");
    repo.write(".agents/rules.md", "rules\n");
    repo.write(".agents.exm/rules.md", "rules\n");
    repo.init_and_commit();

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    let line = "FAIL {path}:1 forbidden_path 1/0 → git rm --cached it and add to .gitignore\n";
    let expected = [
        ".agent/state.txt",
        ".aider.conf.yml",
        ".claude/settings.json",
        ".github/copilot-instructions.md",
        "AGENT.md",
    ]
    .iter()
    .map(|path| line.replace("{path}", path))
    .collect::<String>();
    assert_eq!(stderr(&output), expected);
}

#[test]
fn forbidden_paths_mode_warn_warns_and_passes_and_off_ignores() {
    let repo = base_repo("forbidden_paths_mode = \"warn\"\n");
    repo.write(".claude/settings.json", "{}\n");
    repo.init_and_commit();

    let warn = repo.run(&["check"]);
    assert!(warn.status.success(), "stderr:\n{}", stderr(&warn));
    assert_eq!(stdout(&warn), "OK\n");
    assert_eq!(
        stderr(&warn),
        "WARN .claude/settings.json:1 forbidden_path 1/0 → git rm --cached it and add to .gitignore\n\
         INFO 0 files checked; use --all in CI\n"
    );

    repo.write("agent-guard.toml", "forbidden_paths_mode = \"off\"\n");
    let off = repo.run(&["check"]);
    assert!(off.status.success(), "stderr:\n{}", stderr(&off));
    assert_eq!(stdout(&off), "OK\n");
    assert_eq!(stderr(&off), "");
}

#[test]
fn forbidden_paths_skips_outside_git_and_emits_info() {
    let repo = base_repo("forbidden_paths_mode = \"error\"\n");
    repo.write("src/app.js", "const value = 1;\n");

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "INFO forbidden_paths skipped (not a git repository)\n"
    );
}

#[test]
fn forbidden_paths_extra_allow_and_untracked_behavior() {
    let repo = base_repo(
        "forbidden_paths_mode = \"error\"\n\
         forbidden_paths_extra = [\"secrets/\"]\n\
         forbidden_paths_allow = [\".github/copilot-instructions.md\"]\n",
    );
    repo.write("secrets/key.txt", "secret\n");
    repo.write(".github/copilot-instructions.md", "instructions\n");
    repo.init_and_commit();
    repo.write(".claude/untracked.txt", "untracked\n");

    let output = repo.run(&["check"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL secrets/key.txt:1 forbidden_path 1/0 → git rm --cached it and add to .gitignore\n"
    );
}

#[test]
fn init_appends_forbidden_paths_to_gitignore_without_duplicates() {
    let repo = TestRepo::new();
    repo.write(".gitignore", "/target\n.claude/\n");

    let first = repo.run(&["init"]);
    assert!(first.status.success(), "stderr:\n{}", stderr(&first));
    let once = repo.read(".gitignore");
    assert!(once.contains("/target\n"), "gitignore:\n{once}");
    for entry in FORBIDDEN_ENTRIES {
        assert_eq!(
            once.lines().filter(|line| line.trim() == *entry).count(),
            1,
            "entry {entry} must appear once:\n{once}"
        );
    }

    let second = repo.run(&["init"]);
    assert!(second.status.success(), "stderr:\n{}", stderr(&second));
    let twice = repo.read(".gitignore");
    assert_eq!(once, twice);
}

#[test]
fn pointer_files_enforces_gemini_when_listed() {
    let repo = base_repo(
        "pointer_files = [\"CLAUDE.md\", \"GEMINI.md\"]\nforbidden_paths_mode = \"error\"\n",
    );
    repo.write("GEMINI.md", &format!("{POINTER}\n"));
    repo.init_and_commit();

    let valid = repo.run(&["check", "--all"]);
    assert!(valid.status.success(), "stderr:\n{}", stderr(&valid));
    assert_eq!(stdout(&valid), "OK\n");
    assert_eq!(stderr(&valid), "");

    repo.write("GEMINI.md", "Read the docs.\n");
    let invalid = repo.run(&["check"]);
    assert_eq!(invalid.status.code(), Some(1));
    assert_eq!(stdout(&invalid), "");
    assert_eq!(
        stderr(&invalid),
        "FAIL GEMINI.md:1 pointer_file 0/1 → write the exact one-line pointer to GEMINI.md\n"
    );
}

#[test]
fn gemini_tracked_without_pointer_entry_is_forbidden() {
    let repo = base_repo(
        "pointer_files = [\"CLAUDE.md\"]\nforbidden_paths_mode = \"error\"\n",
    );
    repo.write("GEMINI.md", &format!("{POINTER}\n"));
    repo.init_and_commit();

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL GEMINI.md:1 forbidden_path 1/0 → git rm --cached it and add to .gitignore\n"
    );
}

#[test]
fn enforce_claude_pointer_false_disables_pointer_check() {
    let repo = base_repo("enforce_claude_pointer = false\n");
    repo.write("CLAUDE.md", "Read the docs.\n");

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn spec_cleanliness_warn_reports_orphan_and_stub() {
    let repo = base_repo("spec_mirror_mode = \"warn\"\n");
    repo.write("src/lib.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
    repo.write("spec/lib.md", &six_line_spec());
    repo.write("src/stub.rs", "pub fn stub() {}\n");
    repo.write("spec/stub.md", "# Stub\n\nOne line.\n");
    repo.write(
        "spec/orphan.md",
        "# Orphan\n\nline\n\nline\n\nline\n\nline\n\nline\n",
    );
    repo.write("spec/.gitkeep", "");

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "WARN spec/orphan.md:1 spec_orphan 1/0 → remove the orphan spec or restore its source file\n\
         WARN spec/stub.md:1 spec_stub 2/5 → add In/Out/Flow contract sections (at least 5 non-blank lines)\n"
    );
}

#[test]
fn spec_cleanliness_error_mode_fails_orphan_but_stub_warns() {
    let repo = base_repo("spec_mirror_mode = \"error\"\n");
    repo.write("src/lib.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
    repo.write("spec/lib.md", "# Stub\n\nOne line.\n");
    repo.write(
        "spec/orphan.md",
        "# Orphan\n\nline\n\nline\n\nline\n\nline\n\nline\n",
    );

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "WARN spec/lib.md:1 spec_stub 2/5 → add In/Out/Flow contract sections (at least 5 non-blank lines)\n\
         FAIL spec/orphan.md:1 spec_orphan 1/0 → remove the orphan spec or restore its source file\n"
    );
}

#[test]
fn spec_cleanliness_off_ignores_orphans_and_stubs() {
    let repo = base_repo("spec_mirror_mode = \"off\"\n");
    repo.write("src/lib.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
    repo.write("spec/lib.md", "# Stub\n");
    repo.write("spec/orphan.md", "# Orphan\n");

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn line_length_exempts_tailwind_class_and_urls() {
    let repo = base_repo("max_line_length = 60\n");
    let tailwind = "const el = <div className=\"flex items-center justify-between gap-4 text-sm\">x</div>;";
    let class_line = "const html = '<div class=\"flex items-center justify-between gap-4\">x</div>';";
    let url = "const url = \"https://example.com/abcdefghijklmnopqrstuvwxyz\";";
    repo.write(
        "src/app.tsx",
        &format!("{tailwind}\n{class_line}\n{url}\n"),
    );

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn line_length_zero_disables_and_unsupported_languages_are_not_checked() {
    let repo = base_repo("max_line_length = 0\n");
    let long_line = format!("const value = \"{}\";\n", "x".repeat(300));
    repo.write("src/app.js", &long_line);
    let zero = repo.run(&["check", "--all"]);
    assert!(zero.status.success(), "stderr:\n{}", stderr(&zero));
    assert_eq!(stdout(&zero), "OK\n");
    assert_eq!(stderr(&zero), "");

    repo.write(
        "agent-guard.toml",
        "forbidden_paths_mode = \"off\"\nmax_line_length = 40\n",
    );
    repo.write("src/app.js", "const short = 1;\n");
    repo.write("src/tool.go", &format!("package main // {}\n", "x".repeat(120)));
    let go = repo.run(&["check", "--all"]);
    assert!(go.status.success(), "stderr:\n{}", stderr(&go));
    assert_eq!(stdout(&go), "OK\n");
    assert_eq!(
        stderr(&go),
        "INFO skipped 1 unsupported files (.go ×1)\n"
    );
}

#[test]
fn line_length_emits_one_finding_per_file_with_more_count() {
    let repo = base_repo("max_line_length = 60\n");
    let first = format!("const first = \"{}\";", "a".repeat(50));
    let second = format!("const second = \"{}\";", "b".repeat(60));
    let third = format!("const third = \"{}\";", "c".repeat(70));
    repo.write(
        "src/app.js",
        &format!("const ok = 1;\n{first}\n{second}\n{third}\n"),
    );

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        format!(
            "FAIL src/app.js:2 line_length {}/60 (+2 more) → split the line; do not minify\n",
            first.chars().count()
        )
    );
}

#[test]
fn cap_entry_for_new_file_absent_from_head_fails() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write("src/old.js", "const old = 1;\n");
    repo.init_and_commit();
    repo.write("src/new.js", &"value += 1;\n".repeat(700));
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": { "src/new.js": 700 }, "functions": {}, "markdown": {} },
  "generated": {}
}
"#,
    );

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL .file-sizes.json:1 cap_added 1/0 → remove the cap; new files must stay within limits\n"
    );
}

#[test]
fn cap_entry_for_existing_head_file_is_allowed() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write("src/legacy.js", &"value += 1;\n".repeat(700));
    repo.init_and_commit();
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": { "src/legacy.js": 700 }, "functions": {}, "markdown": {} },
  "generated": {}
}
"#,
    );

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn max_threshold_raise_fails_unless_env_allows() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.init_and_commit();
    repo.write("agent-guard.toml", "max_file_lines = 700\n");

    let failed = repo.run(&["check"]);
    assert_eq!(failed.status.code(), Some(1));
    assert_eq!(stdout(&failed), "");
    assert_eq!(
        stderr(&failed),
        "FAIL agent-guard.toml:1 limit_raised 700/600 → revert max_file_lines or set AGENT_GUARD_ALLOW_RAISE=1\n"
    );

    let allowed = repo
        .command(&["check"], &[("AGENT_GUARD_ALLOW_RAISE", "1")])
        .env_remove("CI")
        .env_remove("GITHUB_ACTIONS")
        .output()
        .expect("cannot execute agent-guard");
    assert!(allowed.status.success(), "stderr:\n{}", stderr(&allowed));
    assert_eq!(stdout(&allowed), "OK\n");
    assert_eq!(stderr(&allowed), "");
}

#[test]
fn cap_tamper_is_skipped_without_head() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write("src/new.js", &"value += 1;\n".repeat(700));
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": { "src/new.js": 700 }, "functions": {}, "markdown": {} },
  "generated": {}
}
"#,
    );
    repo.git(&["init", "-q"]);

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn baseline_refuses_cap_for_new_file_absent_from_head_until_allow_raise() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write("src/keep.js", "const keep = 1;\n");
    repo.init_and_commit();
    repo.write("src/new.js", &"value += 1;\n".repeat(700));

    let refused = repo.run(&["baseline"]);
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(stdout(&refused), "");
    let message = stderr(&refused);
    assert!(
        message.contains("refusing to add cap(s) for new file(s) absent from HEAD: src/new.js"),
        "stderr:\n{message}"
    );
    assert!(message.contains("--allow-raise"), "stderr:\n{message}");
    assert_eq!(repo.read(".file-sizes.json"), LIMITS_JSON);

    let allowed = repo.run(&["baseline", "--allow-raise"]);
    assert!(allowed.status.success(), "stderr:\n{}", stderr(&allowed));
    assert!(
        repo.read(".file-sizes.json").contains("\"src/new.js\": 700"),
        "baseline:\n{}",
        repo.read(".file-sizes.json")
    );
}

#[test]
fn baseline_allows_lowering_and_adding_caps_for_head_files() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": { "maxFileLines": 600, "maxFunctionLines": 80, "maxMarkdownLines": 250 },
  "caps": { "files": { "src/legacy.js": 700 }, "functions": {}, "markdown": {} },
  "generated": {}
}
"#,
    );
    repo.write("src/legacy.js", &"value += 1;\n".repeat(690));
    repo.write("src/old.js", &"value += 1;\n".repeat(650));
    repo.init_and_commit();

    let output = repo.run(&["baseline"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let baseline = repo.read(".file-sizes.json");
    assert!(baseline.contains("\"src/legacy.js\": 690"), "baseline:\n{baseline}");
    assert!(baseline.contains("\"src/old.js\": 650"), "baseline:\n{baseline}");
}

#[test]
fn zero_file_incremental_check_splits_stdout_and_stderr() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write("src/app.js", "const value = 1;\n");
    repo.init_and_commit();

    let output = repo.run(&["check"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "INFO 0 files checked; use --all in CI\n"
    );
}

#[test]
fn init_generates_pinned_agent_guard_workflow() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let workflow = repo.read(".github/workflows/agent-guard.yml");
    let version = env!("CARGO_PKG_VERSION");
    assert!(workflow.contains(&format!("v{version}")), "workflow:\n{workflow}");
    assert!(
        workflow.contains(&format!(
            "releases/download/v{version}/agent-guard-linux-x86_64"
        )),
        "workflow:\n{workflow}"
    );
    assert!(
        workflow.contains("agent-guard check --all"),
        "workflow:\n{workflow}"
    );
}
