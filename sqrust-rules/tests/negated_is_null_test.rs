use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::lint::negated_is_null::NegatedIsNull;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    NegatedIsNull.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(NegatedIsNull.name(), "Lint/NegatedIsNull");
}

#[test]
fn not_col_is_null_with_parens_one_violation() {
    let sql = "SELECT * FROM t WHERE NOT (col IS NULL)";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn not_col_is_null_without_parens_one_violation() {
    let sql = "SELECT * FROM t WHERE NOT col IS NULL";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn col_is_not_null_already_correct_no_violation() {
    let sql = "SELECT * FROM t WHERE col IS NOT NULL";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn col_is_null_no_violation() {
    let sql = "SELECT * FROM t WHERE col IS NULL";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn not_qualified_col_is_null_with_parens_one_violation() {
    let sql = "SELECT * FROM t WHERE NOT (t.col IS NULL)";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn not_col_is_not_null_no_violation() {
    let sql = "SELECT * FROM t WHERE NOT (col IS NOT NULL)";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn pattern_in_comment_no_violation() {
    let sql = "SELECT * FROM t -- NOT (col IS NULL)\nWHERE 1=1";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn pattern_in_string_no_violation() {
    let sql = "SELECT * FROM t WHERE col = 'NOT (col IS NULL)'";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn violation_points_to_not_keyword() {
    let sql = "SELECT * FROM t WHERE NOT (col IS NULL)";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    // "NOT" starts at column 23 (1-indexed): "SELECT * FROM t WHERE " is 22 chars
    assert_eq!(diags[0].col, 23);
    assert_eq!(diags[0].line, 1);
}

#[test]
fn message_format_is_correct() {
    let sql = "SELECT * FROM t WHERE NOT col IS NULL";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!(
        diags[0].message,
        "Use IS NOT NULL instead of NOT ... IS NULL"
    );
}

#[test]
fn two_violations_on_different_lines() {
    let sql = "SELECT *\nFROM t\nWHERE NOT (a IS NULL)\n  AND NOT (b IS NULL)";
    let diags = check(sql);
    assert_eq!(diags.len(), 2);
    assert_eq!(diags[0].line, 3);
    assert_eq!(diags[1].line, 4);
}

#[test]
fn not_col_is_null_no_space_before_paren_one_violation() {
    let sql = "SELECT * FROM t WHERE NOT(col IS NULL)";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn not_followed_by_other_expression_no_violation() {
    // NOT with a boolean expression (not IS NULL pattern)
    let sql = "SELECT * FROM t WHERE NOT (col = 1)";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn not_applied_to_more_than_the_null_test_is_left_alone() {
    for sql in [
        "SELECT * FROM t WHERE NOT (a IS NULL OR b = 1)",
        "SELECT * FROM t WHERE NOT (a IS NULL AND b IS NULL)",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
        let ctx = FileContext::from_source(sql, "test.sql");
        assert_eq!(NegatedIsNull.fix(&ctx), None, "{sql}");
    }
}

#[test]
fn fix_replaces_the_closing_parenthesis_too() {
    let ctx = FileContext::from_source(
        "SELECT * FROM t WHERE NOT ( t.a IS NULL ) AND b",
        "test.sql",
    );
    assert_eq!(
        NegatedIsNull.fix(&ctx).as_deref(),
        Some("SELECT * FROM t WHERE t.a IS NOT NULL AND b")
    );
}

#[test]
fn not_after_is_belongs_to_is() {
    let sql = "SELECT * FROM t WHERE a IS NOT NULL IS NULL";
    let ctx = FileContext::from_source(sql, "test.sql");
    assert!(NegatedIsNull.check(&ctx).is_empty());
    assert_eq!(NegatedIsNull.fix(&ctx), None);
}

#[test]
fn an_operator_after_the_test_is_negated_as_well() {
    for sql in [
        "SELECT NOT (a IS NULL) IS NULL FROM t",
        "SELECT NOT (a IS NULL) >= FALSE FROM t",
        "SELECT NOT a IS NULL = b FROM t",
    ] {
        let ctx = FileContext::from_source(sql, "test.sql");
        assert!(NegatedIsNull.check(&ctx).is_empty(), "{sql}");
        assert_eq!(NegatedIsNull.fix(&ctx), None, "{sql}");
    }
    for sql in [
        "SELECT CASE WHEN NOT (a IS NULL) THEN 1 END FROM t",
        "SELECT NOT (a IS NULL) AS x, b FROM t",
        "SELECT a FROM t WHERE NOT (a IS NULL)\nORDER BY a",
        "SELECT a FROM t WHERE NOT a IS NULL::BOOLEAN OR NOT (b IS NULL)",
    ] {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}
