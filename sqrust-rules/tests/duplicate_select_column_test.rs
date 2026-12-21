use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::lint::duplicate_select_column::DuplicateSelectColumn;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    DuplicateSelectColumn.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(DuplicateSelectColumn.name(), "Lint/DuplicateSelectColumn");
}

#[test]
fn duplicate_unnamed_column_one_violation() {
    // 'a' appears twice
    let sql = "SELECT a, b, a FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("a"));
}

#[test]
fn no_duplicates_no_violation() {
    let sql = "SELECT a, b, c FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn distinct_aliases_no_violation() {
    // Aliases are distinct — no violation
    let sql = "SELECT a AS p, b AS q FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn column_appears_three_times_one_violation() {
    // 'a' three times — report once (when count first hits 2)
    let sql = "SELECT a, a, a FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("a"));
}

#[test]
fn compound_identifier_last_part_checked() {
    // t.a and t.a — last part is 'a' in both
    let sql = "SELECT t.a, t.a FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("a"));
}

#[test]
fn duplicate_alias_one_violation() {
    // Both items aliased 'foo' — duplicate
    let sql = "SELECT a AS foo, b AS foo FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("foo"));
}

#[test]
fn wildcard_ignored() {
    // Wildcard should not be flagged
    let sql = "SELECT * FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn subquery_inner_duplicate_flagged() {
    // Duplicate column in the inner SELECT
    let sql = "SELECT x FROM (SELECT a, a FROM t) sub";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("a"));
}

#[test]
fn cte_inner_duplicate_flagged() {
    // Duplicate inside CTE body
    let sql = "WITH c AS (SELECT a, a FROM t) SELECT * FROM c";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("a"));
}

#[test]
fn case_insensitive_duplicate() {
    // 'A' and 'a' are the same column name
    let sql = "SELECT A, a FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn distinct_aliases_are_clean() {
    let sql = "SELECT a AS x, b AS y FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn parse_error_returns_empty() {
    let sql = "SELECTT INVALID GARBAGE @@##";
    let ctx = FileContext::from_source(sql, "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = DuplicateSelectColumn.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn multiple_statements_correct_count() {
    // First statement is clean, second has a duplicate
    let sql = "SELECT a, b FROM t; SELECT a, a FROM t;";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn message_format_is_correct() {
    let sql = "SELECT dup, dup FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!(
        diags[0].message,
        "Column 'dup' is selected more than once in this SELECT"
    );
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    DuplicateSelectColumn.check(&FileContext::from_source_with_dialect(
        sql,
        "test.sql",
        Some(dialect),
    ))
}

/// The line and column of each violation.
fn places(diags: &[sqrust_core::Diagnostic]) -> Vec<(usize, usize)> {
    diags.iter().map(|d| (d.line, d.col)).collect()
}

#[test]
fn columns_of_two_tables_are_different() {
    let sql = "SELECT o.id, c.id FROM orders AS o JOIN customers AS c ON o.customer_id = c.id;";
    assert!(check_in("ansi", sql).is_empty());
    assert!(check("SELECT a.t.id, b.t.id FROM a.t, b.t").is_empty());
}

#[test]
fn the_same_column_of_one_table_is_reported() {
    let sql =
        "SELECT o.id, c.id,\n  O.ID FROM orders AS o JOIN customers AS c ON o.customer_id = c.id";
    let diags = check(sql);
    assert_eq!(places(&diags), [(2, 3)]);
    assert!(diags[0].message.contains("'O.ID'"));
}

#[test]
fn quoted_columns_keep_their_case() {
    let sql = "SELECT \"Sales\", \"sales\" FROM metrics";
    assert!(check_in("postgres", sql).is_empty());
    assert_eq!(
        check_in("bigquery", "SELECT `Sales`, `sales` FROM metrics").len(),
        1
    );
}
