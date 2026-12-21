use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::implicit_cross_join::ImplicitCrossJoin;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    ImplicitCrossJoin.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(ImplicitCrossJoin.name(), "Ambiguous/ImplicitCrossJoin");
}

#[test]
fn two_comma_tables_one_violation() {
    let diags = check("SELECT * FROM a, b");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/ImplicitCrossJoin");
}

#[test]
fn three_comma_tables_one_violation_per_select() {
    // The plan says: report once per SELECT, not once per extra table.
    let diags = check("SELECT * FROM a, b, c");
    assert_eq!(diags.len(), 1);
}

#[test]
fn inner_join_no_violation() {
    let diags = check("SELECT * FROM a INNER JOIN b ON a.id = b.id");
    assert!(diags.is_empty());
}

#[test]
fn single_table_no_violation() {
    let diags = check("SELECT * FROM a");
    assert!(diags.is_empty());
}

#[test]
fn left_join_no_violation() {
    let diags = check("SELECT * FROM a LEFT JOIN b ON a.id = b.id");
    assert!(diags.is_empty());
}

#[test]
fn explicit_cross_join_no_violation() {
    let diags = check("SELECT * FROM a CROSS JOIN b");
    assert!(diags.is_empty());
}

#[test]
fn subquery_with_implicit_cross_join_one_violation() {
    let diags = check("SELECT * FROM (SELECT * FROM a, b) sub");
    assert_eq!(diags.len(), 1);
}

#[test]
fn comma_tables_with_where_one_violation() {
    let diags = check("SELECT * FROM a, b WHERE a.id = b.id");
    assert_eq!(diags.len(), 1);
}

#[test]
fn cte_with_implicit_cross_join_detected() {
    let sql = "WITH cte AS (SELECT * FROM a, b) SELECT * FROM cte";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn message_format_is_correct() {
    let diags = check("SELECT * FROM a, b");
    assert_eq!(
        diags[0].message,
        "Implicit cross join from comma-separated tables; use explicit JOIN syntax"
    );
}

#[test]
fn parse_error_returns_empty() {
    let ctx = FileContext::from_source("SELECTT INVALID GARBAGE @@##", "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = ImplicitCrossJoin.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn union_first_select_with_comma_tables_one_violation() {
    let diags = check("SELECT * FROM a, b UNION SELECT * FROM c");
    assert_eq!(diags.len(), 1);
}

#[test]
fn union_both_selects_with_comma_tables_two_violations() {
    let diags = check("SELECT * FROM a, b UNION SELECT * FROM c, d");
    assert_eq!(diags.len(), 2);
}

#[test]
fn views_new_tables_and_inserts_are_checked() {
    let query = "SELECT a FROM t, u";
    for start in [
        "",
        "CREATE VIEW v AS ",
        "CREATE TABLE v AS ",
        "INSERT INTO v ",
    ] {
        assert_eq!(check(&format!("{start}{query}")).len(), 1, "{start}");
    }
}

#[test]
fn position_is_that_of_the_offending_part() {
    let diags = check("SELECT a FROM t;\nSELECT a FROM t, u");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 10));
}

#[test]
fn a_relation_made_from_each_row_is_fine() {
    let queries = [
        "SELECT o.id, i.sku FROM orders AS o, UNNEST(o.items) AS i",
        "SELECT f.value FROM t, LATERAL FLATTEN(input => t.items) AS f",
        "SELECT s.n FROM t, LATERAL (SELECT t.n + 1 AS n) AS s",
        "SELECT o.id, i.sku FROM orders AS o, o.items AS i",
        "SELECT g.n FROM t, generate_series(1, t.n) AS g",
    ];
    for sql in queries {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_table_after_unnest_is_still_a_cross_join() {
    let queries = [
        "SELECT a FROM t, UNNEST(t.b) AS b, u",
        "SELECT a FROM t, sales.sales",
    ];
    for sql in queries {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}
