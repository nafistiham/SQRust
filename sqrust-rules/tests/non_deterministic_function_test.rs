use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::lint::non_deterministic_function::NonDeterministicFunction;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    NonDeterministicFunction.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        NonDeterministicFunction.name(),
        "Lint/NonDeterministicFunction"
    );
}

#[test]
fn parse_error_returns_no_violations() {
    let sql = "NOT VALID SQL ###";
    let ctx = FileContext::from_source(sql, "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = NonDeterministicFunction.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn rand_function_violation() {
    let sql = "SELECT RAND()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn random_function_violation() {
    let sql = "SELECT RANDOM()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn uuid_function_violation() {
    let sql = "SELECT UUID()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn newid_function_violation() {
    let sql = "SELECT NEWID()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn gen_random_uuid_violation() {
    let sql = "SELECT GEN_RANDOM_UUID()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn deterministic_function_no_violation() {
    // ABS, COUNT, SUM are all deterministic — should not be flagged
    let sql = "SELECT ABS(-1), COUNT(*), SUM(amount) FROM t";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn rand_in_where_violation() {
    let sql = "SELECT id FROM t WHERE score > RAND()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn rand_in_select_violation() {
    let sql = "SELECT RAND() AS r FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn two_rand_calls_two_violations() {
    let sql = "SELECT RAND(), RAND() FROM t";
    let diags = check(sql);
    assert_eq!(diags.len(), 2);
}

#[test]
fn message_contains_function_name() {
    let sql = "SELECT RAND()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    let msg = &diags[0].message;
    assert!(
        msg.contains("RAND"),
        "message should contain the function name RAND: {}",
        msg
    );
}

#[test]
fn line_col_nonzero() {
    let sql = "SELECT RAND()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1);
    assert!(diags[0].col >= 1);
}

#[test]
fn lowercase_rand_violation() {
    // Function names are case-insensitive in SQL
    let sql = "SELECT rand()";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    NonDeterministicFunction.check(&FileContext::from_source_with_dialect(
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
fn order_by_is_checked() {
    let sql = "SELECT id\nFROM users\nORDER BY RANDOM() NULLS LAST;";
    assert_eq!(places(&check_in("postgres", sql)), [(3, 10)]);
    for sql in [
        "SELECT ROW_NUMBER() OVER (PARTITION BY a ORDER BY RANDOM()) FROM t",
        "SELECT ARRAY_AGG(id ORDER BY RANDOM()) FROM t",
        "SELECT id FROM (SELECT id FROM t ORDER BY RANDOM()) AS s",
    ] {
        assert_eq!(check_in("postgres", sql).len(), 1, "{sql}");
    }
}

#[test]
fn the_call_is_reported_and_not_the_word() {
    let sql = "-- a random sample\nSELECT id AS random\nFROM t\nORDER BY RANDOM(), dbo.RANDOM()";
    assert_eq!(places(&check(sql)), [(4, 10), (4, 20)]);
}

#[test]
fn a_default_or_an_inserted_key_is_not_reported() {
    assert!(check("CREATE TABLE t (id UUID DEFAULT GEN_RANDOM_UUID())").is_empty());
    assert!(check("INSERT INTO t (id) VALUES (GEN_RANDOM_UUID())").is_empty());
}
