use sqrust_core::{FileContext, Rule};
use sqrust_rules::structure::wildcard_in_union::WildcardInUnion;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    WildcardInUnion.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(WildcardInUnion.name(), "Structure/WildcardInUnion");
}

#[test]
fn parse_error_returns_no_violations() {
    assert!(check("SELECT FROM FROM WHERE").is_empty());
}

#[test]
fn no_union_no_violation() {
    assert!(check("SELECT * FROM t").is_empty());
}

#[test]
fn union_explicit_columns_no_violation() {
    assert!(check("SELECT id, name FROM t UNION ALL SELECT id, name FROM u").is_empty());
}

#[test]
fn wildcard_in_first_union_branch_flagged() {
    let d = check("SELECT * FROM t UNION ALL SELECT id, name FROM u");
    assert_eq!(d.len(), 1);
}

#[test]
fn wildcard_in_second_union_branch_flagged() {
    let d = check("SELECT id, name FROM t UNION ALL SELECT * FROM u");
    assert_eq!(d.len(), 1);
}

#[test]
fn wildcard_in_both_union_branches_flagged() {
    let d = check("SELECT * FROM t UNION ALL SELECT * FROM u");
    assert_eq!(d.len(), 2);
}

#[test]
fn intersect_with_wildcard_flagged() {
    let d = check("SELECT * FROM t INTERSECT SELECT id FROM u");
    assert_eq!(d.len(), 1);
}

#[test]
fn except_with_wildcard_flagged() {
    let d = check("SELECT * FROM t EXCEPT SELECT id FROM u");
    assert_eq!(d.len(), 1);
}

#[test]
fn message_mentions_wildcard_or_union() {
    let d = check("SELECT * FROM t UNION ALL SELECT id FROM u");
    assert_eq!(d.len(), 1);
    let msg = d[0].message.to_lowercase();
    assert!(
        msg.contains("wildcard")
            || msg.contains("*")
            || msg.contains("union")
            || msg.contains("select *"),
        "expected message to mention wildcard or union, got: {}",
        d[0].message
    );
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT * FROM t UNION ALL SELECT id FROM u");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].rule, "Structure/WildcardInUnion");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT * FROM t UNION ALL SELECT id FROM u");
    assert_eq!(d.len(), 1);
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn qualified_wildcard_in_union_flagged() {
    // t.* is also a wildcard
    let d = check("SELECT t.* FROM t UNION ALL SELECT id FROM u");
    assert_eq!(d.len(), 1);
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    WildcardInUnion.check(&ctx)
}

#[test]
fn wildcard_in_the_third_branch_flagged_at_its_position() {
    let sql = "SELECT id FROM a UNION ALL SELECT id FROM b UNION ALL SELECT * FROM c;";
    let diags = check_in("postgres", sql);
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (1, 62));
}

#[test]
fn every_branch_has_its_own_position() {
    let sql =
        "SELECT '*' AS text, 2 * 3 FROM a UNION ALL SELECT b.* FROM b\nUNION ALL (SELECT * FROM c)";
    let positions: Vec<_> = check(sql).iter().map(|d| (d.line, d.col)).collect();
    assert_eq!(positions, [(1, 53), (2, 19)]);
}
