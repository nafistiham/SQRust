use sqrust_core::{FileContext, Rule};
use sqrust_rules::layout::arithmetic_operator_padding::ArithmeticOperatorPadding;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    ArithmeticOperatorPadding.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        ArithmeticOperatorPadding.name(),
        "Layout/ArithmeticOperatorPadding"
    );
}

#[test]
fn spaced_plus_no_violation() {
    assert!(check("SELECT a + b FROM t").is_empty());
}

#[test]
fn spaced_minus_no_violation() {
    assert!(check("SELECT a - b FROM t").is_empty());
}

#[test]
fn select_star_no_violation() {
    assert!(check("SELECT * FROM t").is_empty());
}

#[test]
fn count_star_no_violation() {
    assert!(check("SELECT COUNT(*) FROM t").is_empty());
}

#[test]
fn unspaced_plus_flagged() {
    let d = check("SELECT a+b FROM t");
    assert_eq!(d.len(), 1);
}

#[test]
fn unspaced_minus_flagged() {
    let d = check("SELECT a-b FROM t");
    assert_eq!(d.len(), 1);
}

#[test]
fn unspaced_multiply_flagged() {
    let d = check("SELECT price*1.1 FROM t");
    assert_eq!(d.len(), 1);
}

#[test]
fn unspaced_divide_flagged() {
    let d = check("SELECT total/count FROM t");
    assert_eq!(d.len(), 1);
}

#[test]
fn unspaced_modulo_flagged() {
    let d = check("SELECT id%2 FROM t");
    assert_eq!(d.len(), 1);
}

#[test]
fn operator_in_string_not_flagged() {
    assert!(check("SELECT 'a+b' FROM t").is_empty());
}

#[test]
fn line_comment_operator_not_flagged() {
    assert!(check("SELECT id FROM t -- a+b\nWHERE id > 1").is_empty());
}

#[test]
fn message_mentions_space_or_padding() {
    let d = check("SELECT a+b FROM t");
    assert_eq!(d.len(), 1);
    let msg = d[0].message.to_lowercase();
    assert!(
        msg.contains("space") || msg.contains("pad") || msg.contains("operator"),
        "expected message to mention space/padding/operator, got: {}",
        d[0].message
    );
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT a+b FROM t");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].rule, "Layout/ArithmeticOperatorPadding");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT a+b FROM t");
    assert_eq!(d.len(), 1);
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn json_operators_and_negative_numbers_no_violation() {
    let sql = "SELECT\n  payload->>'id' AS event_id,\n  price * -1 AS refund\nFROM events\nWHERE delta BETWEEN -5 AND 5;\n";
    assert!(check(sql).is_empty());
}

#[test]
fn sign_after_a_keyword_or_operator_no_violation() {
    for sql in [
        "SELECT -1, +2",
        "SELECT CASE WHEN a THEN -1 ELSE -b END",
        "SELECT a FROM t WHERE a IN (-1, -2) AND -a > -3 OR -b < 0",
        "SELECT a / -2, a + -2, a || -2, x[-1]",
        "SELECT a FROM t LIMIT -1",
        "SELECT 1e-5, 1.5E+3",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn longer_operators_no_violation() {
    for sql in [
        "SELECT a->'b', a #- '{b}', a <-> b, a ~* 'b'",
        "SELECT f(a => -1), b -> 1",
        "SELECT a // b, a ** b",
        "SELECT t.*, u.* FROM t",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn subtraction_after_an_operand_is_flagged() {
    for sql in [
        "SELECT (a)-1",
        "SELECT x[1]-1",
        "SELECT CASE WHEN a THEN b END-1",
        "SELECT \"a\"-1",
        "SELECT a -1",
        "SELECT a*-1",
    ] {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}

fn count(sql: &str, dialect: &str) -> usize {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    ArithmeticOperatorPadding.check(&ctx).len()
}

#[test]
fn dash_in_a_bigquery_project_no_violation() {
    let sql = "SELECT a\nFROM my-project.ds.t\nJOIN other-big-project.ds.u ON a = b\n";
    assert_eq!(count(sql, "bigquery"), 0);
    assert_eq!(count("SELECT a-b FROM my-project.ds.f(c-d)", "bigquery"), 2);
    assert_eq!(
        count("SELECT a FROM t WHERE a IS DISTINCT FROM b-c", "bigquery"),
        1
    );
}

#[test]
fn slash_in_a_snowflake_stage_no_violation() {
    let sql = "COPY INTO t FROM @db.stage/2024-01/x\nFILE_FORMAT = (TYPE = CSV);\n";
    assert_eq!(count(sql, "snowflake"), 0);
    assert_eq!(
        count("SELECT $1/2 FROM @stage/path/ WHERE a/b > 1", "snowflake"),
        2
    );
    // In MySQL `@` starts a variable.
    assert_eq!(count("SELECT @a/2", "mysql"), 1);
}
