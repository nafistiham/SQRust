//! `sqrust.toml` and the `sqrust rules` command.

use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

/// Runs sqrust in `dir` and returns (exit code, stdout, stderr).
fn sqrust(dir: &TempDir, args: &[&str]) -> (i32, String, String) {
    let output = Command::cargo_bin("sqrust")
        .unwrap()
        .current_dir(dir.path())
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn project(config: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("sqrust.toml"), config).unwrap();
    fs::write(dir.path().join("q.sql"), "SELECT * FROM t;\n").unwrap();
    dir
}

#[test]
fn a_misspelled_rule_is_reported() {
    let dir = project("[rules]\ndisable = ['Convention/SelectStarr']\n");
    let (_, stdout, stderr) = sqrust(&dir, &["check", "."]);
    assert!(
        stderr.contains("'Convention/SelectStarr', which is not a rule"),
        "{stderr}"
    );
    assert!(stdout.contains("[Convention/SelectStar]"));
}

#[test]
fn a_rule_can_be_disabled_and_enabled_again() {
    let dir = project("# keep this comment\n");
    let config = || fs::read_to_string(dir.path().join("sqrust.toml")).unwrap();

    let (code, stdout, _) = sqrust(&dir, &["rules", "--disable", "Convention/SelectStar"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("Disabled: Convention/SelectStar"));
    assert!(config().contains("# keep this comment"));
    assert!(!sqrust(&dir, &["check", "."])
        .1
        .contains("[Convention/SelectStar]"));

    let (_, stdout, _) = sqrust(&dir, &["rules", "--disable", "Convention/SelectStar"]);
    assert!(stdout.contains("already disabled"));

    sqrust(&dir, &["rules", "--enable", "Convention/SelectStar"]);
    assert!(sqrust(&dir, &["check", "."])
        .1
        .contains("[Convention/SelectStar]"));
}

#[test]
fn a_broken_config_is_an_error_everywhere() {
    for config in ["[rules]\ndisable = 'x'\n", "not toml"] {
        let dir = project(config);
        for args in [
            &["rules"][..],
            &["check", "."],
            &["fmt", "."],
            &["rules", "--disable", "Convention/SelectStar"],
        ] {
            let (code, _, stderr) = sqrust(&dir, args);
            assert_eq!(code, 2, "{args:?} with {config:?}: {stderr}");
        }
    }
}

#[test]
fn a_parse_error_points_at_its_line() {
    let dir = project("");
    fs::write(dir.path().join("q.sql"), "SELECT 1;\nSELECT FROM WHERE;\n").unwrap();
    let (_, stdout, _) = sqrust(&dir, &["check", "q.sql"]);
    let line = stdout.lines().find(|l| l.contains("Parse/Error")).unwrap();
    assert!(line.starts_with("q.sql:2:"), "{line}");
}
