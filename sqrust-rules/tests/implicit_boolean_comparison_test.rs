use sqrust_core::{FileContext, Rule};
use sqrust_rules::ambiguous::implicit_boolean_comparison::ImplicitBooleanComparison;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    ImplicitBooleanComparison.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        ImplicitBooleanComparison.name(),
        "Ambiguous/ImplicitBooleanComparison"
    );
}

#[test]
fn eq_true_uppercase_flagged() {
    let d = check("SELECT * FROM t WHERE active = TRUE");
    assert_eq!(d.len(), 1);
}

#[test]
fn eq_false_uppercase_flagged() {
    let d = check("SELECT * FROM t WHERE active = FALSE");
    assert_eq!(d.len(), 1);
}

#[test]
fn eq_true_lowercase_flagged() {
    let d = check("SELECT * FROM t WHERE active = true");
    assert_eq!(d.len(), 1);
}

#[test]
fn eq_false_lowercase_flagged() {
    let d = check("SELECT * FROM t WHERE active = false");
    assert_eq!(d.len(), 1);
}

#[test]
fn eq_true_mixedcase_flagged() {
    let d = check("SELECT * FROM t WHERE active = True");
    assert_eq!(d.len(), 1);
}

#[test]
fn neq_true_flagged() {
    let d = check("SELECT * FROM t WHERE active != TRUE");
    assert_eq!(d.len(), 1);
}

#[test]
fn neq_false_flagged() {
    let d = check("SELECT * FROM t WHERE active != FALSE");
    assert_eq!(d.len(), 1);
}

#[test]
fn diamond_neq_true_flagged() {
    let d = check("SELECT * FROM t WHERE active <> TRUE");
    assert_eq!(d.len(), 1);
}

#[test]
fn diamond_neq_false_flagged() {
    let d = check("SELECT * FROM t WHERE active <> FALSE");
    assert_eq!(d.len(), 1);
}

#[test]
fn no_spaces_eq_true_flagged() {
    let d = check("SELECT * FROM t WHERE active=TRUE");
    assert_eq!(d.len(), 1);
}

#[test]
fn is_true_not_flagged() {
    // IS TRUE is the recommended form — should not be flagged
    assert!(check("SELECT * FROM t WHERE active IS TRUE").is_empty());
}

#[test]
fn boolean_in_string_not_flagged() {
    assert!(check("SELECT * FROM t WHERE name = '= TRUE'").is_empty());
}

#[test]
fn boolean_in_comment_not_flagged() {
    assert!(check("SELECT * FROM t -- WHERE active = TRUE\nWHERE id > 0").is_empty());
}

#[test]
fn two_violations_flagged() {
    let d = check("SELECT * FROM t WHERE a = TRUE AND b = FALSE");
    assert_eq!(d.len(), 2);
}

#[test]
fn message_mentions_redundant_or_dialect() {
    let d = check("SELECT * FROM t WHERE active = TRUE");
    assert_eq!(d.len(), 1);
    let msg = d[0].message.to_lowercase();
    assert!(
        msg.contains("redundant")
            || msg.contains("dialect")
            || msg.contains("true")
            || msg.contains("false"),
        "expected message to mention redundant/dialect/true/false, got: {}",
        d[0].message
    );
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT * FROM t WHERE active = TRUE");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].rule, "Ambiguous/ImplicitBooleanComparison");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT * FROM t WHERE active = TRUE");
    assert_eq!(d.len(), 1);
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn an_assignment_or_option_is_not_a_comparison() {
    let queries = [
        "UPDATE users SET is_active = TRUE, discount = 0.15 WHERE id = 7",
        "CREATE TABLE d.t (a INT64) OPTIONS (require_partition_filter = TRUE, ratio = 0.5)",
        "INSERT INTO t (a) VALUES (1) ON CONFLICT (a) DO UPDATE SET b = TRUE, c = 0.5",
        "CREATE TABLE t (a INT) WITH (autovacuum_enabled = false, fillfactor = 0.9)",
        "COPY INTO t FROM @s FILE_FORMAT = (TYPE = CSV TRIM_SPACE = TRUE RATIO = 0.5) PURGE = TRUE",
        "SELECT a FROM read_csv('a.csv', header = true, ratio = 0.5)",
        "SELECT f(x => TRUE, y => 0.5) FROM t",
        "SET autocommit = FALSE; SET ratio = 0.5",
    ];
    for sql in queries {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_comparison_is_found_in_any_statement() {
    let queries = [
        "UPDATE t SET a = TRUE WHERE b = TRUE",
        "DELETE FROM t WHERE b = TRUE",
        "UPDATE t SET a = CASE WHEN b = TRUE THEN 1 END",
        "SELECT a = TRUE AS b FROM t",
        "SELECT a FROM t JOIN u ON (t.b = FALSE)",
        "SELECT COUNT_IF(a = TRUE) AS n FROM t",
        "SELECT a FROM t WHERE t.update = TRUE AND t.set = 1",
        "SELECT a FROM t WHERE f(1) AND (b OR c == TRUE)",
        "MERGE INTO t USING s ON t.id = s.id WHEN MATCHED AND s.a = TRUE THEN UPDATE SET b = TRUE",
    ];
    for sql in queries {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}
