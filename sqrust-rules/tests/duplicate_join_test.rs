use sqrust_core::{FileContext, Rule};
use sqrust_rules::lint::duplicate_join::DuplicateJoin;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    DuplicateJoin.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(DuplicateJoin.name(), "Lint/DuplicateJoin");
}

#[test]
fn parse_error_returns_no_violations() {
    assert!(check("SELECT FROM FROM WHERE").is_empty());
}

#[test]
fn no_joins_no_violation() {
    assert!(check("SELECT id FROM t WHERE id > 1").is_empty());
}

#[test]
fn two_different_tables_no_violation() {
    assert!(check("SELECT t.id FROM t JOIN u ON t.id = u.t_id").is_empty());
}

#[test]
fn same_table_twice_flagged() {
    let d = check("SELECT o.id FROM orders o JOIN users a ON a.id = o.user_id JOIN users b ON b.id = o.user_id");
    assert_eq!(d.len(), 1);
}

#[test]
fn same_table_three_times_flagged() {
    // Each join that repeats an earlier one can go.
    let d = check(
        "SELECT o.id FROM o JOIN t a ON a.id = o.p JOIN t b ON b.id = o.p JOIN t c ON c.id = o.p",
    );
    assert_eq!(d.len(), 2);
}

#[test]
fn main_table_and_join_same_no_violation() {
    // A self join: the main table has no condition that could repeat.
    assert!(check("SELECT t.id FROM t JOIN t AS t2 ON t.id = t2.parent_id").is_empty());
}

#[test]
fn schema_qualified_same_table_flagged() {
    let d = check("SELECT o.id FROM o JOIN schema1.orders a ON a.id = o.ref JOIN schema1.orders b ON b.id = o.ref");
    assert_eq!(d.len(), 1);
}

#[test]
fn different_schemas_same_name_no_violation() {
    // schema1.orders and schema2.orders are different tables
    assert!(check("SELECT o.id FROM o JOIN schema1.orders a ON a.id = o.ref JOIN schema2.orders b ON b.id = o.ref").is_empty());
}

#[test]
fn message_mentions_duplicate() {
    let d = check("SELECT o.id FROM o JOIN t a ON a.id = o.t_id JOIN t b ON b.id = o.t_id");
    assert_eq!(d.len(), 1);
    let msg = d[0].message.to_lowercase();
    assert!(
        msg.contains("duplicate")
            || msg.contains("joined")
            || msg.contains("twice")
            || msg.contains("more than once"),
        "expected message to mention duplicate join, got: {}",
        d[0].message
    );
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT o.id FROM o JOIN t a ON a.id = o.t_id JOIN t b ON b.id = o.t_id");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].rule, "Lint/DuplicateJoin");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT o.id FROM o JOIN t a ON a.id = o.t_id JOIN t b ON b.id = o.t_id");
    assert_eq!(d.len(), 1);
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn subquery_own_joins_checked_independently() {
    // Subquery's own duplicate join should be flagged
    let d = check("SELECT * FROM (SELECT o.id FROM o JOIN t a ON a.id = o.t_id JOIN t b ON b.id = o.t_id) sub");
    assert_eq!(d.len(), 1);
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    DuplicateJoin.check(&FileContext::from_source_with_dialect(
        sql,
        "test.sql",
        Some(dialect),
    ))
}

/// The line and column of each violation.
fn places(diags: &[sqrust_core::Diagnostic]) -> Vec<(usize, usize)> {
    diags.iter().map(|d| (d.line, d.col)).collect()
}

#[test]
fn joining_a_table_twice_for_two_reasons_is_fine() {
    for sql in [
        "SELECT e.id FROM employees AS e LEFT JOIN employees AS m ON e.manager_id = m.id;",
        "SELECT o.id FROM orders o JOIN users b ON o.buyer = b.id JOIN users s ON o.seller = s.id",
        "SELECT a.id FROM t a JOIN t b ON a.p = b.id JOIN t c ON b.p = c.id",
        "SELECT o.id FROM orders o LEFT JOIN tags a ON a.order_id = o.id AND a.kind = 'x' LEFT JOIN tags b ON b.order_id = o.id AND b.kind = 'X'",
        "SELECT a.n FROM digits a CROSS JOIN digits b CROSS JOIN digits c",
        "SELECT 1 FROM t LEFT JOIN series(1, 3) a ON TRUE LEFT JOIN series(1, 5) b ON TRUE",
    ] {
        assert!(check_in("ansi", sql).is_empty(), "{sql}");
    }
}

#[test]
fn the_alias_does_not_hide_a_repeated_join() {
    for sql in [
        "SELECT o.id FROM orders o JOIN users a ON a.id = o.user_id\nLEFT JOIN Users AS b ON B.id = o.user_id",
        "SELECT o.id FROM orders o JOIN users ON users.id = o.user_id\nLEFT JOIN users b ON b.id = o.user_id",
        "SELECT o.id FROM orders o JOIN users a ON lower(a.name) = 'x'\nLEFT JOIN users b ON lower(b.name)  =  'x'",
        "SELECT o.id FROM orders o JOIN users a USING (id, day)\nLEFT JOIN users b USING (id, day)",
    ] {
        assert_eq!(places(&check(sql)), [(2, 11)], "{sql}");
    }
}
