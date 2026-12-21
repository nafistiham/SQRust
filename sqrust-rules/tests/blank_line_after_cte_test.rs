use sqrust_core::{FileContext, Rule};
use sqrust_rules::layout::blank_line_after_cte::BlankLineAfterCte;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    BlankLineAfterCte.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(BlankLineAfterCte.name(), "Layout/BlankLineAfterCte");
}

#[test]
fn main_query_right_after_the_cte_flagged() {
    let d = check("WITH a AS (\n    SELECT 1\n)\nSELECT * FROM a");
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].line, d[0].col), (4, 1));
    assert_eq!(d[0].rule, "Layout/BlankLineAfterCte");
    assert_eq!(
        d[0].message,
        "Missing blank line between the last CTE and the main query"
    );
}

#[test]
fn blank_line_before_the_main_query_no_violation() {
    assert!(check("WITH a AS (\n    SELECT 1\n)\n\nSELECT * FROM a").is_empty());
    assert!(check("WITH a AS (\r\n    SELECT 1\r\n)\r\n\r\nSELECT * FROM a\r\n").is_empty());
}

#[test]
fn no_cte_no_violation() {
    assert!(check("SELECT id FROM t WHERE id > 1").is_empty());
}

#[test]
fn only_the_gap_after_the_last_cte_counts() {
    // `BlankLineBetweenCTEs` checks the gaps between CTEs.
    let between =
        "WITH a AS (\n    SELECT 1\n),\nb AS (\n    SELECT 2\n)\n\nSELECT * FROM a JOIN b ON 1=1";
    assert!(check(between).is_empty());
    let after =
        "WITH a AS (\n    SELECT 1\n),\n\nb AS (\n    SELECT 2\n)\nSELECT * FROM a JOIN b ON 1=1";
    assert_eq!(check(after).len(), 1);
}

#[test]
fn comment_before_the_main_query() {
    assert!(check("WITH a AS (\n    SELECT 1\n)\n\n-- all of it\nSELECT * FROM a").is_empty());
    assert!(check("WITH a AS (\n    SELECT 1\n)\n-- end\n\nSELECT * FROM a").is_empty());
    assert_eq!(
        check("WITH a AS (\n    SELECT 1\n)\n-- all of it\nSELECT * FROM a").len(),
        1
    );
}

#[test]
fn statement_on_one_line_no_violation() {
    assert!(check("WITH a AS (SELECT 1) SELECT * FROM a").is_empty());
    assert!(
        check("WITH a AS (SELECT 1), b AS (SELECT 2) SELECT * FROM a;\n\nSELECT 1;\n").is_empty()
    );
}

#[test]
fn cte_with_nested_parens() {
    let sql = "WITH a (x) AS (\n    SELECT COALESCE(x, (1)) FROM t\n)\n\nSELECT * FROM a";
    assert!(check(sql).is_empty());
}

#[test]
fn cte_in_a_subquery_is_checked() {
    let sql = "SELECT * FROM (\n  WITH a AS (SELECT 1)\n  SELECT * FROM a\n) AS b";
    let d = check(sql);
    assert_eq!(d.len(), 1);
    assert_eq!((d[0].line, d[0].col), (3, 3));
}

#[test]
fn comma_after_the_last_cte() {
    assert!(check("WITH a AS (\n    SELECT 1\n),\n\nSELECT * FROM a").is_empty());
    assert_eq!(
        check("WITH a AS (\n    SELECT 1\n),\nSELECT * FROM a").len(),
        1
    );
}

#[test]
fn incomplete_statement_no_violation() {
    for sql in [
        "WITH",
        "WITH a AS (\n SELECT 1",
        "WITH a AS (\n SELECT 1\n)",
        "WITH a AS (\n SELECT 1\n)\n;",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn with_that_starts_no_cte_no_violation() {
    let sql = "CREATE TABLE users (\n  created_at TIMESTAMP WITH TIME ZONE DEFAULT now(),\n  updated_at TIMESTAMP WITH TIME ZONE DEFAULT now()\n);\n";
    assert!(check(sql).is_empty());
}

#[test]
fn cte_in_a_dbt_model() {
    let model = |gap| {
        format!("{{{{ config(a='b') }}}}\n\nWITH a AS (\n    SELECT * FROM {{{{ ref('t') }}}}\n){gap}SELECT * FROM a\n")
    };
    assert!(check(&model("\n\n")).is_empty());
    assert_eq!(check(&model("\n")).len(), 1);
}

#[test]
fn macro_after_the_last_comma_is_not_the_main_query() {
    let sql = "WITH a AS (\n    SELECT 1\n),\n{{ cte_and_query('a') }}\n";
    assert!(check(sql).is_empty());
}
