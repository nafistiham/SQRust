use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::lint::self_alias::SelfAlias;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    SelfAlias.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(SelfAlias.name(), "Lint/SelfAlias");
}

#[test]
fn simple_self_alias_violation() {
    let sql = "SELECT col AS col FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("col"));
}

#[test]
fn table_qualified_self_alias_violation() {
    let sql = "SELECT t.col AS col FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn multiple_self_aliases_two_violations() {
    let sql = "SELECT a AS a, b AS b FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 2);
}

#[test]
fn different_alias_no_violation() {
    let sql = "SELECT col AS renamed FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn case_insensitive_self_alias_violation() {
    let sql = "SELECT COL AS col FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn non_alias_select_no_violation() {
    let sql = "SELECT col FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn expression_alias_no_violation() {
    let sql = "SELECT a + b AS total FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn parse_error_no_violation() {
    let sql = "SELECT FROM FROM broken !!!";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn empty_file_no_violation() {
    let sql = "";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn self_alias_one_col_among_many() {
    let sql = "SELECT a AS a, b AS renamed FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains('a'));
}

#[test]
fn star_no_violation() {
    let sql = "SELECT * FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn function_with_alias_no_violation() {
    let sql = "SELECT COUNT(*) AS count_all FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    SelfAlias.check(&FileContext::from_source_with_dialect(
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
fn an_alias_that_changes_the_case_is_kept() {
    let sql = "SELECT id AS \"ID\" FROM users;";
    for dialect in ["postgres", "mysql", "bigquery", "duckdb"] {
        assert!(check_in(dialect, sql).is_empty(), "{dialect}");
    }
    assert!(check_in("duckdb", "SELECT id AS Id FROM users").is_empty());
    assert!(check_in("snowflake", "SELECT id AS \"id\" FROM users").is_empty());
}

#[test]
fn an_alias_that_folds_to_the_column_is_redundant() {
    assert_eq!(
        check_in("snowflake", "SELECT id AS \"ID\" FROM users").len(),
        1
    );
    assert_eq!(
        check_in("postgres", "SELECT id AS \"id\" FROM users").len(),
        1
    );
    assert_eq!(
        check_in("postgres", "SELECT u.id AS ID FROM users u").len(),
        1
    );
    assert_eq!(check_in("mysql", "SELECT `id` AS id FROM users").len(), 1);
}

#[test]
fn the_alias_is_reported_where_it_is() {
    let sql = "SELECT id AS key FROM t;\nSELECT id AS id,\n  a AS a FROM t;";
    assert_eq!(places(&check(sql)), [(2, 14), (3, 8)]);
}

#[test]
fn an_accent_in_a_tag_does_not_move_the_position() {
    let sql = "{{ config(tags='é') }} SELECT id AS id FROM t";
    assert_eq!(places(&check(sql)), [(1, 37)]);
}
