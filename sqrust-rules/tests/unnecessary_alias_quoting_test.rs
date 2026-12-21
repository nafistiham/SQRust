use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::layout::unnecessary_alias_quoting::UnnecessaryAliasQuoting;

fn ctx(src: &str) -> FileContext {
    FileContext::from_source(src, "test.sql")
}

// ── Rule metadata ─────────────────────────────────────────────────────────────

#[test]
fn rule_name_is_correct() {
    assert_eq!(
        UnnecessaryAliasQuoting.name(),
        "Layout/UnnecessaryAliasQuoting"
    );
}

// ── Violations (unnecessary quoting) ─────────────────────────────────────────

#[test]
fn double_quoted_simple_name_produces_one_violation() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "simple_name" FROM t"#));
    assert_eq!(diags.len(), 1);
}

#[test]
fn backtick_simple_name_produces_one_violation() {
    let diags = UnnecessaryAliasQuoting.check(&ctx("SELECT col AS `backtick_name` FROM t"));
    assert_eq!(diags.len(), 1);
}

#[test]
fn double_quoted_my_column_produces_one_violation() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "my_column" FROM t"#));
    assert_eq!(diags.len(), 1);
}

#[test]
fn double_quoted_upper_name_produces_no_violations() {
    // Most databases would turn it into lower case without the quotes
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "UPPER_NAME" FROM t"#));
    assert!(diags.is_empty());
}

#[test]
fn multiple_unnecessary_quotes_produces_correct_count() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(
        r#"SELECT col AS "first_col", col2 AS "second_col" FROM t"#,
    ));
    assert_eq!(diags.len(), 2);
}

#[test]
fn subquery_unnecessary_quote_produces_one_violation() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(
        r#"SELECT a FROM (SELECT col AS "renamed" FROM t) sub"#,
    ));
    assert_eq!(diags.len(), 1);
}

// ── No violations (quoting IS needed or already unquoted) ─────────────────────

#[test]
fn unquoted_simple_name_produces_no_violations() {
    let diags = UnnecessaryAliasQuoting.check(&ctx("SELECT col AS simple_name FROM t"));
    assert!(diags.is_empty());
}

#[test]
fn quoted_alias_with_space_produces_no_violations() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "my alias" FROM t"#));
    assert!(diags.is_empty());
}

#[test]
fn quoted_alias_starting_with_digit_produces_no_violations() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "123invalid" FROM t"#));
    assert!(diags.is_empty());
}

#[test]
fn quoted_alias_with_hyphen_produces_no_violations() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "col-name" FROM t"#));
    assert!(diags.is_empty());
}

#[test]
fn quoted_reserved_keyword_date_produces_no_violations() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "date" FROM t"#));
    assert!(diags.is_empty());
}

#[test]
fn quoted_reserved_keyword_select_produces_no_violations() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "select" FROM t"#));
    assert!(diags.is_empty());
}

// ── Parse errors ──────────────────────────────────────────────────────────────

#[test]
fn parse_error_produces_zero_violations() {
    // Broken SQL with a parse error — rule should gracefully return empty
    let sql = r#"SELECTT INVALID GARBAGE @@## AS "foo""#;
    let file_ctx = FileContext::from_source(sql, "test.sql");
    if !file_ctx.parse_errors.is_empty() {
        let diags = UnnecessaryAliasQuoting.check(&file_ctx);
        assert!(
            diags.is_empty(),
            "expected 0 violations on parse error, got {}",
            diags.len()
        );
    }
    // If the parser accepted it, we simply don't assert (no panic = pass).
}

// ── Message content ───────────────────────────────────────────────────────────

#[test]
fn message_mentions_alias_name() {
    let diags = UnnecessaryAliasQuoting.check(&ctx(r#"SELECT col AS "simple_name" FROM t"#));
    assert_eq!(diags.len(), 1);
    let msg = &diags[0].message;
    assert!(msg.contains("simple_name"), "message was: {msg}");
}

fn count(sql: &str, dialect: &str) -> usize {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    UnnecessaryAliasQuoting.check(&ctx).len()
}

#[test]
fn quotes_that_keep_the_case_are_needed() {
    let mixed = "SELECT user_id AS \"userId\"\nFROM users;\n";
    assert_eq!(count(mixed, "snowflake"), 0);
    assert_eq!(count(mixed, "postgres"), 0);
    assert!(UnnecessaryAliasQuoting.check(&ctx(mixed)).is_empty());
}

#[test]
fn snowflake_folds_names_to_upper_case() {
    assert_eq!(count("SELECT a AS \"USER_ID\" FROM t", "snowflake"), 1);
    assert_eq!(count("SELECT a AS \"user_id\" FROM t", "snowflake"), 0);
}

#[test]
fn postgres_folds_names_to_lower_case() {
    assert_eq!(count("SELECT a AS \"USER_ID\" FROM t", "postgres"), 0);
    assert_eq!(count("SELECT a AS \"user_id\" FROM t", "postgres"), 1);
}

#[test]
fn dialects_that_keep_the_case_need_no_quotes() {
    assert_eq!(count("SELECT a AS `userId` FROM t", "bigquery"), 1);
    assert_eq!(count("SELECT a AS `userId` FROM t", "mysql"), 1);
}

#[test]
fn alias_in_a_comment_or_string_no_violation() {
    for sql in ["SELECT 1 -- not AS \"x\"\n", "SELECT 'a AS \"x\"' AS b"] {
        assert!(UnnecessaryAliasQuoting.check(&ctx(sql)).is_empty(), "{sql}");
    }
}
