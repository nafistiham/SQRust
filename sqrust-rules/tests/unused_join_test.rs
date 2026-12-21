use sqrust_core::{FileContext, Rule};
use sqrust_rules::structure::unused_join::UnusedJoin;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    UnusedJoin.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(UnusedJoin.name(), "Structure/UnusedJoin");
}

#[test]
fn parse_error_returns_no_violations() {
    assert!(check("SELECT FROM FROM WHERE").is_empty());
}

#[test]
fn no_join_no_violation() {
    assert!(check("SELECT id FROM orders").is_empty());
}

#[test]
fn join_used_in_select_no_violation() {
    assert!(
        check("SELECT a.id, b.name FROM orders AS a JOIN customers AS b ON a.cid = b.id")
            .is_empty()
    );
}

#[test]
fn join_used_in_where_no_violation() {
    assert!(check(
        "SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id WHERE b.active = 1"
    )
    .is_empty());
}

#[test]
fn unused_join_flagged() {
    let d = check("SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id");
    assert_eq!(d.len(), 1);
}

#[test]
fn two_unused_joins_flagged() {
    let d = check("SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id JOIN products AS p ON a.pid = p.id");
    assert_eq!(d.len(), 2);
}

#[test]
fn join_used_in_order_by_no_violation() {
    assert!(check(
        "SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id ORDER BY b.name"
    )
    .is_empty());
}

#[test]
fn message_mentions_join_or_table() {
    let d = check("SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id");
    assert!(
        d[0].message.to_lowercase().contains("join") || d[0].message.to_lowercase().contains("b")
    );
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id");
    assert_eq!(d[0].rule, "Structure/UnusedJoin");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT a.id FROM orders AS a JOIN customers AS b ON a.cid = b.id");
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn join_used_in_having_no_violation() {
    assert!(check("SELECT a.id, COUNT(*) FROM orders AS a JOIN customers AS b ON a.cid = b.id GROUP BY a.id HAVING MAX(b.score) > 5").is_empty());
}

#[test]
fn join_without_alias_used_no_violation() {
    assert!(check(
        "SELECT orders.id, customers.name FROM orders JOIN customers ON orders.cid = customers.id"
    )
    .is_empty());
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    UnusedJoin.check(&ctx)
}

#[test]
fn join_used_by_a_wildcard_no_violation() {
    let sql = "SELECT c.* FROM orders AS o JOIN customers AS c ON o.customer_id = c.id;";
    assert!(check_in("postgres", sql).is_empty());
    assert!(check("SELECT * FROM orders o JOIN customers c ON o.customer_id = c.id").is_empty());
    let sql = "SELECT o.* FROM orders o JOIN customers c ON o.customer_id = c.id";
    assert_eq!(check(sql).len(), 1);
}

#[test]
fn join_used_by_another_join_no_violation() {
    let sql = "SELECT p.name FROM orders AS o JOIN customers AS c ON o.customer_id = c.id JOIN plans AS p ON c.plan_id = p.id;";
    assert!(check_in("postgres", sql).is_empty());
    let sql = "SELECT i.x FROM orders o JOIN customers c ON o.cid = c.id CROSS JOIN LATERAL (SELECT x FROM items WHERE items.cid = c.id) i";
    assert!(check_in("postgres", sql).is_empty());
}

#[test]
fn join_used_in_any_expression_no_violation() {
    for sql in [
        "SELECT o.id FROM o JOIN c ON o.cid = c.id WHERE c.name LIKE 'a%'",
        "SELECT SUM(o.x) OVER (PARTITION BY c.region) FROM o JOIN c ON o.cid = c.id",
        "SELECT o.id FROM o JOIN c ON o.cid = c.id WHERE EXISTS (SELECT 1 FROM r WHERE r.id = c.rid)",
        "SELECT o.id, TO_JSON(c) FROM o JOIN c ON o.cid = c.id",
        "SELECT o.id FROM o JOIN c ON o.cid = c.id SORT BY c.name",
        "SELECT COUNT(c.*) FROM o JOIN c ON o.cid = c.id",
        "SELECT o.id FROM o JOIN sales.c ON o.cid = sales.c.id WHERE sales.c.x = 1",
    ] {
        assert!(check_in("postgres", sql).is_empty(), "{sql}");
    }
}

#[test]
fn subquery_with_its_own_table_of_that_name_does_not_use_the_join() {
    let sql = "SELECT o.id FROM o JOIN c ON o.cid = c.id WHERE EXISTS (SELECT 1 FROM r AS c WHERE c.x = 1)";
    assert_eq!(check(sql).len(), 1);
}

#[test]
fn position_is_the_joined_table() {
    let sql = "SELECT o.c, 'C'\nFROM orders o\nJOIN \"Customers\" AS \"C\" ON o.customer_id = \"C\".id\nJOIN 'x.csv' ON 1 = 1";
    let positions: Vec<_> = check_in("duckdb", sql)
        .iter()
        .map(|d| (d.line, d.col))
        .collect();
    // The parser gives no position for a file name, so there it is the SELECT.
    assert_eq!(positions, [(3, 6), (1, 1)]);
}

#[test]
fn a_column_without_a_table_may_come_from_the_join() {
    assert!(check("SELECT o.id, name FROM o JOIN c ON c.id = o.cid").is_empty());
    // An alias of the query itself says nothing about the join.
    assert_eq!(
        check("SELECT o.id AS x FROM o JOIN c ON c.id = o.cid ORDER BY x").len(),
        1
    );
}
