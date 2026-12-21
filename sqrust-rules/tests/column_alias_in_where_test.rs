use sqrust_core::{FileContext, Rule};
use sqrust_rules::lint::column_alias_in_where::ColumnAliasInWhere;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    ColumnAliasInWhere.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(ColumnAliasInWhere.name(), "Lint/ColumnAliasInWhere");
}

#[test]
fn parse_error_returns_no_violations() {
    assert!(check("SELECT FROM FROM WHERE").is_empty());
}

#[test]
fn no_alias_in_where_no_violation() {
    assert!(check("SELECT id, name FROM t WHERE id > 1").is_empty());
}

#[test]
fn alias_not_in_where_no_violation() {
    assert!(check("SELECT a + b AS total FROM t WHERE a > 1").is_empty());
}

#[test]
fn alias_in_where_flagged() {
    let d = check("SELECT a + b AS total FROM t WHERE total > 100");
    assert_eq!(d.len(), 1);
}

#[test]
fn alias_in_where_case_insensitive() {
    let d = check("SELECT a + b AS Total FROM t WHERE total > 100");
    assert_eq!(d.len(), 1);
}

#[test]
fn two_aliases_in_where_two_violations() {
    let d = check("SELECT a AS x, b AS y FROM t WHERE x > 1 AND y > 2");
    assert_eq!(d.len(), 2);
}

#[test]
fn alias_in_order_by_no_violation() {
    // ORDER BY alias is allowed in some dialects; we only flag WHERE
    assert!(check("SELECT a + b AS total FROM t ORDER BY total").is_empty());
}

#[test]
fn alias_in_having_no_violation() {
    // HAVING can reference aggregate aliases in some dialects — don't flag
    assert!(check("SELECT dept, COUNT(*) AS cnt FROM t GROUP BY dept HAVING cnt > 5").is_empty());
}

#[test]
fn alias_same_as_column_name_no_violation() {
    // The WHERE reads the column, which has the same name.
    assert!(check("SELECT id AS id FROM t WHERE id > 1").is_empty());
}

#[test]
fn message_mentions_alias() {
    let d = check("SELECT a + b AS total FROM t WHERE total > 0");
    assert_eq!(d.len(), 1);
    let msg = d[0].message.to_lowercase();
    assert!(
        msg.contains("alias") || msg.contains("where") || msg.contains("total"),
        "expected message to mention alias/where/column name, got: {}",
        d[0].message
    );
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT a + b AS total FROM t WHERE total > 0");
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].rule, "Lint/ColumnAliasInWhere");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT a + b AS total FROM t WHERE total > 0");
    assert_eq!(d.len(), 1);
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn subquery_alias_in_outer_where_not_flagged() {
    // The alias is defined in a subquery's SELECT; outer WHERE has its own column refs
    assert!(
        check("SELECT * FROM (SELECT a + b AS total FROM t) sub WHERE sub.total > 0").is_empty()
    );
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    ColumnAliasInWhere.check(&FileContext::from_source_with_dialect(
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
fn a_where_that_reads_the_column_behind_the_alias() {
    for expr in [
        "LOWER(email)",
        "u.email",
        "TRIM(BOTH ' ' FROM email)",
        "email || '.'",
        "CASE WHEN email = '' THEN NULL ELSE email END",
        "CAST(email AS TEXT)",
        "FIRST_VALUE(id) OVER (PARTITION BY email ORDER BY id)",
    ] {
        let sql = format!("SELECT {expr} AS email FROM users AS u WHERE email IS NOT NULL;");
        assert!(check_in("ansi", &sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_type_or_date_part_is_not_a_column() {
    let sql = "SELECT EXTRACT(year FROM created_at) AS year FROM t WHERE year = 2024";
    assert_eq!(places(&check(sql)), [(1, 59)]);
    let sql = "SELECT CAST(created_at AS DATE) AS date FROM t WHERE date > '2024-01-01'";
    assert_eq!(places(&check(sql)), [(1, 54)]);
}

#[test]
fn each_use_is_reported_where_it_is() {
    let sql = "SELECT total FROM t WHERE total > 0;\nSELECT a + b AS total FROM t\nWHERE total > 1\n  AND total < 5";
    assert_eq!(places(&check(sql)), [(3, 7), (4, 7)]);
}

#[test]
fn a_quoted_alias_keeps_its_case() {
    let sql = "SELECT a + b AS \"Total\" FROM t WHERE total > 1";
    assert!(check_in("postgres", sql).is_empty());
}
