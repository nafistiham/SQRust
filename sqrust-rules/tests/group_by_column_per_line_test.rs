use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::layout::group_by_column_per_line::GroupByColumnPerLine;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    GroupByColumnPerLine.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(GroupByColumnPerLine.name(), "Layout/GroupByColumnPerLine");
}

#[test]
fn two_columns_same_line_violation() {
    let sql = "SELECT a, b, COUNT(*) FROM t\nGROUP BY a, b";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Layout/GroupByColumnPerLine");
    assert_eq!(
        diags[0].message,
        "In multi-line GROUP BY, each column should be on its own line"
    );
}

#[test]
fn each_column_own_line_no_violation() {
    let sql = "SELECT a, b FROM t\nGROUP BY\n  a,\n  b";
    assert!(check(sql).is_empty());
}

#[test]
fn single_column_group_by_no_violation() {
    let sql = "SELECT a, COUNT(*) FROM t\nGROUP BY a";
    assert!(check(sql).is_empty());
}

#[test]
fn single_line_query_no_violation() {
    let sql = "SELECT a, b, COUNT(*) FROM t GROUP BY a, b";
    assert!(check(sql).is_empty());
}

#[test]
fn three_columns_violation() {
    let sql = "SELECT a, b, c, COUNT(*) FROM t\nGROUP BY a, b, c";
    let diags = check(sql);
    // Two commas with content after them on the same line
    assert!(!diags.is_empty());
}

#[test]
fn no_group_by_no_violation() {
    let sql = "SELECT a FROM t\nWHERE a = 1";
    assert!(check(sql).is_empty());
}

#[test]
fn group_by_in_comment_no_violation() {
    let sql = "-- GROUP BY a, b\nSELECT 1";
    assert!(check(sql).is_empty());
}

#[test]
fn comma_at_end_of_line_no_violation() {
    let sql = "SELECT a, b FROM t\nGROUP BY\n  a,\n  b";
    assert!(check(sql).is_empty());
}

#[test]
fn group_by_with_rollup_violation() {
    // "a, b" appear on the same line in a multi-line GROUP BY
    let sql = "SELECT a, b FROM t\nGROUP BY a, b WITH ROLLUP";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn group_by_one_and_count_no_violation() {
    // Only one real grouping column; COUNT(*) is an aggregate, not a GROUP BY column
    let sql = "SELECT a, COUNT(*) FROM t\nGROUP BY a";
    assert!(check(sql).is_empty());
}

#[test]
fn multiline_group_by_all_separate_no_violation() {
    let sql = "SELECT a, b, c, COUNT(*) FROM t\nGROUP BY\n  a,\n  b,\n  c";
    assert!(check(sql).is_empty());
}

#[test]
fn empty_file_no_violation() {
    assert!(check("").is_empty());
}

#[test]
fn windows_line_endings_no_violation() {
    let sql = "SELECT\r\n  id,\r\n  name\r\nFROM users\r\nGROUP BY\r\n  id,\r\n  name;\r\n";
    assert!(check(sql).is_empty());
}

#[test]
fn single_line_statement_with_a_final_newline_no_violation() {
    assert!(check("SELECT a, b FROM t GROUP BY a, b;\n\nSELECT 1;\n").is_empty());
}

#[test]
fn comment_after_a_comma_no_violation() {
    assert!(check("SELECT a\nFROM t\nGROUP BY\n  a, -- first\n  b /* c, d */\n").is_empty());
}

#[test]
fn every_group_by_is_checked() {
    let sql =
        "SELECT a FROM t GROUP BY a, b;\n\nSELECT a\nFROM t\nGROUP BY f(a, b), c\nORDER BY a, b;\n";
    let found: Vec<_> = check(sql).iter().map(|d| (d.line, d.col)).collect();
    assert_eq!(found, [(5, 17)]);
}

#[test]
fn leading_commas_no_violation() {
    assert!(check("SELECT a\nFROM t\nGROUP BY\n  a\n  , b\n  , c").is_empty());
}

#[test]
fn group_by_in_a_cte_is_checked() {
    let sql = "WITH a AS (\n  SELECT x, y\n  FROM t\n  GROUP BY x, y\n), b AS (\n  SELECT 1\n)\n\nSELECT * FROM a, b";
    let found: Vec<_> = check(sql).iter().map(|d| (d.line, d.col)).collect();
    assert_eq!(found, [(4, 13)]);
}

#[test]
fn group_by_on_one_line_in_parentheses_no_violation() {
    let sql = "SELECT *\nFROM (SELECT x, y FROM t GROUP BY x, y) AS a, b\nWHERE x IN (1, 2)";
    assert!(check(sql).is_empty());
}

#[test]
fn commas_in_brackets_do_not_separate_columns() {
    let sql = "SELECT a\nFROM t\nGROUP BY GROUPING SETS (a, b), x[f(1, 2)]\nORDER BY a, b";
    assert_eq!(check(sql).len(), 1);
    assert!(check("SELECT a\nFROM t\nGROUP BY ROLLUP (a, b)").is_empty());
    assert!(check("SELECT a\nFROM t\nGROUP BY x[f(1, 2)]").is_empty());
}
