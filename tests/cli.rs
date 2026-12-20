//! End-to-end tests for the `agent-guard` CLI.
//!
//! Every test runs the compiled binary inside a throwaway directory so the
//! repository's own configuration is never touched.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

const POINTER: &str = "Read AGENTS.md and .agents/rules.md before taking any action.";

const LIMITS_JSON: &str = r#"{
  "limits": {
    "maxFileLines": 600,
    "maxFunctionLines": 80,
    "maxMarkdownLines": 250
  },
  "caps": { "files": {}, "functions": {}, "markdown": {} },
  "generated": {}
}
"#;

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
        let root = base.join(format!("agent-guard-test-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-test-{pid}-{nanos}-{id}-home"));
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

    fn remove(&self, relative: &str) {
        fs::remove_file(self.path(relative)).expect("cannot remove test file");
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

fn valid_repo() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write(
        "agent-guard.toml",
        "spec_mirror_mode = \"warn\"\nforbidden_paths_mode = \"off\"\n",
    );
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo.write(
        "src/lib.rs",
        "pub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n",
    );
    repo.write(
        "spec/lib.md",
        "# lib\n\n## add\n\n- Input: two numbers\n- Output: sum\n- Flow: add\n- Helpers: none\n",
    );
    repo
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

#[test]
fn check_passes_on_scaffolded_repository() {
    let repo = valid_repo();
    let output = repo.run(&["check"]);
    assert_passes(&output);
    assert_eq!(stdout(&output).trim(), "OK");
    assert_eq!(stderr(&output), "");
}

#[test]
fn check_is_the_default_command() {
    let repo = valid_repo();
    assert_passes(&repo.run(&[]));
}

#[test]
fn check_without_baseline_passes_when_within_limits() {
    let repo = valid_repo();
    repo.remove(".file-sizes.json");
    let output = repo.run(&["check"]);
    assert_passes(&output);
    assert_eq!(stdout(&output).trim(), "OK");
    assert_eq!(stderr(&output), "");
}

#[test]
fn check_rejects_a_wrong_claude_pointer() {
    let repo = valid_repo();
    repo.write("CLAUDE.md", "Read the docs.\n");
    let output = repo.run(&["check"]);
    assert_fails(&output);
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL CLAUDE.md:1 claude_pointer 0/1 → write the exact one-line pointer to CLAUDE.md\n"
    );
}

#[test]
fn check_rejects_markdown_inside_source() {
    let repo = valid_repo();
    repo.write("src/notes.md", "# Notes\n");
    let output = repo.run(&["check"]);
    assert_fails(&output);
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/notes.md:1 md_in_src 1/0 → move markdown out of source directory\n"
    );
}

#[test]
fn check_warns_about_a_missing_spec_mirror() {
    let repo = valid_repo();
    repo.remove("spec/lib.md");
    let output = repo.run(&["check"]);
    assert_passes(&output);
    assert_eq!(stdout(&output).trim(), "OK");
    assert_eq!(
        stderr(&output),
        "WARN src/lib.rs:1 spec_mirror 0/1 → create spec/lib.md with In/Out/Flow contract\n"
    );
}

#[test]
fn check_fails_about_a_missing_spec_mirror_in_error_mode() {
    let repo = valid_repo();
    repo.write(
        "agent-guard.toml",
        "spec_mirror_mode = \"error\"\nforbidden_paths_mode = \"off\"\n",
    );
    repo.remove("spec/lib.md");
    let output = repo.run(&["check"]);
    assert_fails(&output);
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        "FAIL src/lib.rs:1 spec_mirror 0/1 → create spec/lib.md with In/Out/Flow contract\n"
    );
}

#[test]
fn init_scaffolds_a_single_app_repository() {
    let repo = TestRepo::new();
    fs::create_dir_all(repo.path("src")).expect("cannot create src directory");
    let output = repo.run(&["init"]);
    assert_passes(&output);
    for path in [
        "README.md",
        "AGENTS.md",
        "CLAUDE.md",
        "agent-guard.toml",
        ".agents/rules.md",
        ".agents/skills/agent-guard/SKILL.md",
        ".githooks/pre-commit",
        ".file-sizes.json",
    ] {
        assert!(repo.path(path).is_file(), "missing {path}");
    }
    assert!(
        !repo.path(".agents/handoff.md").exists(),
        "handoff must stay absent when disabled"
    );
    assert!(repo.path("src").is_dir(), "missing src/");
    assert!(repo.path("spec").is_dir(), "missing spec/");
    let pointer = fs::read_to_string(repo.path("CLAUDE.md")).expect("cannot read CLAUDE.md");
    assert_eq!(pointer.trim(), POINTER);
    assert_contains(&stdout(&output), "created CLAUDE.md");
}

#[test]
fn init_agents_md_includes_jit_spec_loading_and_repository_map() {
    let repo = TestRepo::new();
    fs::create_dir_all(repo.path("src")).expect("cannot create src directory");
    repo.write(
        "agent-guard.toml",
        "spec_mirror_mode = \"warn\"\nenforce_handoff = true\n",
    );
    assert_passes(&repo.run(&["init"]));
    let agents = fs::read_to_string(repo.path("AGENTS.md")).expect("cannot read AGENTS.md");
    assert_contains(
        &agents,
        "## Just-In-Time Spec Loading (Save Tokens — Do NOT Bulk-Read `spec/`)",
    );
    assert_contains(
        &agents,
        "Never scan or read the entire `spec/` directory upfront.",
    );
    assert_contains(&agents, "## Repository Map");
    assert_contains(&agents, "| Path | Responsibility |");
    assert_contains(
        &agents,
        "| `.agents/rules.md` | Universal engineering, size-ratchet, and workflow rules |",
    );
    assert_contains(
        &agents,
        "| `.agents/handoff.md` | Dual-track architectural decisions and rolling session handoff log |",
    );
    assert_contains(&agents, "| `src/` | Application source for");
    assert!(
        agents.lines().count() < 100,
        "generated AGENTS.md must stay well under 100 lines"
    );
}

#[test]
fn init_skips_existing_files_without_force() {
    let repo = TestRepo::new();
    assert_passes(&repo.run(&["init"]));
    repo.write("CLAUDE.md", "custom pointer\n");
    let output = repo.run(&["init"]);
    assert_passes(&output);
    assert_contains(&stdout(&output), "skipped (exists) CLAUDE.md");
    let pointer = fs::read_to_string(repo.path("CLAUDE.md")).expect("cannot read CLAUDE.md");
    assert_eq!(pointer, "custom pointer\n");
}

#[test]
fn init_force_overwrites_existing_files() {
    let repo = TestRepo::new();
    assert_passes(&repo.run(&["init"]));
    repo.write("CLAUDE.md", "custom pointer\n");
    assert_passes(&repo.run(&["init", "--force"]));
    let pointer = fs::read_to_string(repo.path("CLAUDE.md")).expect("cannot read CLAUDE.md");
    assert_eq!(pointer.trim(), POINTER);
}

#[test]
fn init_apps_builds_each_sub_application() {
    let repo = TestRepo::new();
    let output = repo.run(&["init", "--apps", "backend,web"]);
    assert_passes(&output);
    for app in ["backend", "web"] {
        assert!(repo.path(&format!("{app}/src")).is_dir(), "missing {app}/src");
        assert!(
            repo.path(&format!("{app}/spec")).is_dir(),
            "missing {app}/spec"
        );
        assert!(
            repo.path(&format!("{app}/README.md")).is_file(),
            "missing {app}/README.md"
        );
    }
    assert!(!repo.path("src").exists(), "single-app src/ must not exist");
    let config = fs::read_to_string(repo.path("agent-guard.toml")).expect("cannot read config");
    assert_contains(&config, "name = \"backend\"");
    assert_contains(&config, "name = \"web\"");
    let agents = fs::read_to_string(repo.path("AGENTS.md")).expect("cannot read AGENTS.md");
    assert_contains(
        &agents,
        "| `backend/src/` | Application source for `backend` (1:1 mirrored in `backend/spec/`) |",
    );
    assert_contains(
        &agents,
        "| `web/src/` | Application source for `web` (1:1 mirrored in `web/spec/`) |",
    );
}

#[test]
fn init_rejects_invalid_app_names() {
    let repo = TestRepo::new();
    let output = repo.run(&["init", "--apps", "../escape"]);
    assert_fails(&output);
    assert_contains(&stderr(&output), "invalid app name");
}

#[test]
fn scaffolded_repository_passes_check() {
    let repo = TestRepo::new();
    assert_passes(&repo.run(&["init"]));
    assert_passes(&repo.run(&["check"]));
}

#[test]
fn update_without_configured_presets_succeeds_without_network() {
    let repo = valid_repo();
    let output = repo.run(&["update", "--dry-run"]);
    assert_passes(&output);
    assert_contains(&stdout(&output), "no preset files configured");
}

#[test]
fn check_sync_without_configured_presets_stays_offline() {
    let repo = valid_repo();
    let output = repo.run(&["check", "--sync"]);
    assert_passes(&output);
    assert_eq!(stdout(&output).trim(), "OK");
}

#[test]
fn check_json_reports_passed_and_findings() {
    let repo = valid_repo();
    let output = repo.run(&["check", "--json"]);
    assert_passes(&output);
    let value: Value =
        serde_json::from_str(&stdout(&output)).expect("check --json must be valid JSON");
    assert_eq!(value["passed"], true);
    assert_eq!(value["errors"].as_array().expect("errors").len(), 0);
    assert_eq!(value["warnings"].as_array().expect("warnings").len(), 0);

    repo.write("CLAUDE.md", "Read the docs.\n");
    let output = repo.run(&["check", "--json"]);
    assert_fails(&output);
    let value: Value = serde_json::from_str(&stdout(&output))
        .expect("failing check --json must be valid JSON");
    assert_eq!(value["passed"], false);
    let errors = value["errors"].as_array().expect("errors");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0]["rule"], "CLAUDE");
    assert_eq!(errors[0]["path"], "CLAUDE.md");
    assert!(errors[0].get("diagnostic").is_none());
}

#[test]
fn check_json_reports_warnings_without_failing() {
    let repo = valid_repo();
    repo.remove("spec/lib.md");
    let output = repo.run(&["check", "--json"]);
    assert_passes(&output);
    let value: Value =
        serde_json::from_str(&stdout(&output)).expect("check --json must be valid JSON");
    assert_eq!(value["passed"], true);
    let warnings = value["warnings"].as_array().expect("warnings");
    assert_eq!(warnings.len(), 1);
    assert_eq!(warnings[0]["rule"], "SPEC");
    assert_eq!(warnings[0]["path"], "src/lib.rs");
    assert!(warnings[0].get("diagnostic").is_none());
}

#[test]
fn count_reports_markdown_source_and_text_files() {
    let repo = valid_repo();
    repo.write("README.md", "# Title\n\nBody\n");
    repo.write(
        "src/lib.rs",
        "pub fn add(left: i32, right: i32) -> i32 {\n    left + right\n}\n\npub fn noop() {}\n",
    );
    repo.write("notes.txt", "alpha\n\nbeta\n");
    let output = repo.run(&["count", "README.md", "src/lib.rs", "notes.txt"]);
    assert_passes(&output);
    let text = stdout(&output);
    assert_contains(&text, "README.md [markdown]");
    assert_contains(&text, "effective limit: 250 (config)");
    assert_contains(&text, "src/lib.rs [source]");
    assert_contains(&text, "non-blank lines: 4");
    assert_contains(&text, "add (line 1): 3 lines");
    assert_contains(&text, "noop (line 5): 1 lines");
    assert_contains(&text, "notes.txt [text]");
    assert_contains(&text, "total lines: 3");
    assert_contains(&text, "non-blank lines: 2");
}

#[test]
fn countline_alias_prints_the_same_report() {
    let repo = valid_repo();
    repo.write("README.md", "# Title\n\nBody\n");
    let output = repo.run(&["countline", "README.md"]);
    assert_passes(&output);
    assert_contains(&stdout(&output), "README.md [markdown]");
}

#[test]
fn count_json_outputs_a_structured_report() {
    let repo = valid_repo();
    repo.write("README.md", "# Title\n\nBody\n");
    let output = repo.run(&["count", "README.md", "src/lib.rs", "--json"]);
    assert_passes(&output);
    let value: Value =
        serde_json::from_str(&stdout(&output)).expect("count --json must be valid JSON");
    assert_eq!(value["limits"]["max_markdown_lines"], 250);
    assert_eq!(value["errors"].as_array().expect("errors").len(), 0);
    let files = value["files"].as_array().expect("files");
    assert_eq!(files.len(), 2);
    let markdown = files
        .iter()
        .find(|file| file["path"] == "README.md")
        .expect("markdown report");
    assert_eq!(markdown["kind"], "markdown");
    assert_eq!(markdown["status"], "OK");
    assert_eq!(markdown["total_lines"], 3);
    let source = files
        .iter()
        .find(|file| file["path"] == "src/lib.rs")
        .expect("source report");
    assert_eq!(source["kind"], "source");
    assert_eq!(source["status"], "OK");
    assert_eq!(source["non_blank_lines"], 3);
    let functions = source["functions"].as_array().expect("functions");
    assert_eq!(functions.len(), 1);
    assert_eq!(functions[0]["name"], "add");
    assert_eq!(functions[0]["start_line"], 1);
    assert_eq!(functions[0]["lines"], 3);
    assert_eq!(functions[0]["status"], "OK");
}

#[test]
fn count_reports_over_budget_and_still_exits_zero() {
    let repo = valid_repo();
    let mut content = String::new();
    for index in 0..251 {
        content.push_str(&format!("line {index}\n"));
    }
    repo.write("big.md", &content);
    let output = repo.run(&["count", "big.md", "--json"]);
    assert_passes(&output);
    let value: Value =
        serde_json::from_str(&stdout(&output)).expect("count --json must be valid JSON");
    assert_eq!(value["files"][0]["status"], "OVER");
    assert_eq!(value["files"][0]["total_lines"], 251);
    assert_eq!(value["files"][0]["remaining"], -1);
}

#[test]
fn count_requires_paths_and_reports_missing_targets() {
    let repo = valid_repo();
    let output = repo.run(&["count"]);
    assert_fails(&output);
    assert_contains(&stderr(&output), "requires at least one path");

    let output = repo.run(&["count", "missing.md", "--json"]);
    assert_fails(&output);
    let value: Value = serde_json::from_str(&stdout(&output))
        .expect("missing target must still emit valid JSON");
    let errors = value["errors"].as_array().expect("errors");
    assert_eq!(errors.len(), 1);
    assert_contains(errors[0].as_str().expect("error string"), "missing.md");
}

#[test]
fn count_uses_ratchet_caps_for_effective_limits() {
    let repo = valid_repo();
    repo.write("docs.md", &"line\n".repeat(10));
    repo.write(
        ".file-sizes.json",
        r#"{
  "limits": {
    "maxFileLines": 600,
    "maxFunctionLines": 80,
    "maxMarkdownLines": 250
  },
  "caps": { "files": {}, "functions": {}, "markdown": { "docs.md": 5 } },
  "generated": {}
}
"#,
    );
    let output = repo.run(&["count", "docs.md", "--json"]);
    assert_passes(&output);
    let value: Value =
        serde_json::from_str(&stdout(&output)).expect("count --json must be valid JSON");
    assert_eq!(value["files"][0]["limit"], 5);
    assert_eq!(value["files"][0]["cap"], 5);
    assert_eq!(value["files"][0]["limit_source"], "ratchet");
    assert_eq!(value["files"][0]["status"], "OVER");
    assert_eq!(value["files"][0]["remaining"], -5);
}

#[test]
fn init_generates_agent_guard_skill_and_preset_config() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"]);
    assert_passes(&output);
    let skill = fs::read_to_string(repo.path(".agents/skills/agent-guard/SKILL.md"))
        .expect("init must create the agent-guard skill");
    assert_contains(&skill, "name: agent-guard");
    assert_contains(&skill, "agent-guard count <paths> --json");
    assert_contains(&skill, "agent-guard check --json");
    let config = fs::read_to_string(repo.path("agent-guard.toml")).expect("config");
    assert_contains(&config, "[presets]");
    assert_contains(&config, "local = \".agents/rules.md\"");
    assert_contains(&config, "remote = \".agents.exm/rules.md\"");
}
