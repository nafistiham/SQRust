use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::convention::prefer_ansi_trim::PreferAnsiTrim;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    PreferAnsiTrim.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(PreferAnsiTrim.name(), "Convention/PreferAnsiTrim");
}

#[test]
fn ltrim_violation() {
    let diags = check("SELECT LTRIM(name) FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn rtrim_violation() {
    let diags = check("SELECT RTRIM(name) FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn both_ltrim_rtrim_two_violations() {
    let diags = check("SELECT LTRIM(RTRIM(name)) FROM t");
    assert_eq!(diags.len(), 2);
}

#[test]
fn ltrim_lowercase_violation() {
    let diags = check("SELECT ltrim(name) FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn rtrim_lowercase_violation() {
    let diags = check("SELECT rtrim(name) FROM t");
    assert_eq!(diags.len(), 1);
}

#[test]
fn ltrim_in_string_no_violation() {
    let diags = check("SELECT 'LTRIM(name)' FROM t");
    assert!(diags.is_empty());
}

#[test]
fn rtrim_in_comment_no_violation() {
    let diags = check("-- RTRIM(name)\nSELECT 1");
    assert!(diags.is_empty());
}

#[test]
fn trim_function_no_violation() {
    let diags = check("SELECT TRIM(name) FROM t");
    assert!(diags.is_empty());
}

#[test]
fn ltrim_in_column_name_no_violation() {
    // ltrim_value is one word — no word boundary before '(' since '(' never comes
    let diags = check("SELECT ltrim_value FROM t");
    assert!(diags.is_empty());
}

#[test]
fn no_trim_function_no_violation() {
    let diags = check("SELECT name FROM t");
    assert!(diags.is_empty());
}

#[test]
fn ltrim_message_content() {
    let diags = check("SELECT LTRIM(name) FROM t");
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("LTRIM"));
}

#[test]
fn rtrim_message_content() {
    let diags = check("SELECT RTRIM(name) FROM t");
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("RTRIM"));
}

/// Check the way a user of this dialect would.
fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert_eq!(ctx.parse_errors, Vec::<String>::new(), "{sql}");
    PreferAnsiTrim.check(&ctx)
}

#[test]
fn message_keeps_the_side_and_the_characters() {
    for (call, standard) in [
        ("LTRIM(name, 'x')", "use TRIM(LEADING 'x' FROM name) for"),
        ("rtrim(name, 'x')", "use TRIM(TRAILING 'x' FROM name) for"),
        ("LTRIM(name)", "use TRIM(LEADING ' ' FROM name) for"),
        (
            "RTRIM( f(a, b) )",
            "use TRIM(TRAILING ' ' FROM f(a, b)) for",
        ),
        ("LTRIM(a\n  || b)", "use TRIM(LEADING ' ' FROM a || b) for"),
    ] {
        let sql = format!("SELECT {call} FROM users;");
        for diags in [check(&sql), check_in("postgres", &sql)] {
            assert_eq!(diags.len(), 1, "{sql}");
            assert!(diags[0].message.contains(standard), "{}", diags[0].message);
        }
    }
}

#[test]
fn silent_where_the_standard_form_is_missing() {
    for dialect in ["bigquery", "snowflake"] {
        assert!(check_in(dialect, "SELECT LTRIM(name, 'x') FROM users").is_empty());
    }
}
