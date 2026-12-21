use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::regexp_function::RegexpFunction;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    RegexpFunction.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(RegexpFunction.name(), "Ambiguous/RegexpFunction");
}

#[test]
fn regexp_like_violation() {
    let diags = check("SELECT * FROM t WHERE REGEXP_LIKE(col, 'pattern')");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/RegexpFunction");
}

#[test]
fn regexp_contains_violation() {
    let diags = check("SELECT * FROM t WHERE REGEXP_CONTAINS(col, r'pattern')");
    assert_eq!(diags.len(), 1);
}

#[test]
fn regexp_match_violation() {
    let diags = check("SELECT REGEXP_MATCH(col, 'pat') FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn regexp_substr_violation() {
    let diags = check("SELECT REGEXP_SUBSTR(col, 'pat') FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn rlike_violation() {
    let diags = check("SELECT * FROM t WHERE col RLIKE 'pattern'");
    assert_eq!(diags.len(), 1);
}

#[test]
fn like_no_violation() {
    let diags = check("SELECT * FROM t WHERE col LIKE '%pattern%'");
    assert!(diags.is_empty());
}

#[test]
fn regexp_like_case_insensitive() {
    let diags = check("SELECT * FROM t WHERE regexp_like(col, 'p')");
    assert_eq!(diags.len(), 1);
}

#[test]
fn multiple_regexp_functions_multiple_violations() {
    let sql = "SELECT REGEXP_MATCH(a, 'p'), REGEXP_SUBSTR(b, 'q') FROM t WHERE REGEXP_LIKE(c, 'r')";
    let diags = check(sql);
    assert_eq!(diags.len(), 3);
}

#[test]
fn regexp_in_string_no_violation() {
    let diags = check("SELECT 'REGEXP_LIKE example' FROM t");
    assert!(diags.is_empty());
}

#[test]
fn regexp_in_comment_no_violation() {
    let diags = check("-- REGEXP_LIKE\nSELECT 1");
    assert!(diags.is_empty());
}

#[test]
fn message_content() {
    let diags = check("SELECT * FROM t WHERE REGEXP_LIKE(col, 'p')");
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0].message.contains("dialect"),
        "Expected message to mention 'dialect', got: {}",
        diags[0].message
    );
}

#[test]
fn line_col_nonzero() {
    let diags = check("SELECT * FROM t WHERE REGEXP_LIKE(col, 'p')");
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1);
    assert!(diags[0].col >= 1);
}

#[test]
fn regexp_count_violation() {
    let diags = check("SELECT REGEXP_COUNT(col, 'p') FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn regexp_extract_violation() {
    let diags = check("SELECT REGEXP_EXTRACT(col, 'p') FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn regexp_matches_violation() {
    let diags = check("SELECT REGEXP_MATCHES(col, 'p') FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn regexp_instr_violation() {
    let diags = check("SELECT REGEXP_INSTR(col, 'p') FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn regexp_split_to_array_violation() {
    let diags = check("SELECT REGEXP_SPLIT_TO_ARRAY(col, ',') FROM t");
    assert_eq!(diags.len(), 1);
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    RegexpFunction.check(&ctx)
}

#[test]
fn a_function_the_dialect_has_is_fine() {
    for dialect in ["mysql", "postgres", "snowflake"] {
        assert!(
            check_in(dialect, "SELECT a FROM t WHERE REGEXP_LIKE(code, 'x')").is_empty(),
            "{dialect}"
        );
    }
    assert!(check_in(
        "bigquery",
        "SELECT REGEXP_EXTRACT(a, r'x') AS b FROM t WHERE REGEXP_CONTAINS(a, r'x')"
    )
    .is_empty());
    for dialect in ["bigquery", "duckdb", "mysql", "postgres", "snowflake"] {
        assert!(
            check_in(dialect, "SELECT REGEXP_REPLACE(a, 'x', 'y') AS b FROM t").is_empty(),
            "{dialect}"
        );
    }
    for dialect in ["mysql", "snowflake"] {
        assert!(
            check_in(dialect, "SELECT a FROM t WHERE a RLIKE 'x'").is_empty(),
            "{dialect}"
        );
    }
    assert_eq!(
        check_in("bigquery", "SELECT a FROM t WHERE REGEXP_LIKE(code, 'x')").len(),
        1
    );
    assert_eq!(
        check_in("postgres", "SELECT a FROM t WHERE a RLIKE 'x'").len(),
        1
    );
}
