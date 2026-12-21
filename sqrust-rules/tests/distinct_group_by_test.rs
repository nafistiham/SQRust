use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::structure::distinct_group_by::DistinctGroupBy;

fn ctx(src: &str) -> FileContext {
    FileContext::from_source(src, "test.sql")
}

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let c = ctx(sql);
    DistinctGroupBy.check(&c)
}

// ── rule name ────────────────────────────────────────────────────────────────

#[test]
fn rule_name_is_correct() {
    assert_eq!(DistinctGroupBy.name(), "Structure/DistinctGroupBy");
}

// ── basic violation ──────────────────────────────────────────────────────────

#[test]
fn distinct_with_group_by_one_column_is_violation() {
    let diags = check("SELECT DISTINCT col FROM t GROUP BY col");
    assert_eq!(diags.len(), 1);
}

#[test]
fn distinct_with_group_by_two_columns_is_violation() {
    let diags = check("SELECT DISTINCT col1, col2 FROM t GROUP BY col1, col2");
    assert_eq!(diags.len(), 1);
}

// ── no violation cases ───────────────────────────────────────────────────────

#[test]
fn distinct_without_group_by_no_violation() {
    let diags = check("SELECT DISTINCT col FROM t");
    assert!(diags.is_empty());
}

#[test]
fn group_by_without_distinct_no_violation() {
    let diags = check("SELECT col FROM t GROUP BY col");
    assert!(diags.is_empty());
}

#[test]
fn plain_select_no_violation() {
    let diags = check("SELECT col FROM t");
    assert!(diags.is_empty());
}

// ── case-insensitive ─────────────────────────────────────────────────────────

#[test]
fn lowercase_distinct_with_group_by_is_violation() {
    let diags = check("select distinct col from t group by col");
    assert_eq!(diags.len(), 1);
}

// ── subquery ─────────────────────────────────────────────────────────────────

#[test]
fn subquery_with_distinct_and_group_by_is_violation() {
    let diags = check(
        "SELECT * FROM (SELECT DISTINCT col FROM t GROUP BY col) sub",
    );
    assert_eq!(diags.len(), 1);
}

// ── UNION ─────────────────────────────────────────────────────────────────────

#[test]
fn union_branch_with_distinct_group_by_is_violation() {
    let diags = check(
        "SELECT col FROM t1 UNION ALL SELECT DISTINCT col FROM t2 GROUP BY col",
    );
    assert_eq!(diags.len(), 1);
}

// ── message format ────────────────────────────────────────────────────────────

#[test]
fn violation_message_mentions_redundant() {
    let diags = check("SELECT DISTINCT col FROM t GROUP BY col");
    assert_eq!(diags.len(), 1);
    assert_eq!(
        diags[0].message,
        "SELECT DISTINCT with GROUP BY is redundant; GROUP BY already deduplicates rows"
    );
}

// ── parse error ───────────────────────────────────────────────────────────────

#[test]
fn parse_error_returns_empty() {
    let c = ctx("SELECTT INVALID GARBAGE @@##");
    if !c.parse_errors.is_empty() {
        let diags = DistinctGroupBy.check(&c);
        assert!(diags.is_empty());
    }
}

// ── aggregate in projection ───────────────────────────────────────────────────

#[test]
fn distinct_with_aggregate_and_group_by_is_violation() {
    let diags = check("SELECT DISTINCT col, COUNT(*) FROM t GROUP BY col");
    assert_eq!(diags.len(), 1);
}

// ── two queries, only one violates ───────────────────────────────────────────

#[test]
fn two_queries_only_one_has_distinct_group_by_one_violation() {
    let diags = check(
        "SELECT col FROM t1; SELECT DISTINCT col FROM t2 GROUP BY col",
    );
    assert_eq!(diags.len(), 1);
}

// ── rule field on diagnostic ──────────────────────────────────────────────────

#[test]
fn diagnostic_rule_field_is_correct() {
    let diags = check("SELECT DISTINCT col FROM t GROUP BY col");
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].rule, "Structure/DistinctGroupBy");
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    DistinctGroupBy.check(&ctx)
}

#[test]
fn grouping_key_missing_from_select_list_no_violation() {
    let sql = "SELECT DISTINCT department FROM employees GROUP BY department, job_title;";
    assert!(check_in("ansi", sql).is_empty());
    for sql in [
        "SELECT DISTINCT COUNT(*) FROM t GROUP BY a",
        "SELECT DISTINCT LOWER(a) FROM t GROUP BY a",
        "SELECT DISTINCT a FROM t GROUP BY 1, b",
        "SELECT DISTINCT a FROM t GROUP BY ROLLUP (a)",
        "SELECT DISTINCT a FROM t GROUP BY a WITH ROLLUP",
        "SELECT DISTINCT ON (a) a, b FROM t GROUP BY a, b",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn grouping_key_by_position_case_or_alias_is_violation() {
    for sql in [
        "SELECT DISTINCT a, b FROM t GROUP BY 1, 2",
        "SELECT DISTINCT Region FROM t GROUP BY region",
        "SELECT DISTINCT LOWER(a) AS name FROM t GROUP BY LOWER(a)",
        "SELECT DISTINCT LOWER(a) AS name FROM t GROUP BY name",
    ] {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}

#[test]
fn alias_that_may_be_a_column_is_not_proof() {
    // `job_title` and `total` are columns here, which are not selected.
    let sql = "SELECT DISTINCT department AS job_title FROM employees GROUP BY department, job_title";
    assert!(check_in("postgres", sql).is_empty());
    for sql in [
        "SELECT DISTINCT SUM(x) AS total FROM t GROUP BY total",
        "SELECT DISTINCT UPPER(status) AS status FROM t GROUP BY status",
        "SELECT DISTINCT a, LOWER(a) AS name FROM t GROUP BY a, name",
        "SELECT DISTINCT 1 AS n FROM t GROUP BY n",
    ] {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn position_is_the_distinct_of_the_select() {
    let sql = "SELECT COUNT(DISTINCT a) FROM t;\nSELECT DISTINCT a FROM u;\nSELECT /* DISTINCT */ DISTINCT b FROM u GROUP BY b";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (3, 23));
}
