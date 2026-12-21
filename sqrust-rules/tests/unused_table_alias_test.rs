use sqrust_core::{FileContext, Rule};
use sqrust_rules::lint::unused_table_alias::UnusedTableAlias;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    UnusedTableAlias.check(&FileContext::from_source(sql, "test.sql"))
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(UnusedTableAlias.name(), "Lint/UnusedTableAlias");
}

#[test]
fn parse_error_returns_no_violations() {
    assert!(check("SELECT FROM FROM WHERE").is_empty());
}

#[test]
fn alias_used_as_qualifier_no_violation() {
    assert!(check("SELECT a.id FROM orders AS a").is_empty());
}

#[test]
fn no_alias_no_violation() {
    assert!(check("SELECT id FROM orders").is_empty());
}

#[test]
fn alias_used_in_join_no_violation() {
    assert!(
        check("SELECT a.id, b.name FROM orders AS a JOIN customers AS b ON a.cid = b.id")
            .is_empty()
    );
}

#[test]
fn unused_alias_flagged() {
    let d = check("SELECT id FROM orders AS o");
    assert_eq!(d.len(), 1);
}

#[test]
fn two_unused_aliases_flagged() {
    let d = check("SELECT id FROM orders AS o JOIN customers AS c ON orders.id = customers.id");
    assert_eq!(d.len(), 2);
}

#[test]
fn message_mentions_alias_name() {
    let d = check("SELECT id FROM orders AS o");
    assert!(d[0].message.contains('o') || d[0].message.to_lowercase().contains("alias"));
}

#[test]
fn rule_name_in_diagnostic() {
    let d = check("SELECT id FROM orders AS o");
    assert_eq!(d[0].rule, "Lint/UnusedTableAlias");
}

#[test]
fn line_col_nonzero() {
    let d = check("SELECT id FROM orders AS o");
    assert!(d[0].line >= 1);
    assert!(d[0].col >= 1);
}

#[test]
fn alias_used_in_where_no_violation() {
    assert!(check("SELECT id FROM orders AS o WHERE o.status = 1").is_empty());
}

#[test]
fn alias_used_in_order_by_no_violation() {
    assert!(check("SELECT id FROM orders AS o ORDER BY o.created_at").is_empty());
}

#[test]
fn subquery_alias_used_no_violation() {
    assert!(check("SELECT sub.id FROM (SELECT id FROM t) AS sub WHERE sub.id > 1").is_empty());
}

#[test]
fn subquery_alias_unused_flagged() {
    let d = check("SELECT id FROM (SELECT id FROM t) AS sub");
    assert_eq!(d.len(), 1);
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    UnusedTableAlias.check(&FileContext::from_source_with_dialect(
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
fn an_alias_can_stand_for_whole_rows() {
    for sql in [
        "SELECT row_to_json(u) FROM users AS u;",
        "SELECT u FROM users AS u",
        "SELECT count(DISTINCT u) FROM users AS u",
        "SELECT to_jsonb(u) || '{}' FROM users AS u",
        "SELECT id FROM users AS u ORDER BY u",
        "SELECT (SELECT row_to_json(u)) FROM users AS u",
        "SELECT id FROM users AS u JOIN orders ON is_owner(u, orders.id)",
        "SELECT json_agg(row ORDER BY u) FROM users AS u",
    ] {
        assert!(check_in("postgres", sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_longer_name_that_ends_in_the_alias_is_no_use_of_it() {
    let sql = "SELECT menu.id FROM users AS u JOIN menu ON menu.id = user_id";
    assert_eq!(places(&check(sql)), [(1, 30)]);
}

#[test]
fn a_function_or_string_is_no_use_of_the_alias() {
    let sql = "SELECT u(id), 'u.id' FROM users AS u -- u.id";
    assert_eq!(places(&check(sql)), [(1, 36)]);
}

#[test]
fn a_macro_can_take_the_alias_by_name() {
    let sql = "SELECT {{ dbt_utils.star(ref('users'), relation_alias='u') }} FROM {{ ref('users') }} AS u";
    assert!(check(sql).is_empty());
}

#[test]
fn the_alias_is_reported_where_it_is() {
    let sql = "SELECT id AS o FROM t;\nSELECT id\nFROM orders o";
    assert_eq!(places(&check(sql)), [(3, 13)]);
}
