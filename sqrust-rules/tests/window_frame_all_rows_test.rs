use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::structure::window_frame_all_rows::WindowFrameAllRows;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    WindowFrameAllRows.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(WindowFrameAllRows.name(), "Structure/WindowFrameAllRows");
}

#[test]
fn rows_unbounded_preceding_following_no_partition_one_violation() {
    let diags = check(
        "SELECT SUM(val) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t",
    );
    assert_eq!(diags.len(), 1);
}

#[test]
fn rows_unbounded_preceding_following_with_partition_no_violation() {
    let diags = check(
        "SELECT SUM(val) OVER (PARTITION BY grp ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t",
    );
    assert!(diags.is_empty());
}

#[test]
fn rows_unbounded_preceding_following_with_order_by_no_partition_one_violation() {
    let diags = check(
        "SELECT SUM(val) OVER (ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t",
    );
    assert_eq!(diags.len(), 1);
}

#[test]
fn rows_unbounded_preceding_following_with_partition_and_order_by_no_violation() {
    let diags = check(
        "SELECT SUM(val) OVER (PARTITION BY grp ORDER BY id ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t",
    );
    assert!(diags.is_empty());
}

#[test]
fn rows_unbounded_preceding_current_row_no_violation() {
    let diags =
        check("SELECT SUM(val) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW) FROM t");
    assert!(diags.is_empty());
}

#[test]
fn rows_current_row_unbounded_following_no_violation() {
    let diags =
        check("SELECT SUM(val) OVER (ROWS BETWEEN CURRENT ROW AND UNBOUNDED FOLLOWING) FROM t");
    assert!(diags.is_empty());
}

#[test]
fn empty_over_no_violation() {
    let diags = check("SELECT SUM(val) OVER () FROM t");
    assert!(diags.is_empty());
}

#[test]
fn over_with_order_by_only_no_violation() {
    let diags = check("SELECT SUM(val) OVER (ORDER BY id) FROM t");
    assert!(diags.is_empty());
}

#[test]
fn row_number_over_order_by_no_violation() {
    let diags = check("SELECT ROW_NUMBER() OVER (ORDER BY id) FROM t");
    assert!(diags.is_empty());
}

#[test]
fn parse_error_no_violation() {
    let diags = check("NOT VALID SQL @@@");
    assert!(diags.is_empty());
}

#[test]
fn violation_detected_in_subquery() {
    let diags = check(
        "SELECT x FROM (SELECT SUM(val) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t) sub",
    );
    assert_eq!(diags.len(), 1);
}

#[test]
fn violation_detected_in_cte() {
    let diags = check(
        "WITH cte AS (SELECT SUM(val) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t) SELECT * FROM cte",
    );
    assert_eq!(diags.len(), 1);
}

#[test]
fn message_contains_partition_by_or_entire_table() {
    let diags = check(
        "SELECT SUM(val) OVER (ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING) FROM t",
    );
    assert_eq!(diags.len(), 1);
    let msg = &diags[0].message;
    assert!(msg.contains("PARTITION BY") || msg.contains("entire table"));
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    WindowFrameAllRows.check(&ctx)
}

const ALL_ROWS: &str = "ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING";

#[test]
fn partition_by_of_a_named_window_no_violation() {
    let sql = format!("SELECT SUM(amount) OVER (w {ALL_ROWS}) AS total\nFROM orders\nWINDOW w AS (PARTITION BY customer_id);");
    assert!(check_in("postgres", &sql).is_empty());
    let sql = format!(
        "SELECT SUM(a) OVER (w2 {ALL_ROWS}) FROM t WINDOW w1 AS (PARTITION BY id), w2 AS (w1)"
    );
    assert!(check(&sql).is_empty());
    let sql = format!("SELECT SUM(a) OVER w FROM t WINDOW w AS (PARTITION BY id {ALL_ROWS})");
    assert!(check(&sql).is_empty());
}

#[test]
fn named_window_without_partition_by_one_violation() {
    let sql = "SELECT a FROM t ORDER BY SUM(a) OVER w".to_string();
    assert!(check(&sql).is_empty());
    let sql = format!("SELECT a FROM t WINDOW w AS ({ALL_ROWS}) ORDER BY SUM(a) OVER w");
    assert_eq!(check(&sql).len(), 1);
}

#[test]
fn named_window_belongs_to_its_own_select() {
    let sql = format!(
        "SELECT SUM(a) OVER (w {ALL_ROWS}) FROM (\nSELECT SUM(b) OVER (w {ALL_ROWS}) AS a FROM t WINDOW w AS ()\n) q WINDOW w AS (PARTITION BY a)"
    );
    let diags = check(&sql);
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 15));
}

#[test]
fn windows_that_name_each_other_do_not_hang() {
    let sql = format!("SELECT SUM(a) OVER (v {ALL_ROWS}) FROM t WINDOW v AS (w), w AS (v)");
    assert_eq!(check(&sql).len(), 1);
}
