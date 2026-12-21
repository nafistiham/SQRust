use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::structure::correlated_subquery::CorrelatedSubquery;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    CorrelatedSubquery.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(CorrelatedSubquery.name(), "Structure/CorrelatedSubquery");
}

#[test]
fn parse_error_returns_no_violations() {
    let sql = "SELECTT INVALID GARBAGE @@##";
    let ctx = FileContext::from_source(sql, "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = CorrelatedSubquery.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn subquery_in_where_flagged() {
    let diags = check(
        "SELECT * FROM orders o WHERE o.amount > (SELECT AVG(i.amount) FROM orders i WHERE i.dept = o.dept)",
    );
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Structure/CorrelatedSubquery");
}

#[test]
fn subquery_in_having_flagged() {
    let diags = check(
        "SELECT t.dept, COUNT(*) FROM t GROUP BY t.dept HAVING COUNT(*) > (SELECT AVG(cnt) FROM summary s WHERE s.dept = t.dept)",
    );
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Structure/CorrelatedSubquery");
}

#[test]
fn in_subquery_in_where_flagged() {
    let diags = check(
        "SELECT * FROM orders WHERE order_id IN (SELECT order_id FROM flagged_orders f WHERE f.dept = orders.dept)",
    );
    assert_eq!(diags.len(), 1);
}

#[test]
fn no_subquery_in_where_no_violation() {
    let diags = check("SELECT * FROM orders WHERE amount > 100");
    assert!(diags.is_empty());
}

#[test]
fn no_subquery_no_violation() {
    let diags = check("SELECT id, name FROM customers WHERE active = 1");
    assert!(diags.is_empty());
}

#[test]
fn simple_join_no_violation() {
    let diags = check("SELECT o.id, c.name FROM orders o JOIN customers c ON o.customer_id = c.id");
    assert!(diags.is_empty());
}

#[test]
fn subquery_in_select_not_flagged() {
    // Subquery in SELECT projection is not a correlated subquery concern for this rule
    let diags = check("SELECT (SELECT COUNT(*) FROM orders) AS total FROM dual");
    assert!(diags.is_empty());
}

#[test]
fn subquery_in_from_not_flagged() {
    let diags = check("SELECT * FROM (SELECT id, name FROM customers WHERE active = 1) sub");
    assert!(diags.is_empty());
}

#[test]
fn multiple_subqueries_in_where_multiple_violations() {
    let diags = check(
        "SELECT * FROM t WHERE a IN (SELECT a FROM a_table x WHERE x.id = t.id) \
         AND b IN (SELECT b FROM b_table y WHERE y.id = t.id)",
    );
    assert_eq!(diags.len(), 2);
}

#[test]
fn subquery_in_cte_where_flagged() {
    let sql = "
        WITH filtered AS (
            SELECT id FROM orders o WHERE amount > (
                SELECT AVG(i.amount) FROM orders i WHERE i.dept = o.dept
            )
        )
        SELECT * FROM filtered
    ";
    let diags = check(sql);
    assert_eq!(diags.len(), 1, "subquery in CTE WHERE should be detected");
}

#[test]
fn message_mentions_performance() {
    let diags = check(
        "SELECT * FROM orders o WHERE o.amount > (SELECT AVG(i.amount) FROM orders i WHERE i.dept = o.dept)",
    );
    assert_eq!(diags.len(), 1);
    let msg = diags[0].message.to_lowercase();
    assert!(
        msg.contains("correlated")
            || msg.contains("join")
            || msg.contains("row")
            || msg.contains("per"),
        "expected message to mention performance concern, got: {}",
        diags[0].message
    );
}

#[test]
fn line_col_nonzero() {
    let diags = check(
        "SELECT * FROM orders o WHERE o.amount > (SELECT AVG(i.amount) FROM orders i WHERE i.dept = o.dept)",
    );
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1, "line must be >= 1");
    assert!(diags[0].col >= 1, "col must be >= 1");
}

#[test]
fn exists_subquery_in_where_flagged() {
    let diags = check(
        "SELECT * FROM customers c WHERE EXISTS (SELECT 1 FROM orders o WHERE o.customer_id = c.id)",
    );
    assert_eq!(diags.len(), 1);
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    CorrelatedSubquery.check(&ctx)
}

#[test]
fn subquery_without_outer_reference_not_flagged() {
    let sql = "SELECT id FROM orders WHERE amount > (SELECT AVG(amount) FROM orders);";
    assert!(check_in("ansi", sql).is_empty());
    for sql in [
        "SELECT * FROM orders o WHERE o.amount > (SELECT AVG(amount) FROM orders)",
        "SELECT * FROM orders WHERE order_id IN (SELECT order_id FROM flagged_orders)",
        "SELECT dept FROM t GROUP BY dept HAVING COUNT(*) > (SELECT AVG(cnt) FROM summary)",
        "SELECT * FROM t WHERE EXISTS (SELECT 1 FROM u WHERE u.id > 0)",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn position_is_the_subquery() {
    let diags = check(
        "SELECT o.id FROM orders o\nWHERE o.x IN (SELECT 1)\n  AND EXISTS (SELECT 1 FROM lines l WHERE l.order_id = o.id)",
    );
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (3, 15));
}

#[test]
fn inner_table_hides_outer_table_of_the_same_name() {
    let sql = "SELECT o.id FROM orders o WHERE EXISTS (SELECT 1 FROM returns o WHERE o.id > 0)";
    assert!(check(sql).is_empty());
    let sql = "SELECT o.id FROM orders o WHERE EXISTS (SELECT 1 FROM returns R WHERE r.id > O.id)";
    assert_eq!(check(sql).len(), 1);
}

#[test]
fn unknown_qualifier_is_not_an_outer_reference() {
    let sql =
        "SELECT o.id FROM orders o WHERE EXISTS (SELECT 1 FROM x WHERE sales.x.id = missing.id)";
    assert!(check(sql).is_empty());
}

#[test]
fn outer_reference_is_found_wherever_it_is() {
    for subquery in [
        "SELECT COALESCE(MAX(x.id), o.id) FROM x",
        "SELECT x.id FROM x JOIN y ON y.id = x.id AND y.day = o.day",
        "SELECT x.id FROM x WHERE x.name LIKE o.name",
        "SELECT x.id FROM x GROUP BY x.id HAVING MAX(x.day) > o.day",
        "SELECT x.id FROM x ORDER BY ABS(x.day - o.day) LIMIT 1",
        "SELECT x.id FROM x UNION ALL SELECT y.id FROM y WHERE y.day = o.day",
        "SELECT x.id FROM (SELECT y.id FROM y WHERE y.day = o.day) x",
        "WITH y AS (SELECT z.id FROM z WHERE z.day = o.day) SELECT y.id FROM y",
    ] {
        let sql = format!("SELECT o.id FROM orders o WHERE o.id = ({subquery})");
        assert_eq!(check(&sql).len(), 1, "{sql}");
    }
}

#[test]
fn nested_subquery_that_uses_the_outermost_table_is_correlated_at_both_levels() {
    let sql = "SELECT o.id FROM o WHERE o.id IN (SELECT x.id FROM x WHERE x.id IN \
               (SELECT y.id FROM y WHERE y.day = o.day))";
    assert_eq!(check(sql).len(), 2);
}

#[test]
fn unnest_of_an_outer_column_is_an_outer_reference() {
    let sql =
        "SELECT o.id FROM o WHERE EXISTS (SELECT 1 FROM UNNEST(o.items) AS item WHERE item > 1)";
    assert_eq!(check_in("bigquery", sql).len(), 1);
}
