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

#[test]
fn patterns_do_not_match_folders_above_the_project() {
    let dir = TempDir::new().unwrap();
    let project = dir.path().join("target/analytics");
    fs::create_dir_all(project.join("models")).unwrap();
    fs::create_dir_all(project.join("sub/target")).unwrap();
    fs::write(
        project.join("sqrust.toml"),
        "[sqrust]\nexclude = ['target/**']\n",
    )
    .unwrap();
    for file in ["models/kept.sql", "sub/target/gone.sql"] {
        fs::write(project.join(file), "SELECT * FROM t;\n").unwrap();
    }

    let full_path = project.to_string_lossy().into_owned();
    for path in ["target/analytics", "./target/analytics/models", &full_path] {
        let (_, stdout, _) = sqrust(&dir, &["check", path]);
        assert!(stdout.contains("kept.sql"), "{path}: {stdout}");
        assert!(!stdout.contains("gone.sql"), "{path}: {stdout}");
    }
}

#[test]
fn a_sibling_folder_does_not_lend_its_config() {
    let dir = TempDir::new().unwrap();
    for folder in ["a", "b"] {
        fs::create_dir(dir.path().join(folder)).unwrap();
        fs::write(dir.path().join(folder).join("q.sql"), "SELECT * FROM t;\n").unwrap();
    }
    fs::write(
        dir.path().join("a/sqrust.toml"),
        "[rules]\ndisable = ['Convention/SelectStar']\n",
    )
    .unwrap();

    let output = Command::cargo_bin("sqrust")
        .unwrap()
        .current_dir(dir.path().join("a"))
        .args(["check", "../b"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&output.stdout).contains("[Convention/SelectStar]"));
}

#[test]
fn a_broken_pattern_is_reported() {
    let dir = project("[sqrust]\nexclude = ['target/***']\n");
    let (_, _, stderr) = sqrust(&dir, &["check", "."]);
    assert!(
        stderr.contains("'target/***', which is not a valid pattern"),
        "{stderr}"
    );
}

#[test]
fn a_rule_listed_by_its_old_name_can_be_enabled() {
    let dir = project("[rules]\ndisable = ['SelectStar', 'Layout/LongLines']\n");
    let (code, stdout, _) = sqrust(&dir, &["rules", "--enable", "Convention/SelectStar"]);
    assert_eq!(code, 0);
    assert!(stdout.starts_with("Enabled: "), "{stdout}");
    let config = fs::read_to_string(dir.path().join("sqrust.toml")).unwrap();
    assert!(!config.contains("SelectStar"), "{config}");
    assert!(config.contains("Layout/LongLines"), "{config}");
}

#[test]
fn enable_and_disable_do_not_go_together() {
    let dir = project("");
    let rule = "Convention/SelectStar";
    let (code, _, stderr) = sqrust(&dir, &["rules", "--enable", rule, "--disable", rule]);
    assert_eq!(code, 2);
    assert!(stderr.contains("cannot be used with"), "{stderr}");
}
