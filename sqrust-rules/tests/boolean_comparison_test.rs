use sqrust_core::FileContext;
use sqrust_rules::convention::boolean_comparison::BooleanComparison;
use sqrust_core::Rule;

fn ctx(src: &str) -> FileContext {
    FileContext::from_source(src, "test.sql")
}

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    BooleanComparison.check(&ctx(sql))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(BooleanComparison.name(), "Convention/BooleanComparison");
}

#[test]
fn parse_error_produces_no_violations() {
    let diags = check("SELECT FROM FROM FROM");
    assert!(diags.is_empty());
}

#[test]
fn equals_true_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active = TRUE");
    assert_eq!(diags.len(), 1);
}

#[test]
fn equals_false_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active = FALSE");
    assert_eq!(diags.len(), 1);
}

#[test]
fn equals_integer_is_clean() {
    let diags = check("SELECT * FROM t WHERE col = 1");
    assert!(diags.is_empty());
}

#[test]
fn not_equals_exclamation_true_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active != TRUE");
    assert_eq!(diags.len(), 1);
}

#[test]
fn not_equals_angle_false_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active <> FALSE");
    assert_eq!(diags.len(), 1);
}

#[test]
fn equals_true_in_line_comment_is_ignored() {
    let diags = check("-- WHERE active = TRUE\nSELECT 1");
    assert!(diags.is_empty());
}

#[test]
fn equals_true_in_string_literal_is_ignored() {
    let diags = check("SELECT * FROM t WHERE col = '= TRUE'");
    assert!(diags.is_empty());
}

#[test]
fn equals_true_in_block_comment_is_ignored() {
    let diags = check("/* WHERE active = TRUE */ SELECT 1");
    assert!(diags.is_empty());
}

#[test]
fn lowercase_true_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active = true");
    assert_eq!(diags.len(), 1);
}

#[test]
fn multiple_comparisons_produce_multiple_violations() {
    let diags = check("SELECT * FROM t WHERE a = TRUE AND b = FALSE AND c != TRUE");
    assert_eq!(diags.len(), 3);
}

#[test]
fn message_format_is_correct() {
    let diags = check("SELECT * FROM t WHERE active = TRUE");
    assert_eq!(
        diags[0].message,
        "Explicit comparison with boolean literal; use the expression directly"
    );
}

#[test]
fn not_equals_angle_true_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active <> TRUE");
    assert_eq!(diags.len(), 1);
}

#[test]
fn not_equals_exclamation_false_is_flagged() {
    let diags = check("SELECT * FROM t WHERE active != FALSE");
    assert_eq!(diags.len(), 1);
}

#[test]
fn line_and_col_point_to_operator() {
    let diags = check("SELECT * FROM t WHERE active = TRUE");
    // "active = TRUE" — the '=' is at col 30
    assert_eq!(diags[0].line, 1);
    assert!(diags[0].col > 1);
}

/// Check the way a user of this dialect would.
fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert_eq!(ctx.parse_errors, Vec::<String>::new(), "{sql}");
    BooleanComparison.check(&ctx)
}

#[test]
fn assignments_are_not_comparisons() {
    for sql in [
        "UPDATE users SET active = TRUE WHERE id = 1;",
        "UPDATE users SET n = 1, active = TRUE, u.gone = FALSE WHERE id = 1",
        "INSERT INTO t (id, a) VALUES (1, FALSE) ON CONFLICT (id) DO UPDATE SET a = TRUE",
        "MERGE INTO t USING s ON t.id = s.id WHEN MATCHED THEN UPDATE SET a = TRUE",
        "CREATE TABLE t (a INT) WITH (x = 70, autovacuum_enabled = TRUE)",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
    let sql = "CREATE TABLE d.t (a DATE) PARTITION BY a OPTIONS(require_partition_filter = TRUE)";
    assert!(check_in("bigquery", sql).is_empty());
}

#[test]
fn comparisons_next_to_assignments_are_flagged() {
    // The position of the operator that compares, not of the one that assigns.
    for (sql, col) in [
        ("UPDATE t SET a = 1, b = TRUE WHERE c = TRUE", 38),
        ("UPDATE t SET a = b = TRUE", 20),
        ("UPDATE t SET a = COALESCE(1, b = TRUE), c = TRUE", 32),
        ("UPDATE t SET a = CASE WHEN b = TRUE THEN 1 END", 30),
        ("DELETE FROM t WHERE (a = TRUE)", 24),
        ("SELECT a, b = TRUE FROM t", 13),
        ("SELECT 1 FROM t JOIN u ON (t.a) = TRUE", 33),
        ("CREATE TABLE t (a BOOLEAN CHECK (a = TRUE))", 36),
    ] {
        let found: Vec<_> = check(sql).iter().map(|d| d.col).collect();
        assert_eq!(found, [col], "{sql}");
    }
}

#[test]
fn each_comparison_is_reported_once() {
    assert_eq!(check("SELECT 1 FROM t WHERE a != TRUE").len(), 1);
    assert!(check("SELECT 1 FROM t WHERE a >= TRUE").is_empty());
}
