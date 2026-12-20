//! Acceptance tests for v0.1.5 Parts B and C: line-length policy and INFO cleanup.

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
        let root = base.join(format!("agent-guard-v015bc-{pid}-{nanos}-{id}"));
        let home = base.join(format!("agent-guard-v015bc-{pid}-{nanos}-{id}-home"));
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

fn long_line() -> String {
    format!("const value = \"{}\";", "x".repeat(80))
}

#[test]
fn new_substring_exemptions_allow_long_lines() {
    let repo = base_repo("max_line_length = 60\n");
    let lines = [
        "const a = <div class=\"flex items-center justify-between gap-4\">x</div>;",
        "const b = <div className=\"flex items-center justify-between gap-4\">x</div>;",
        "const c = \"class:list flex items-center justify-between gap-4\";",
        "const d = cva(\"flex items-center justify-between gap-4 text-sm\");",
        "const e = cn(\"flex items-center justify-between gap-4 text-sm\");",
        "const f = clsx(\"flex items-center justify-between gap-4 text-sm\");",
        "const g = twMerge(\"flex items-center justify-between gap-4\");",
        "const h = \"https://example.com/abcdefghijklmnopqrstuvwxyz\";",
        "const i = \"http://example.com/abcdefghijklmnopqrstuvwxyz\";",
        "const j = \"data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53\";",
        "const k = '<path d=\"M0 0 L100 100 L200 200 L300 300 L400 400\" />';",
    ];
    repo.write("src/app.tsx", &format!("{}\n", lines.join("\n")));

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(0), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn line_length_ignore_matches_directory_prefix_and_globs() {
    let repo = base_repo(
        "max_line_length = 60\n\
         line_length_ignore = [\"src/generated\", \"lib/cache/\", \
         \"src/**/fixtures/*.ts\", \"src/*.tmp.ts\"]\n",
    );
    let line = format!("{}\n", long_line());
    repo.write("src/generated/a.ts", &line);
    repo.write("lib/cache/deep/b.ts", &line);
    repo.write("src/nested/deep/fixtures/sample.ts", &line);
    repo.write("src/fixtures/top.ts", &line);
    repo.write("src/direct.tmp.ts", &line);

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(0), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "OK\n");
    assert_eq!(stderr(&output), "");
}

#[test]
fn unmatched_ignore_pattern_info_only_in_all_mode() {
    let repo = base_repo(
        "max_line_length = 60\nline_length_ignore = [\"src/missing/**\"]\n",
    );
    repo.write("src/app.ts", "const ok = 1;\n");

    let all = repo.run(&["check", "--all"]);
    assert_eq!(all.status.code(), Some(0), "stderr:\n{}", stderr(&all));
    assert_eq!(stdout(&all), "OK\n");
    assert_eq!(
        stderr(&all),
        "INFO line_length_ignore pattern 'src/missing/**' matched no files\n"
    );

    let incremental = repo.run(&["check"]);
    assert_eq!(
        incremental.status.code(),
        Some(0),
        "stderr:\n{}",
        stderr(&incremental)
    );
    assert_eq!(stdout(&incremental), "OK\n");
    assert_eq!(stderr(&incremental), "");

    let verbose = repo.run(&["check", "--verbose"]);
    assert_eq!(
        verbose.status.code(),
        Some(0),
        "stderr:\n{}",
        stderr(&verbose)
    );
    assert_eq!(stdout(&verbose), "OK\n");
    assert_eq!(stderr(&verbose), "");
}

#[test]
fn line_length_mode_warn_reports_warning_and_off_skips_check() {
    let repo = base_repo("max_line_length = 60\nline_length_mode = \"warn\"\n");
    let line = long_line();
    repo.write("src/app.js", &format!("{line}\n"));
    let actual = line.chars().count();

    let warn = repo.run(&["check", "--all"]);
    assert_eq!(warn.status.code(), Some(0), "stderr:\n{}", stderr(&warn));
    assert_eq!(stdout(&warn), "OK\n");
    assert_eq!(
        stderr(&warn),
        format!(
            "WARN src/app.js:1 line_length {actual}/60 → split the line; do not minify\n"
        )
    );

    repo.write(
        "agent-guard.toml",
        "forbidden_paths_mode = \"off\"\nmax_line_length = 60\nline_length_mode = \"off\"\n",
    );
    let off = repo.run(&["check", "--all"]);
    assert_eq!(off.status.code(), Some(0), "stderr:\n{}", stderr(&off));
    assert_eq!(stdout(&off), "OK\n");
    assert_eq!(stderr(&off), "");
}

#[test]
fn single_offending_line_omits_more_suffix() {
    let repo = base_repo("max_line_length = 60\n");
    let line = long_line();
    repo.write("src/app.js", &format!("{line}\n"));
    let actual = line.chars().count();

    let output = repo.run(&["check", "--all"]);
    assert_eq!(output.status.code(), Some(1), "stderr:\n{}", stderr(&output));
    assert_eq!(stdout(&output), "");
    assert_eq!(
        stderr(&output),
        format!(
            "FAIL src/app.js:1 line_length {actual}/60 → split the line; do not minify\n"
        )
    );
}

#[test]
fn incremental_check_with_non_code_files_is_silent() {
    let repo = base_repo("max_line_length = 200\n");
    repo.init_and_commit();
    repo.write("deploy.sh", "#!/bin/sh\necho deploy\n");
    repo.write("run.ps1", "Write-Output 'run'\n");
    repo.write(".env.example", "EXAMPLE_ONLY=1\n");

    let incremental = repo.run(&["check"]);
    assert_eq!(
        incremental.status.code(),
        Some(0),
        "stderr:\n{}",
        stderr(&incremental)
    );
    assert_eq!(stdout(&incremental), "OK\n");
    assert_eq!(stderr(&incremental), "");

    let all = repo.run(&["check", "--all"]);
    assert_eq!(all.status.code(), Some(0), "stderr:\n{}", stderr(&all));
    assert_eq!(stdout(&all), "OK\n");
    assert_eq!(stderr(&all), "");
}

#[test]
fn skipped_summary_requires_all_or_verbose_and_excludes_non_code_files() {
    let repo = base_repo("max_line_length = 200\n");
    repo.write("src/tool.go", "package main\n");
    repo.write("config.example", "KEY=value\n");
    repo.write("rules.rules", "rule\n");
    repo.write("site.webmanifest", "{}\n");
    repo.write("deploy.sh", "echo ok\n");
    repo.write("run.ps1", "Write-Output ok\n");
    repo.write("ci.yml", "name: ci\n");
    repo.write("config.yaml", "key: value\n");
    repo.write("data.json", "{}\n");
    repo.write("settings.toml", "key = \"value\"\n");
    repo.write("notes.md", "# Notes\n");
    repo.write("readme.txt", "text\n");
    repo.write("Cargo.lock", "version = 3\n");
    repo.write("project.code-workspace", "{}\n");

    let all = repo.run(&["check", "--all"]);
    assert_eq!(all.status.code(), Some(0), "stderr:\n{}", stderr(&all));
    assert_eq!(stdout(&all), "OK\n");
    assert_eq!(stderr(&all), "INFO skipped 1 unsupported files (.go ×1)\n");

    let incremental = repo.run(&["check"]);
    assert_eq!(
        incremental.status.code(),
        Some(0),
        "stderr:\n{}",
        stderr(&incremental)
    );
    assert_eq!(stdout(&incremental), "OK\n");
    assert_eq!(stderr(&incremental), "");

    let verbose = repo.run(&["check", "--verbose"]);
    assert_eq!(
        verbose.status.code(),
        Some(0),
        "stderr:\n{}",
        stderr(&verbose)
    );
    assert_eq!(stdout(&verbose), "OK\n");
    assert_eq!(stderr(&verbose), "INFO skipped 1 unsupported files (.go ×1)\n");
}
