use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::having_without_group_by::HavingWithoutGroupBy;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    HavingWithoutGroupBy.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        HavingWithoutGroupBy.name(),
        "Ambiguous/HavingWithoutGroupBy"
    );
}

#[test]
fn having_without_group_by_one_violation() {
    let diags = check("SELECT COUNT(*) FROM t HAVING a > 5");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Ambiguous/HavingWithoutGroupBy");
}

#[test]
fn having_with_group_by_no_violation() {
    let diags = check("SELECT col, COUNT(*) FROM t GROUP BY col HAVING COUNT(*) > 5");
    assert!(diags.is_empty());
}

#[test]
fn where_no_having_no_violation() {
    let diags = check("SELECT col FROM t WHERE col > 5");
    assert!(diags.is_empty());
}

#[test]
fn group_by_without_having_no_violation() {
    let diags = check("SELECT col, COUNT(*) FROM t GROUP BY col");
    assert!(diags.is_empty());
}

#[test]
fn multiple_statements_only_offender_flagged() {
    // First stmt is fine, second has HAVING without GROUP BY
    let sql =
        "SELECT col FROM t GROUP BY col HAVING COUNT(*) > 1; SELECT COUNT(*) FROM u HAVING a > 5";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn subquery_having_without_group_by_detected() {
    let sql = "SELECT id FROM (SELECT COUNT(*) cnt FROM t HAVING a > 5) sub";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn parse_error_returns_no_violations() {
    let sql = "SELECTT INVALID GARBAGE @@##";
    let ctx = FileContext::from_source(sql, "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = HavingWithoutGroupBy.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn trivial_having_without_group_by_one_violation() {
    let diags = check("SELECT 1 FROM t HAVING 1=1");
    assert_eq!(diags.len(), 1);
}

#[test]
fn group_by_multiple_columns_with_having_no_violation() {
    let diags = check("SELECT a, b, COUNT(*) FROM t GROUP BY a, b HAVING COUNT(*) > 2");
    assert!(diags.is_empty());
}

#[test]
fn correct_message_text() {
    let diags = check("SELECT COUNT(*) FROM t HAVING a > 5");
    assert_eq!(
        diags[0].message,
        "HAVING without GROUP BY; did you mean WHERE?"
    );
}

#[test]
fn having_position_points_to_having_keyword() {
    // "SELECT COUNT(*) FROM t HAVING a > 5"
    //  col 1                    col 24 ^
    let diags = check("SELECT COUNT(*) FROM t HAVING a > 5");
    assert_eq!(diags.len(), 1);
    // Line 1, col must point to the HAVING keyword
    assert_eq!(diags[0].line, 1);
    // "HAVING" starts at byte offset 23 (0-indexed), so col = 24
    assert_eq!(diags[0].col, 24);
}

#[test]
fn having_without_group_by_multiline() {
    let sql = "SELECT COUNT(*)\nFROM t\nHAVING a > 5";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].line, 3);
    assert_eq!(diags[0].col, 1);
}

#[test]
fn two_stmts_both_having_without_group_by_two_violations() {
    let sql = "SELECT COUNT(*) FROM t HAVING a > 1; SELECT SUM(x) FROM u HAVING x > 10";
    let diags = check(sql);
    assert_eq!(diags.len(), 2);
}

#[test]
fn views_new_tables_and_inserts_are_checked() {
    let query = "SELECT a FROM t HAVING a > 5";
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
    let diags = check("SELECT a FROM t GROUP BY a HAVING a > 5;\nSELECT a FROM t HAVING a > 5");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 17));
}

#[test]
fn a_filter_on_an_aggregate_is_fine() {
    // WHERE could not do this.
    let queries = [
        "SELECT COUNT(*) AS n FROM orders HAVING COUNT(*) > 0",
        "SELECT SUM(a) AS total FROM t HAVING total > 10",
        "SELECT 1 AS x FROM t HAVING NOT (ROUND(AVG(a), 2) BETWEEN 1 AND 2)",
        "SELECT 1 AS x FROM t HAVING a > 1 AND STRING_AGG(b, ',') <> ''",
    ];
    for sql in queries {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_filter_without_an_aggregate_is_reported() {
    let queries = [
        "SELECT a FROM t HAVING UPPER(a) = 'X'",
        "SELECT a AS b, MAX(c) AS d FROM t HAVING b > 1",
    ];
    for sql in queries {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}
