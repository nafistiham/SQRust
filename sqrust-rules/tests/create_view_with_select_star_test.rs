use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::lint::create_view_with_select_star::CreateViewWithSelectStar;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    CreateViewWithSelectStar.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        CreateViewWithSelectStar.name(),
        "Lint/CreateViewWithSelectStar"
    );
}

#[test]
fn create_view_select_star_violation() {
    let sql = "CREATE VIEW v AS SELECT * FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn create_view_select_columns_no_violation() {
    let sql = "CREATE VIEW v AS SELECT id, name FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn create_or_replace_view_select_star_violation() {
    let sql = "CREATE OR REPLACE VIEW v AS SELECT * FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn create_or_replace_view_select_columns_no_violation() {
    let sql = "CREATE OR REPLACE VIEW v AS SELECT id, name FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn create_view_lowercase_select_star_violation() {
    let sql = "create view v as select * from t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn create_view_mixed_case_select_star_violation() {
    let sql = "Create View v As Select * From t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn select_star_outside_view_no_violation() {
    let sql = "SELECT * FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn create_table_with_select_star_no_violation() {
    // CREATE TABLE ... AS SELECT * is different rule territory
    let sql = "CREATE TABLE t AS SELECT * FROM source";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn message_mentions_select_star() {
    let sql = "CREATE VIEW v AS SELECT * FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    let lower = diags[0].message.to_lowercase();
    assert!(
        lower.contains("select *"),
        "message should mention SELECT *: {}",
        diags[0].message
    );
}

#[test]
fn message_mentions_fragile() {
    let sql = "CREATE VIEW v AS SELECT * FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    let lower = diags[0].message.to_lowercase();
    assert!(
        lower.contains("fragile") || lower.contains("column"),
        "message should explain why it's problematic: {}",
        diags[0].message
    );
}

#[test]
fn line_col_nonzero() {
    let sql = "CREATE VIEW v AS SELECT * FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1);
    assert!(diags[0].col >= 1);
}

#[test]
fn violation_on_second_line_has_correct_line() {
    let sql = concat!("SELECT 1;\n", "CREATE VIEW v AS SELECT * FROM t");
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].line, 2);
}

#[test]
fn skip_create_view_select_star_in_string_literal() {
    let sql = "SELECT 'create view v as select * from t' FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn skip_create_view_select_star_in_line_comment() {
    let sql = "-- create view v as select * from t\nSELECT 1";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn works_with_parse_error_source_level_scan() {
    let sql = "CREATE VIEW v AS SELECT * FROM t ### invalid";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn two_views_with_select_star_two_violations() {
    let sql = concat!(
        "CREATE VIEW v1 AS SELECT * FROM a;\n",
        "CREATE VIEW v2 AS SELECT * FROM b",
    );
    let diags = check(sql);
    assert_eq!(diags.len(), 2);
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    CreateViewWithSelectStar.check(&FileContext::from_source_with_dialect(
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
fn a_star_that_is_not_a_column_of_the_view() {
    for query in [
        "SELECT id FROM users WHERE EXISTS (SELECT * FROM orders)",
        "SELECT id FROM (SELECT * FROM users) AS u",
        "WITH u AS (SELECT * FROM users) SELECT id FROM u",
        "(WITH u AS (SELECT * FROM users) SELECT id FROM u)",
        "SELECT COUNT(*), price * 2 AS double FROM orders",
    ] {
        let sql = format!("CREATE VIEW flagged AS {query};");
        assert!(check_in("ansi", &sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_star_that_is_a_column_of_the_view() {
    for query in [
        "(SELECT * FROM users)",
        "WITH u AS (SELECT id FROM users) SELECT * FROM u",
        "SELECT id FROM a UNION ALL SELECT * FROM b",
        "SELECT DISTINCT * FROM users",
        "SELECT u.*, o.id FROM users AS u JOIN orders AS o ON o.user_id = u.id",
        "SELECT 1 AS one, * FROM users",
    ] {
        let sql = format!("CREATE VIEW v AS {query};");
        assert_eq!(places(&check_in("ansi", &sql)), [(1, 1)], "{sql}");
    }
}

#[test]
fn other_kinds_of_view_are_checked_as_well() {
    for kind in [
        "MATERIALIZED VIEW",
        "TEMPORARY VIEW",
        "OR REPLACE SECURE VIEW",
    ] {
        let sql = format!("CREATE {kind} v AS SELECT * FROM t");
        assert_eq!(check(&sql).len(), 1, "{sql}");
    }
}

#[test]
fn a_view_is_not_blamed_for_the_next_statement() {
    let sql = "CREATE VIEW a AS SELECT id FROM t;\nCREATE TABLE view AS SELECT * FROM t;\nCREATE VIEW b AS SELECT * FROM t;";
    assert_eq!(places(&check(sql)), [(3, 1)]);
}
