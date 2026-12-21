use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::ambiguous::mixed_join_types::MixedJoinTypes;

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source(sql, "test.sql");
    MixedJoinTypes.check(&ctx)
}

#[test]
fn rule_name_is_correct() {
    assert_eq!(MixedJoinTypes.name(), "Ambiguous/MixedJoinTypes");
}

#[test]
fn parse_error_returns_no_violations() {
    let ctx = FileContext::from_source("SELECTT INVALID GARBAGE @@##", "test.sql");
    if !ctx.parse_errors.is_empty() {
        let diags = MixedJoinTypes.check(&ctx);
        assert!(diags.is_empty());
    }
}

#[test]
fn inner_and_left_join_no_violation() {
    let sql = "SELECT * FROM t1 INNER JOIN t2 ON t1.id = t2.id LEFT JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn inner_and_right_join_no_violation() {
    let sql = "SELECT * FROM t1 INNER JOIN t2 ON t1.id = t2.id RIGHT JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn inner_and_full_outer_join_no_violation() {
    let sql = "SELECT * FROM t1 INNER JOIN t2 ON t1.id = t2.id FULL OUTER JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn only_inner_joins_no_violation() {
    let sql = "SELECT * FROM t1 INNER JOIN t2 ON t1.id = t2.id INNER JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn only_left_joins_no_violation() {
    let sql = "SELECT * FROM t1 LEFT JOIN t2 ON t1.id = t2.id LEFT JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn only_right_joins_no_violation() {
    let sql = "SELECT * FROM t1 RIGHT JOIN t2 ON t1.id = t2.id RIGHT JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn cross_join_and_left_join_no_violation() {
    let sql = "SELECT * FROM t1 CROSS JOIN t2 LEFT JOIN t3 ON t1.id = t3.id";
    let diags = check(sql);
    assert!(diags.is_empty());
}

#[test]
fn three_inner_one_left_and_a_comma_one_violation() {
    let sql = concat!(
        "SELECT * FROM t1 ",
        "INNER JOIN t2 ON t1.id = t2.id ",
        "INNER JOIN t3 ON t1.id = t3.id ",
        "INNER JOIN t4 ON t1.id = t4.id ",
        "LEFT JOIN t5 ON t1.id = t5.id, t6"
    );
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn no_joins_no_violation() {
    let diags = check("SELECT * FROM t1");
    assert!(diags.is_empty());
}

#[test]
fn message_contains_join() {
    let sql = "SELECT * FROM t1, t2 LEFT JOIN t3 ON t2.id = t3.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(
        diags[0].message.to_ascii_uppercase().contains("JOIN"),
        "message should mention JOIN, got: {}",
        diags[0].message
    );
}

#[test]
fn line_col_nonzero() {
    let sql = "SELECT * FROM t1, t2 LEFT JOIN t3 ON t2.id = t3.id";
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
    assert!(diags[0].line >= 1);
    assert!(diags[0].col >= 1);
}

#[test]
fn subquery_with_mixed_joins_violation() {
    // Mixing in a subquery is also flagged
    let sql = concat!(
        "SELECT * FROM (",
        "  SELECT * FROM t1 ",
        "  INNER JOIN t2 ON t1.id = t2.id, t3",
        ") sub"
    );
    let diags = check(sql);
    assert_eq!(diags.len(), 1);
}

#[test]
fn views_new_tables_and_inserts_are_checked() {
    let query = "SELECT a FROM t, u JOIN v ON u.id = v.id";
    for start in [
        "",
        "CREATE VIEW v AS ",
        "CREATE TABLE v AS ",
        "INSERT INTO v ",
    ] {
        assert_eq!(check(&format!("{start}{query}")).len(), 1, "{start}");
    }
}

#[test]
fn position_is_that_of_the_offending_part() {
    let diags = check("SELECT a FROM t;\nSELECT a FROM t, u JOIN v ON u.id = v.id");
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (2, 10));
}

#[test]
fn only_commas_or_only_joins_is_fine() {
    let queries = [
        "SELECT a FROM t, u WHERE t.id = u.id",
        "SELECT a FROM t, UNNEST(t.b) AS b LEFT JOIN u ON u.id = b",
    ];
    for sql in queries {
        assert!(check(sql).is_empty(), "{sql}");
    }
}

#[test]
fn a_comma_before_or_after_a_join_is_reported() {
    let queries = [
        "SELECT a FROM t, u JOIN v ON u.id = v.id",
        "SELECT a FROM t JOIN u ON t.id = u.id, v",
        "SELECT a FROM t, u CROSS JOIN v",
    ];
    for sql in queries {
        assert_eq!(check(sql).len(), 1, "{sql}");
    }
}
