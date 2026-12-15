use std::fs;
use std::path::Path;
use std::process::{Command, Output};

const BINARY: &str = env!("CARGO_BIN_EXE_agent-guard");

fn run(root: &Path, args: &[&str]) -> Output {
    Command::new(BINARY)
        .args(args)
        .current_dir(root)
        .output()
        .unwrap_or_else(|error| panic!("failed to run {args:?}: {error}"))
}

fn assert_success(label: &str, output: &Output) {
    assert!(
        output.status.success(),
        "{label} failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn baseline_then_check_passes_without_caps() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));

    let baseline = run(root, &["baseline"]);
    assert_success("baseline", &baseline);

    let raw = fs::read_to_string(root.join(".file-sizes.json"))
        .expect("read .file-sizes.json after baseline");
    let config: serde_json::Value =
        serde_json::from_str(&raw).expect("parse .file-sizes.json after baseline");
    for section in ["files", "functions", "markdown"] {
        let count = config["caps"][section]
            .as_object()
            .unwrap_or_else(|| panic!("caps.{section} must be an object"))
            .len();
        assert_eq!(count, 0, "caps.{section} must be empty");
    }

    let check = run(root, &["check"]);
    assert_success("check", &check);
    let stdout = String::from_utf8_lossy(&check.stdout);
    assert_eq!(
        stdout.trim(),
        "agent-guard check passed.",
        "check must pass without policy warnings"
    );
}
