//! dbt models are Jinja templates. They used to fail to parse, which silenced
//! every rule that needs a syntax tree on the files most users have.

use assert_cmd::Command;
use std::fs;
use tempfile::TempDir;

fn check(model: &str) -> String {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("model.sql"), model).unwrap();
    let output = Command::cargo_bin("sqrust")
        .unwrap()
        .current_dir(dir.path())
        .args(["check", "model.sql"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&output.stdout).into_owned()
}

const MODEL: &str = "\
{{ config(materialized='incremental') }}

WITH orders AS (
    SELECT *
    FROM {{ ref('stg_orders') }}
    {% if is_incremental() %}
    WHERE updated_at > (SELECT MAX(updated_at) FROM {{ this }})
    {% endif %}
),

unused AS (
    SELECT id FROM {{ source('app', 'users') }}
)

SELECT id FROM orders
";

#[test]
fn rules_that_need_the_syntax_tree_run_on_a_model() {
    let stdout = check(MODEL);
    assert!(!stdout.contains("Parse/Error"), "{stdout}");
    assert!(stdout.contains("[Lint/UnusedCte]"), "{stdout}");
    assert!(stdout.contains("[Convention/SelectStar]"), "{stdout}");
}

#[test]
fn a_message_quotes_the_tag_and_not_its_stand_in() {
    let stdout = check(
        "SELECT a.id, b.id FROM {{ ref('x') }} a JOIN {{ ref('x') }} b ON a.id = b.parent_id\n",
    );
    assert!(!stdout.contains("j__ref"), "{stdout}");
}
