use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::integer_division::IntegerDivision;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    IntegerDivision.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(IntegerDivision.name(), "Ambiguous/IntegerDivision");
}

#[test]
fn integer_literal_division_one_violation() {
    let diags = check("SELECT 1/2 FROM t");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/IntegerDivision");
}

#[test]
fn float_left_no_violation() {
    // 1.0 / 2 — left side has decimal point, not integer literal
    let diags = check("SELECT 1.0/2 FROM t");
    assert!(diags.is_empty());
}

#[test]
fn float_right_no_violation() {
    // 1 / 2.0 — right side has decimal point, not integer literal
    let diags = check("SELECT 1/2.0 FROM t");
    assert!(diags.is_empty());
}

#[test]
fn five_divided_by_three_one_violation() {
    let diags = check("SELECT 5/3 FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn column_refs_no_violation() {
    let diags = check("SELECT a/b FROM t");
    assert!(diags.is_empty());
}

#[test]
fn column_and_integer_no_violation() {
    // Only flag when BOTH sides are integer literals
    let diags = check("SELECT a/2 FROM t");
    assert!(diags.is_empty());
}

#[test]
fn cast_expression_no_violation() {
    let diags = check("SELECT CAST(1 AS FLOAT)/2 FROM t");
    assert!(diags.is_empty());
}

#[test]
fn integer_division_in_where_one_violation() {
    let diags = check("SELECT * FROM t WHERE 1/2 > 0");
    assert_eq!(diags.len(), 1);
}

#[test]
fn integer_division_in_cte_one_violation() {
    let sql = "WITH cte AS (SELECT 5/3 AS ratio FROM t) SELECT * FROM cte";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn integer_division_in_subquery_one_violation() {
    let sql = "SELECT * FROM (SELECT 1/2 AS half FROM t) sub";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn parse_error_returns_no_violations() {
    let ctx = FileContext::from_source("SELECTT INVALID GARBAGE @@##", "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = IntegerDivision.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn ten_divided_by_five_one_violation() {
    let diags = check("SELECT 10/5 FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn message_contains_values() {
    let diags = check("SELECT 1/2 FROM t");
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0].message.contains("1") && diags[0].message.contains("2"),
        "Expected message to contain the values 1 and 2, got: {}",
        diags[0].message
    );
}

#[test]
fn multiple_divisions_multiple_violations() {
    let diags = check("SELECT 1/2, 3/4 FROM t");
    assert_eq!(diags.len(), 2);
}

#[test]
fn views_new_tables_and_inserts_are_checked() {
    let query = "SELECT 1 / 4 AS x FROM t";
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
    let diags = check("SELECT '1 / 4' AS x FROM t;\nSELECT 1 / 4 AS x FROM t");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 10));
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    IntegerDivision.check(&ctx)
}

#[test]
fn a_dialect_that_divides_exactly_is_fine() {
    for dialect in ["bigquery", "snowflake", "duckdb", "mysql"] {
        assert!(
            check_in(dialect, "SELECT 1 / 4 AS q FROM t").is_empty(),
            "{dialect}"
        );
    }
    assert_eq!(check_in("postgres", "SELECT 1 / 4 AS q FROM t").len(), 1);
    assert_eq!(check_in("ansi", "SELECT 1 / 4 AS q FROM t").len(), 1);
}

#[test]
fn every_division_is_found_at_its_own_place() {
    let diags = check("SELECT ROUND(1 / 3, 2) AS a, x / 2 AS b, (1 / 3) AS c,\n  SUM(y) OVER (ORDER BY z ROWS BETWEEN 1 PRECEDING AND CURRENT ROW) / 2 + 1 / 3 AS d,\n  y::NUMERIC(4, 2) / 5 - 1 / 3 AS e FROM t");
    let places: Vec<_> = diags.iter().map(|d| (d.line, d.col)).collect();
    assert_eq!(places, [(1, 16), (1, 45), (2, 77), (3, 28)]);
}
