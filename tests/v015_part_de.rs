//! Acceptance tests for v0.1.5 Parts D and E: tamper hardening and embedded presets.

use std::fs;
use std::path::{Path, PathBuf};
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
        let root = base.join(format!("agent-guard-v015de-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-v015de-{pid}-{nanos}-{id}-home"));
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
        let mut command = Command::new(env!("CARGO_BIN_EXE_agent-guard"));
        command
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("USERPROFILE", &self.home)
            .env("GITHUB_API_URL", &self.api_url)
            .env_remove("AGENT_GUARD_ALLOW_RAISE")
            .env_remove("CI")
            .env_remove("GITHUB_ACTIONS");
        for (key, value) in env {
            command.env(key, value);
        }
        command.output().expect("cannot execute agent-guard")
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

fn manifest_path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

fn base_repo(toml: &str) -> TestRepo {
    let repo = TestRepo::new();
    repo.write("CLAUDE.md", &format!("{POINTER}\n"));
    repo.write("agent-guard.toml", toml);
    repo.write(".file-sizes.json", LIMITS_JSON);
    repo
}

fn assert_fails(output: &Output, needle: &str) {
    assert_eq!(
        output.status.code(),
        Some(1),
        "expected exit code 1\nstdout:\n{}\nstderr:\n{}",
        stdout(output),
        stderr(output)
    );
    assert_eq!(stdout(output), "");
    let error = stderr(output);
    assert!(error.contains(needle), "expected {needle:?} in stderr:\n{error}");
}

fn valid_spec_files(repo: &TestRepo) {
    repo.write("src/lib.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }\n");
    repo.write(
        "spec/lib.md",
        "# lib\n\n- Input: two numbers\n- Output: sum\n- Flow: add\n- Helpers: none\n",
    );
}

fn assert_loosened(repo: &TestRepo, config: &str, needle: &str) {
    repo.write("agent-guard.toml", config);
    let output = repo.run(&["check", "--all"]);
    assert_fails(&output, "FAIL agent-guard.toml:1 config_loosened");
    let error = stderr(&output);
    assert!(error.contains(needle), "expected {needle:?} in stderr:\n{error}");
}

fn list_config(allow: &str, ignore: &str, pointers: &str, enforce: bool) -> String {
    format!(
        "forbidden_paths_mode = \"off\"\n\
         spec_mirror_mode = \"off\"\n\
         enforce_claude_pointer = {enforce}\n\
         pointer_files = {pointers}\n\
         forbidden_paths_allow = {allow}\n\
         line_length_ignore = {ignore}\n"
    )
}

#[test]
fn d1_raising_max_line_length_to_zero_or_larger_fails() {
    let repo = base_repo("max_line_length = 200\n");
    repo.init_and_commit();

    repo.write("agent-guard.toml", "max_line_length = 0\n");
    let zero = repo.run(&["check", "--all"]);
    assert_fails(&zero, "FAIL agent-guard.toml:1 limit_raised 0/200");
    assert!(
        stderr(&zero).contains("revert max_line_length"),
        "stderr:\n{}",
        stderr(&zero)
    );

    repo.write("agent-guard.toml", "max_line_length = 400\n");
    let larger = repo.run(&["check", "--all"]);
    assert_fails(&larger, "FAIL agent-guard.toml:1 limit_raised 400/200");
}

#[test]
fn d1_max_line_length_raise_is_checked_against_base_ref() {
    let repo = base_repo("max_line_length = 200\n");
    repo.init_and_commit();
    repo.write("agent-guard.toml", "max_line_length = 400\n");
    repo.git(&["commit", "-q", "-am", "raise line length"]);

    let output = repo.run(&["check", "--base", "HEAD~1"]);
    assert_fails(&output, "FAIL agent-guard.toml:1 limit_raised 400/200");
}

#[test]
fn d2_mode_loosening_fails_and_tightening_passes() {
    let repo = base_repo(
        "line_length_mode = \"error\"\n\
         forbidden_paths_mode = \"error\"\n\
         spec_mirror_mode = \"error\"\n",
    );
    valid_spec_files(&repo);
    repo.init_and_commit();

    for (config, field) in [
        ("line_length_mode = \"warn\"\nforbidden_paths_mode = \"error\"\nspec_mirror_mode = \"error\"\n", "line_length_mode"),
        ("line_length_mode = \"off\"\nforbidden_paths_mode = \"error\"\nspec_mirror_mode = \"error\"\n", "line_length_mode"),
        ("line_length_mode = \"error\"\nforbidden_paths_mode = \"warn\"\nspec_mirror_mode = \"error\"\n", "forbidden_paths_mode"),
        ("line_length_mode = \"error\"\nforbidden_paths_mode = \"off\"\nspec_mirror_mode = \"error\"\n", "forbidden_paths_mode"),
        ("line_length_mode = \"error\"\nforbidden_paths_mode = \"error\"\nspec_mirror_mode = \"warn\"\n", "spec_mirror_mode"),
        ("line_length_mode = \"error\"\nforbidden_paths_mode = \"error\"\nspec_mirror_mode = \"off\"\n", "spec_mirror_mode"),
    ] {
        assert_loosened(&repo, config, field);
    }

    let tight = base_repo(
        "line_length_mode = \"warn\"\n\
         forbidden_paths_mode = \"warn\"\n\
         spec_mirror_mode = \"warn\"\n",
    );
    valid_spec_files(&tight);
    tight.init_and_commit();
    tight.write(
        "agent-guard.toml",
        "line_length_mode = \"error\"\n\
         forbidden_paths_mode = \"error\"\n\
         spec_mirror_mode = \"error\"\n",
    );
    let output = tight.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn d2_allow_ignore_pointer_and_switch_loosening_fails() {
    let repo = base_repo(&list_config(
        "[\".github/copilot-instructions.md\"]",
        "[\"src/generated\"]",
        "[\"CLAUDE.md\", \"GEMINI.md\"]",
        true,
    ));
    repo.write("GEMINI.md", &format!("{POINTER}\n"));
    repo.init_and_commit();

    assert_loosened(
        &repo,
        &list_config(
            "[\".github/copilot-instructions.md\", \".cursor/\"]",
            "[\"src/generated\"]",
            "[\"CLAUDE.md\", \"GEMINI.md\"]",
            true,
        ),
        "forbidden_paths_allow",
    );
    assert_loosened(
        &repo,
        &list_config(
            "[\".github/copilot-instructions.md\"]",
            "[\"src/generated\", \"src/legacy\"]",
            "[\"CLAUDE.md\", \"GEMINI.md\"]",
            true,
        ),
        "line_length_ignore",
    );
    assert_loosened(
        &repo,
        &list_config(
            "[\".github/copilot-instructions.md\"]",
            "[\"src/generated\"]",
            "[\"CLAUDE.md\"]",
            true,
        ),
        "pointer_files",
    );
    assert_loosened(
        &repo,
        &list_config(
            "[\".github/copilot-instructions.md\"]",
            "[\"src/generated\"]",
            "[\"CLAUDE.md\", \"GEMINI.md\"]",
            false,
        ),
        "enforce_claude_pointer",
    );
}

#[test]
fn d3_allow_raise_is_ignored_in_ci_with_info() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.init_and_commit();
    repo.write("agent-guard.toml", "max_file_lines = 700\n");

    let ci = repo.run_env(
        &["check"],
        &[("AGENT_GUARD_ALLOW_RAISE", "1"), ("CI", "true")],
    );
    assert_fails(&ci, "FAIL agent-guard.toml:1 limit_raised 700/600");
    assert!(
        stderr(&ci).ends_with("INFO ALLOW_RAISE ignored in CI\n"),
        "stderr:\n{}",
        stderr(&ci)
    );

    let actions = repo.run_env(
        &["check"],
        &[("AGENT_GUARD_ALLOW_RAISE", "1"), ("GITHUB_ACTIONS", "true")],
    );
    assert_fails(&actions, "FAIL agent-guard.toml:1 limit_raised 700/600");
    assert!(
        stderr(&actions).ends_with("INFO ALLOW_RAISE ignored in CI\n"),
        "stderr:\n{}",
        stderr(&actions)
    );

    let local = repo.run_env(&["check"], &[("AGENT_GUARD_ALLOW_RAISE", "1")]);
    assert!(local.status.success(), "stderr:\n{}", stderr(&local));
    assert_eq!(stdout(&local), "OK\n");
    assert_eq!(stderr(&local), "");
}

#[test]
fn d4_baseline_rejects_new_cap_above_head_line_count() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write("src/grown.js", &"value += 1;\n".repeat(100));
    repo.init_and_commit();
    repo.write("src/grown.js", &"value += 1;\n".repeat(700));

    let refused = repo.run(&["baseline"]);
    assert_fails(&refused, "src/grown.js");
    let message = stderr(&refused);
    assert!(message.contains("refusing"), "stderr:\n{message}");
    assert!(message.contains("--allow-raise"), "stderr:\n{message}");
    assert_eq!(repo.read(".file-sizes.json"), LIMITS_JSON);

    let allowed = repo.run(&["baseline", "--allow-raise"]);
    assert!(allowed.status.success(), "stderr:\n{}", stderr(&allowed));
    assert!(
        repo.read(".file-sizes.json").contains("\"src/grown.js\": 700"),
        "baseline:\n{}",
        repo.read(".file-sizes.json")
    );
}

#[test]
fn e1_workflow_uses_fetch_depth_zero_and_event_commands() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));

    let workflow = repo.read(".github/workflows/agent-guard.yml");
    assert!(workflow.contains("fetch-depth: 0"), "workflow:\n{workflow}");
    let push_line = workflow
        .lines()
        .any(|line| line.trim() == "run: agent-guard check --all");
    assert!(push_line, "workflow:\n{workflow}");
    let pr_line = workflow.lines().any(|line| {
        line.trim() == "run: agent-guard check --all --base origin/${{ github.base_ref }}"
    });
    assert!(pr_line, "workflow:\n{workflow}");
    assert!(workflow.contains("github.event_name == 'push'"), "workflow:\n{workflow}");
    assert!(
        workflow.contains("github.event_name == 'pull_request'"),
        "workflow:\n{workflow}"
    );
}

#[test]
fn e2_forbidden_paths_default_is_warn_and_init_writes_error() {
    let repo = base_repo("max_file_lines = 600\n");
    repo.write(".claude/settings.json", "{}\n");
    repo.init_and_commit();

    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(
        stderr(&output),
        "WARN .claude/settings.json:1 forbidden_path 1/0 → git rm --cached it and add to .gitignore\n"
    );

    let fresh = TestRepo::new();
    let init = fresh.run(&["init"]);
    assert!(init.status.success(), "stderr:\n{}", stderr(&init));
    assert!(
        fresh
            .read("agent-guard.toml")
            .contains("forbidden_paths_mode = \"error\""),
        "config:\n{}",
        fresh.read("agent-guard.toml")
    );
}

#[test]
fn e3_init_embeds_builtin_rules_and_init_templates() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));

    let rules = fs::read(manifest_path(".agents.exm/rules.md")).expect("read canonical rules");
    let init_md = fs::read(manifest_path(".agents.exm/init.md")).expect("read canonical init");
    assert_eq!(
        fs::read(repo.path(".agents/rules.md")).expect("read generated rules"),
        rules
    );
    assert_eq!(
        fs::read(repo.path(".agents/init.md")).expect("read generated init"),
        init_md
    );
    assert!(
        stdout(&output).contains("Run this prompt with your AI agent:"),
        "stdout:\n{}",
        stdout(&output)
    );
}

#[test]
fn e4_optional_sections_and_handoff_follow_config() {
    let default_repo = TestRepo::new();
    let output = default_repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let default_agents = default_repo.read("AGENTS.md");
    assert!(
        !default_agents.contains("Just-In-Time Spec Loading"),
        "AGENTS.md:\n{default_agents}"
    );
    assert!(
        !default_agents.contains(".agents/handoff.md"),
        "AGENTS.md:\n{default_agents}"
    );
    assert!(
        !default_repo.path(".agents/handoff.md").exists(),
        "handoff must not be created when disabled"
    );

    let enabled = TestRepo::new();
    enabled.write(
        "agent-guard.toml",
        "spec_mirror_mode = \"warn\"\nenforce_handoff = true\n",
    );
    let output = enabled.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let agents = enabled.read("AGENTS.md");
    assert!(
        agents.contains("Just-In-Time Spec Loading"),
        "AGENTS.md:\n{agents}"
    );
    assert!(agents.contains(".agents/handoff.md"), "AGENTS.md:\n{agents}");
    let handoff = enabled.read(".agents/handoff.md");
    assert!(
        handoff.contains("- [YYYY-MM-DD] [folder] [ACTIVE] —"),
        "handoff:\n{handoff}"
    );
}

#[test]
fn e5_generated_skill_is_terse_and_reports_unrun_checks() {
    let repo = TestRepo::new();
    let output = repo.run(&["init"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    let skill = repo.read(".agents/skills/agent-guard/SKILL.md");
    assert!(skill.lines().count() <= 20, "skill:\n{skill}");
    assert!(skill.contains("name: agent-guard"), "skill:\n{skill}");
    assert!(skill.contains("agent-guard count <paths> --json"), "skill:\n{skill}");
    assert!(skill.contains("agent-guard check --json"), "skill:\n{skill}");
    assert!(skill.contains("once before finishing"), "skill:\n{skill}");
    assert!(skill.contains("up to 2 retries"), "skill:\n{skill}");
    assert!(skill.contains("checks not run"), "skill:\n{skill}");
}

#[test]
fn e6_old_rules_preset_emits_update_info_and_controller_line_is_gone() {
    for path in [".agents.exm/rules.md", ".agents/rules.md"] {
        let rules = fs::read_to_string(manifest_path(path)).expect("read rules");
        let lower = rules.to_ascii_lowercase();
        assert!(!lower.contains("controller"), "{path}:\n{rules}");
        assert!(!lower.contains("route entries"), "{path}:\n{rules}");
    }

    let repo = base_repo("forbidden_paths_mode = \"off\"\nspec_mirror_mode = \"off\"\n");
    repo.write(
        ".agents/rules.md",
        "<!-- agent-guard-preset: rules.md@0.1.3 -->\n# Old rules\n",
    );
    let output = repo.run(&["check", "--all"]);
    assert!(output.status.success(), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    let builtin = env!("CARGO_PKG_VERSION");
    assert_eq!(
        stderr(&output),
        format!("INFO preset rules.md@0.1.3 is behind {builtin}; run agent-guard update\n")
    );

    repo.write(
        ".agents/rules.md",
        &format!("<!-- agent-guard-preset: rules.md@{builtin} -->\n# Current rules\n"),
    );
    let current = repo.run(&["check", "--all"]);
    assert!(current.status.success(), "stderr:\n{}", stderr(&current));
    assert_eq!(stdout(&current), "OK\n");
    assert_eq!(stderr(&current), "");
}
