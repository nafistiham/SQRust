use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::structure::subquery_in_join_condition::SubqueryInJoinCondition;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    SubqueryInJoinCondition.check(&ctx)
}

// ── rule metadata ─────────────────────────────────────────────────────────────

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        SubqueryInJoinCondition.name(),
        "Structure/SubqueryInJoinCondition"
    );
}

// ── parse error ───────────────────────────────────────────────────────────────

#[test]
fn parse_error_returns_no_violations() {
    let sql = "SELECTT INVALID GARBAGE @@##";
    let ctx = FileContext::from_source(sql, "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = SubqueryInJoinCondition.check(&ctx);
        assert!(diags.is_empty());
    }
}

// ── violations ────────────────────────────────────────────────────────────────

#[test]
fn subquery_directly_in_on_clause_one_violation() {
    let sql = "SELECT a.id FROM a JOIN b ON (SELECT MAX(id) FROM c) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Structure/SubqueryInJoinCondition");
}

#[test]
fn subquery_in_on_clause_multiline_one_violation() {
    let sql = "SELECT a.id\nFROM a\nJOIN b ON\n(SELECT MAX(id) FROM c) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn subquery_in_on_clause_indented_one_violation() {
    let sql = "SELECT a.id\nFROM a\nJOIN b ON\n    (SELECT MAX(id) FROM c) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn subquery_in_on_clause_lowercase_one_violation() {
    let sql = "select a.id from a join b on (select max(id) from c) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn two_joins_with_subqueries_two_violations() {
    let sql = "SELECT a.id FROM a \
               JOIN b ON (SELECT MAX(id) FROM c) = a.id \
               JOIN d ON (SELECT MIN(id) FROM e) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 2);
}

// ── no violations ─────────────────────────────────────────────────────────────

#[test]
fn simple_join_no_violation() {
    let sql = "SELECT a.id FROM a JOIN b ON a.id = b.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn join_on_with_column_comparison_no_violation() {
    let sql = "SELECT * FROM orders o JOIN customers c ON o.customer_id = c.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn subquery_in_where_not_flagged() {
    let sql = "SELECT a.id FROM a JOIN b ON a.id = b.id WHERE a.id IN (SELECT id FROM c)";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn subquery_in_select_not_flagged() {
    let sql = "SELECT (SELECT MAX(id) FROM b) AS max_id FROM a JOIN c ON a.id = c.a_id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn no_join_no_violation() {
    let sql = "SELECT id FROM t WHERE id > 5";
    let diags = check(sql);
    assert!(diags.is_empty());
}

// ── diagnostic fields ─────────────────────────────────────────────────────────

#[test]
fn message_contains_expected_text() {
    let sql = "SELECT a.id FROM a JOIN b ON (SELECT MAX(id) FROM c) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    let msg = &diags[0].message;
    assert!(
        msg.contains("index")
            || msg.contains("CTE")
            || msg.contains("subquery")
            || msg.contains("JOIN"),
        "unexpected message: {msg}"
    );
}

#[test]
fn line_col_nonzero() {
    let sql = "SELECT a.id FROM a JOIN b ON (SELECT MAX(id) FROM c) = a.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1, "line must be >= 1");
    assert!(diags[0].col >= 1, "col must be >= 1");
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    SubqueryInJoinCondition.check(&ctx)
}

#[test]
fn subquery_after_a_comparison_one_violation() {
    let sql = "SELECT o.id, c.name FROM orders AS o JOIN customers AS c\nON c.id = (SELECT MAX(customer_id) FROM archived_orders);";
    let diags = check_in("postgres", sql);
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 12));
}

#[test]
fn subquery_anywhere_in_the_condition_one_violation() {
    for condition in [
        "a.id = COALESCE(b.id, (SELECT MAX(id) FROM c), 0)",
        "a.id = b.id AND (b.x > 1 OR a.id IN (SELECT id FROM c))",
        "a.window = b.window AND a.id = (SELECT MAX(id) FROM c)",
        "a.id = b.id AND EXISTS (WITH d AS (SELECT 1 AS x) SELECT 1 FROM d)",
        "a.id = b.id AND a.x > (SELECT MIN(x) FROM c WHERE c.y IN (SELECT y FROM d))",
    ] {
        let sql = format!("SELECT a.id FROM a LEFT JOIN b ON {condition} WHERE a.id > 1");
        assert_eq!(check(&sql).len(), 1, "{sql}");
    }
}

#[test]
fn join_inside_any_query_one_violation() {
    let join = "SELECT a.id FROM a JOIN b ON a.id IN (SELECT id FROM c)";
    for sql in [
        format!("WITH x AS ({join}) SELECT * FROM x"),
        format!("SELECT id FROM t WHERE id IN ({join})"),
        format!("INSERT INTO t {join}"),
        format!("CREATE TABLE t AS {join}"),
        format!("SELECT * FROM x JOIN ({join}) y ON x.id = y.id"),
    ] {
        assert_eq!(check(&sql).len(), 1, "{sql}");
    }
}

#[test]
fn subquery_next_to_a_join_condition_no_violation() {
    for sql in [
        "SELECT a.id FROM a JOIN b ON a.id = b.id /* (SELECT 1) */ AND b.name = '(SELECT x)'",
        "SELECT a.id FROM a JOIN b ON a.id = b.id JOIN (SELECT 1 AS id) c ON c.id = a.id",
        "SELECT a.id FROM a JOIN b ON a.id = b.id, (SELECT 1 AS id) c",
        "SELECT a.id FROM a JOIN b USING (id) WHERE a.id = (SELECT 1)",
        "SELECT a.id FROM a JOIN b ON a.id = b.id UNION ALL (SELECT 1)",
        "SELECT a.id FROM a JOIN b ON a.id = b.id CROSS APPLY (SELECT 1 AS x) c",
        "SELECT DISTINCT ON (a.id) (SELECT 1) FROM a JOIN b ON a.id = b.id",
        "INSERT INTO t SELECT a.id FROM a JOIN b ON a.id = b.id ON CONFLICT (id) DO UPDATE SET x = (SELECT 1)",
    ] {
        assert!(check_in("postgres", sql).is_empty(), "{sql}");
    }
}
