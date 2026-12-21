use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::substring_function::SubstringFunction;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    SubstringFunction.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(SubstringFunction.name(), "Ambiguous/SubstringFunction");
}

#[test]
fn substr_violation() {
    let diags = check("SELECT SUBSTR(col, 1, 3) FROM t");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/SubstringFunction");
}

#[test]
fn mid_violation() {
    let diags = check("SELECT MID(col, 1, 3) FROM t");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/SubstringFunction");
}

#[test]
fn substring_no_violation() {
    let diags = check("SELECT SUBSTRING(col, 1, 3) FROM t");
    assert!(diags.is_empty());
}

#[test]
fn substr_case_insensitive() {
    let diags = check("SELECT substr(col, 1, 3) FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn mid_case_insensitive() {
    let diags = check("SELECT mid(col, 1, 3) FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn substr_in_where_violation() {
    let diags = check("SELECT * FROM t WHERE SUBSTR(name, 1, 2) = 'AB'");
    assert_eq!(diags.len(), 1);
}

#[test]
fn mid_in_cte_violation() {
    let diags = check("WITH c AS (SELECT MID(name, 1, 3) AS short FROM t) SELECT * FROM c");
    assert_eq!(diags.len(), 1);
}

#[test]
fn multiple_substr_multiple_violations() {
    let diags = check("SELECT SUBSTR(a, 1, 2), SUBSTR(b, 3, 4) FROM t");
    assert_eq!(diags.len(), 2);
}

#[test]
fn substr_message_content() {
    let diags = check("SELECT SUBSTR(col, 1, 3) FROM t");
    assert!(!diags.is_empty());
    let msg = &diags[0].message;
    let upper = msg.to_uppercase();
    assert!(
        upper.contains("SUBSTRING"),
        "message should mention SUBSTRING, got: {msg}"
    );
}

#[test]
fn mid_message_content() {
    let diags = check("SELECT MID(col, 1, 3) FROM t");
    assert!(!diags.is_empty());
    let msg = &diags[0].message;
    let upper = msg.to_uppercase();
    assert!(
        upper.contains("MYSQL"),
        "message should mention MySQL, got: {msg}"
    );
}

#[test]
fn parse_error_no_violations() {
    let diags = check("SELECT FROM FROM FROM");
    assert!(diags.is_empty());
}

#[test]
fn line_col_nonzero() {
    let diags = check("SELECT SUBSTR(col, 1, 3) FROM t");
    assert!(!diags.is_empty());
    assert!(diags[0].line >= 1);
    assert!(diags[0].col >= 1);
}

#[test]
fn substr_and_mid_two_violations() {
    let diags = check("SELECT SUBSTR(a, 1, 2), MID(b, 3, 4) FROM t");
    assert_eq!(diags.len(), 2);
}

#[test]
fn views_new_tables_and_inserts_are_checked() {
    let query = "SELECT SUBSTR(a, 1) AS x FROM t";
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
    let diags = check("SELECT a AS substr FROM t;\nSELECT SUBSTR(a, 1) AS x FROM t");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 8));
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    SubstringFunction.check(&ctx)
}

#[test]
fn a_function_the_dialect_has_is_fine() {
    for dialect in ["bigquery", "duckdb", "mysql", "postgres", "snowflake"] {
        assert!(
            check_in(dialect, "SELECT SUBSTR(name, 1, 3) AS s FROM t").is_empty(),
            "{dialect}"
        );
    }
    assert!(check_in("mysql", "SELECT MID(name, 1, 3) AS s FROM t").is_empty());
    assert_eq!(
        check_in("ansi", "SELECT SUBSTR(name, 1, 3) AS s FROM t").len(),
        1
    );
    assert_eq!(
        check_in("postgres", "SELECT MID(name, 1, 3) AS s FROM t").len(),
        1
    );
}

#[test]
fn a_space_before_the_bracket_is_allowed() {
    let diags = check("SELECT SUBSTRING(a, 1) AS x,\n SUBSTR (a, 1) AS y FROM t");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 2));
}
