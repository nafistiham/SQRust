use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::lint::duplicate_condition::DuplicateCondition;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    DuplicateCondition.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(DuplicateCondition.name(), "Lint/DuplicateCondition");
}

#[test]
fn no_duplicate_no_violation() {
    let sql = "SELECT * FROM t WHERE a = 1 AND b = 2";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn duplicate_and_condition_one_violation() {
    let sql = "SELECT * FROM t WHERE a = 1 AND b = 2 AND a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn duplicate_or_condition_one_violation() {
    let sql = "SELECT * FROM t WHERE a = 1 OR b = 2 OR a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn case_insensitive_duplicate_flagged() {
    let sql = "SELECT * FROM t WHERE A = 1 AND a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn whitespace_normalized_duplicate_flagged() {
    let sql = "SELECT * FROM t WHERE a  =  1 AND a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn no_duplicate_different_values_no_violation() {
    let sql = "SELECT * FROM t WHERE a = 1 AND a = 2";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn single_condition_no_violation() {
    let sql = "SELECT * FROM t WHERE a = 1";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn no_where_clause_no_violation() {
    let sql = "SELECT 1";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn duplicate_in_having_flagged() {
    let sql = "SELECT dept, COUNT(*) FROM emp GROUP BY dept HAVING count(*) > 0 AND count(*) > 0";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn message_mentions_duplicate() {
    let sql = "SELECT * FROM t WHERE a = 1 AND a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0].message.to_lowercase().contains("duplicate"),
        "message should mention 'duplicate': {}",
        diags[0].message
    );
}

#[test]
fn line_nonzero() {
    let sql = "SELECT * FROM t WHERE a = 1 AND a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1);
}

#[test]
fn col_nonzero() {
    let sql = "SELECT * FROM t WHERE a = 1 AND a = 1";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].col >= 1);
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    DuplicateCondition.check(&FileContext::from_source_with_dialect(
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
fn strings_keep_their_case() {
    let sql = "SELECT id FROM users WHERE code = 'US' OR code = 'us';";
    assert!(check_in("postgres", sql).is_empty());
    let sql = "SELECT id FROM users WHERE code = 'US' OR CODE = 'US';";
    assert_eq!(places(&check_in("postgres", sql)), [(1, 43)]);
    assert!(check("SELECT id FROM t WHERE \"A\" = 1 OR \"a\" = 1").is_empty());
}

#[test]
fn the_and_of_between_joins_no_conditions() {
    let sql = "SELECT id FROM orders WHERE amount BETWEEN 1 AND 10 OR quantity BETWEEN 2 AND 10;";
    assert!(check_in("ansi", sql).is_empty());
    let sql = "SELECT id FROM t WHERE a BETWEEN 1 AND 10 AND b BETWEEN 2 AND 10";
    assert!(check(sql).is_empty());
    let sql = "SELECT id FROM t WHERE a BETWEEN 1 AND 10 AND a NOT BETWEEN 2 AND 3 AND a BETWEEN 1 AND 10";
    assert_eq!(places(&check(sql)), [(1, 73)]);
}

#[test]
fn a_condition_can_repeat_in_another_group() {
    for condition in [
        "(a = 1 AND b = 2) OR (a = 1 AND c = 3)",
        "a = 1 AND b = 2 OR a = 1 AND c = 3",
        "(a = 1 OR b = 2) AND (a = 1 OR c = 3)",
        "CASE WHEN a = 1 AND b = 2 THEN 1 WHEN a = 1 THEN 2 END = 1 AND a = 1",
        "a = 1 AND id IN (SELECT id FROM u WHERE a = 1)",
    ] {
        let sql = format!("SELECT id FROM t WHERE {condition}");
        assert!(check(&sql).is_empty(), "{sql}");
    }
}

#[test]
fn parentheses_do_not_hide_a_repeated_condition() {
    for condition in [
        "(a = 1) AND b = 2 AND a = 1",
        "(a = 1 AND b = 2) OR (a = 1 AND b = 2)",
        "b = 2 AND (a = 1 OR a = 1)",
        "f(a, 1) AND f(a, 1)",
    ] {
        let sql = format!("SELECT id FROM t WHERE {condition}");
        assert_eq!(check(&sql).len(), 1, "{sql}");
    }
}

#[test]
fn each_clause_and_query_is_checked_by_itself() {
    let sql = "SELECT a FROM t WHERE a = 1 AND b = 2 GROUP BY a HAVING a = 1 UNION SELECT a FROM u WHERE a = 1";
    assert!(check(sql).is_empty());
    let sql = "SELECT a FROM (SELECT a FROM t WHERE a = 1 AND b = 2) AS s WHERE a = 1 LIMIT 1";
    assert!(check(sql).is_empty());
}

#[test]
fn branches_of_a_template_are_alternatives() {
    let sql = "SELECT a FROM t WHERE b = 2 {% if x %} AND a = 1 {% else %} AND a = 1 AND c = 3 {% endif %}";
    assert!(check(sql).is_empty());
}
