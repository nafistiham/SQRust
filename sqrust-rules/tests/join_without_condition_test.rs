use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::join_without_condition::JoinWithoutCondition;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    JoinWithoutCondition.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        JoinWithoutCondition.name(),
        "Ambiguous/JoinWithoutCondition"
    );
}

#[test]
fn inner_join_no_condition_one_violation() {
    let diags = check("SELECT * FROM t1 INNER JOIN t2");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/JoinWithoutCondition");
}

#[test]
fn inner_join_with_on_no_violation() {
    let diags = check("SELECT * FROM t1 INNER JOIN t2 ON t1.id = t2.id");
    assert!(diags.is_empty());
}

#[test]
fn left_join_with_on_no_violation() {
    let diags = check("SELECT * FROM t1 LEFT JOIN t2 ON t1.id = t2.id");
    assert!(diags.is_empty());
}

#[test]
fn left_join_no_condition_one_violation() {
    let diags = check("SELECT * FROM t1 LEFT JOIN t2");
    assert_eq!(diags.len(), 1);
}

#[test]
fn right_join_no_condition_one_violation() {
    let diags = check("SELECT * FROM t1 RIGHT JOIN t2");
    assert_eq!(diags.len(), 1);
}

#[test]
fn full_join_no_condition_one_violation() {
    let diags = check("SELECT * FROM t1 FULL JOIN t2");
    assert_eq!(diags.len(), 1);
}

#[test]
fn cross_join_no_violation() {
    // CROSS JOIN intentionally has no condition
    let diags = check("SELECT * FROM t1 CROSS JOIN t2");
    assert!(diags.is_empty());
}

#[test]
fn join_using_no_violation() {
    let diags = check("SELECT * FROM t1 JOIN t2 USING (id)");
    assert!(diags.is_empty());
}

#[test]
fn multiple_joins_only_one_without_condition_one_violation() {
    let diags = check("SELECT * FROM t1 JOIN t2 ON t1.id = t2.id LEFT JOIN t3");
    assert_eq!(diags.len(), 1);
}

#[test]
fn subquery_from_with_join_without_condition_detected() {
    // The inner subquery has a JOIN without condition — should be detected
    let sql = "SELECT * FROM (SELECT * FROM t1 INNER JOIN t2) sub";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn parse_error_returns_empty() {
    let ctx = FileContext::from_source("SELECTT INVALID GARBAGE @@##", "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = JoinWithoutCondition.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn message_format_is_correct() {
    let diags = check("SELECT * FROM t1 INNER JOIN t2");
    assert_eq!(diags.len(), 1);
    assert_eq!(
        diags[0].message,
        "JOIN without ON or USING condition; this will produce a cross join"
    );
}

#[test]
fn plain_join_without_condition_one_violation() {
    // bare JOIN (parsed as INNER JOIN by most parsers)
    let diags = check("SELECT * FROM t1 JOIN t2");
    assert_eq!(diags.len(), 1);
}

#[test]
fn views_new_tables_and_inserts_are_checked() {
    let query = "SELECT a FROM t LEFT JOIN u";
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
    let diags = check("SELECT a FROM t JOIN u ON t.id = u.id;\nSELECT a FROM t LEFT JOIN u");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 17));
}

#[test]
fn a_relation_made_from_each_row_is_fine() {
    let queries = [
        "SELECT o.id, i.sku FROM orders AS o LEFT JOIN UNNEST(o.items) AS i",
        "SELECT f.value FROM t LEFT JOIN LATERAL FLATTEN(input => t.items) AS f",
        "SELECT s.n FROM t LEFT JOIN LATERAL (SELECT t.n + 1 AS n) AS s",
        "SELECT o.id, i.sku FROM orders AS o LEFT JOIN o.items AS i",
        "SELECT g.n FROM t LEFT JOIN generate_series(1, t.n) AS g",
    ];
    for sql in queries {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn an_asof_join_has_its_own_condition() {
    assert!(check("SELECT a FROM t ASOF JOIN u MATCH_CONDITION (t.a >= u.a)").is_empty());
}
