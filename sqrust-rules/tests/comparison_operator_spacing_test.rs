use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::layout::comparison_operator_spacing::ComparisonOperatorSpacing;

fn ctx(src: &str) -> FileContext {
    FileContext::from_source(src, "test.sql")
}

fn check(src: &str) -> Vec<sqrust_core::Diagnostic> {
    ComparisonOperatorSpacing.check(&ctx(src))
}

// ── Rule metadata ─────────────────────────────────────────────────────────────

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        ComparisonOperatorSpacing.name(),
        "Layout/ComparisonOperatorSpacing"
    );
}

// ── No violation cases ────────────────────────────────────────────────────────

#[test]
fn spaced_less_than_no_violation() {
    let diags = check("WHERE a < b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn spaced_greater_than_no_violation() {
    let diags = check("WHERE a > b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn spaced_not_equal_no_violation() {
    let diags = check("WHERE a <> b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn spaced_lte_no_violation() {
    let diags = check("WHERE a <= b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn spaced_gte_no_violation() {
    let diags = check("WHERE a >= b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn spaced_not_equal_bang_no_violation() {
    let diags = check("WHERE a != b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn in_string_not_flagged() {
    // '<' inside string literal must not be flagged
    let diags = check("WHERE note = 'a<b'");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

#[test]
fn in_comment_not_flagged() {
    // '<' inside line comment must not be flagged
    let diags = check("-- a<b");
    assert!(
        diags.is_empty(),
        "expected 0 violations, got {}",
        diags.len()
    );
}

// ── Violation cases ───────────────────────────────────────────────────────────

#[test]
fn no_space_before_lt_flagged() {
    let diags = check("WHERE a<b");
    assert_eq!(
        diags.len(),
        1,
        "expected 1 violation for 'a<b', got {}",
        diags.len()
    );
}

#[test]
fn no_space_after_lt_flagged() {
    let diags = check("WHERE a <b");
    assert_eq!(
        diags.len(),
        1,
        "expected 1 violation for 'a <b', got {}",
        diags.len()
    );
}

#[test]
fn no_space_gt_flagged() {
    let diags = check("WHERE a>b");
    assert_eq!(
        diags.len(),
        1,
        "expected 1 violation for 'a>b', got {}",
        diags.len()
    );
}

#[test]
fn no_space_ne_flagged() {
    let diags = check("WHERE a<>b");
    assert_eq!(
        diags.len(),
        1,
        "expected 1 violation for 'a<>b', got {}",
        diags.len()
    );
}

#[test]
fn no_space_lte_flagged() {
    let diags = check("WHERE a<=b");
    assert_eq!(
        diags.len(),
        1,
        "expected 1 violation for 'a<=b', got {}",
        diags.len()
    );
}

// ── Message & position ────────────────────────────────────────────────────────

#[test]
fn message_contains_operator() {
    let diags = check("WHERE a<b");
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0].message.contains('<'),
        "message should contain the operator '<', got: {}",
        diags[0].message
    );
}

#[test]
fn line_nonzero() {
    let diags = check("WHERE a<b");
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0].line >= 1,
        "line must be >= 1, got {}",
        diags[0].line
    );
}

#[test]
fn col_nonzero() {
    let diags = check("WHERE a<b");
    assert_eq!(diags.len(), 1);
    assert!(diags[0].col >= 1, "col must be >= 1, got {}", diags[0].col);
}

#[test]
fn type_parameters_no_violation() {
    for sql in [
        "CREATE TABLE ds.t (\n  tags ARRAY<STRING>,\n  addr STRUCT<city STRING, zip STRING>\n);\n",
        "SELECT ARRAY<STRUCT<a INT64, b ARRAY<STRING>>>[(1, ['x'])]",
        "SELECT CAST(a AS ARRAY<INT64>), MAP<STRING, INT>()",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn comparison_after_type_parameters_is_still_flagged() {
    let diags = check("SELECT ARRAY_LENGTH(ARRAY<INT64>[1])>0, map<3");
    assert_eq!(diags.len(), 2);
}

#[test]
fn longer_operators_no_violation() {
    for sql in [
        "SELECT tags @> x, tags<@x, a->b, a->>'b', a#>b, a#>>b",
        "SELECT f(a=>1), a<<2, a>>2, a<->b, a&<b, a|>b",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn null_safe_equals_of_mysql_is_a_comparison() {
    let diags = check("SELECT a<=>b, a <=> b");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (1, 9));
}

#[test]
fn quoted_names_no_violation() {
    assert!(check("SELECT a AS \"age>18\", `b<c` FROM t").is_empty());
}

#[test]
fn sign_after_the_operator_does_not_hide_it() {
    let diags = check("WHERE a>=-1");
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("'>='"), "{}", diags[0].message);
}

#[test]
fn operator_at_a_line_start_no_violation() {
    assert!(check("WHERE a\n>= b").is_empty());
}
