use sqrust_core::FileContext;
use sqrust_core::Rule;
use sqrust_rules::structure::union_column_alias::UnionColumnAlias;

fn ctx(src: &str) -> FileContext {
    FileContext::from_source(src, "test.sql")
}

fn check(sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let c = ctx(sql);
    UnionColumnAlias.check(&c)
}

// ── rule name ─────────────────────────────────────────────────────────────────

#[test]
fn rule_name_is_correct() {
    assert_eq!(UnionColumnAlias.name(), "Structure/UnionColumnAlias");
}

// ── alias in non-first UNION branch ──────────────────────────────────────────

#[test]
fn alias_in_second_union_branch_violation() {
    // 'y' is defined in the second branch — it is silently ignored by the DB
    let diags = check(
        "SELECT a AS x FROM t1 UNION SELECT b AS y FROM t2",
    );
    assert_eq!(diags.len(), 1);
}

// ── alias only in first branch — no violation ─────────────────────────────────

#[test]
fn alias_only_in_first_branch_no_violation() {
    let diags = check(
        "SELECT a AS x FROM t1 UNION SELECT b FROM t2",
    );
    assert!(diags.is_empty());
}

// ── no aliases anywhere ───────────────────────────────────────────────────────

#[test]
fn no_aliases_no_violation() {
    let diags = check(
        "SELECT a FROM t1 UNION SELECT b FROM t2",
    );
    assert!(diags.is_empty());
}

// ── UNION ALL also triggers ───────────────────────────────────────────────────

#[test]
fn union_all_violation() {
    let diags = check(
        "SELECT a FROM t1 UNION ALL SELECT b AS alias FROM t2",
    );
    assert_eq!(diags.len(), 1);
}

// ── three-way UNION — second and third branches both have aliases ─────────────

#[test]
fn three_way_union_violation() {
    let diags = check(
        "SELECT a FROM t1 UNION SELECT b AS y FROM t2 UNION SELECT c AS z FROM t3",
    );
    // Both second and third branches have aliases — expect 2 violations.
    assert_eq!(diags.len(), 2);
}

// ── empty file ────────────────────────────────────────────────────────────────

#[test]
fn empty_file_no_violation() {
    let diags = check("");
    assert!(diags.is_empty());
}

// ── parse error returns no violations ─────────────────────────────────────────

#[test]
fn parse_error_no_violation() {
    let c = ctx("UNION ALL SELECT FROM WHERE ORDER BY BROKEN ##");
    if !c.parse_errors.is_empty() {
        let diags = UnionColumnAlias.check(&c);
        assert!(diags.is_empty());
    }
}

// ── INTERSECT — do not flag ───────────────────────────────────────────────────

#[test]
fn intersect_no_violation() {
    let diags = check(
        "SELECT a FROM t1 INTERSECT SELECT b AS y FROM t2",
    );
    assert!(diags.is_empty());
}

// ── EXCEPT — do not flag ──────────────────────────────────────────────────────

#[test]
fn except_no_violation() {
    let diags = check(
        "SELECT a FROM t1 EXCEPT SELECT b AS y FROM t2",
    );
    assert!(diags.is_empty());
}

// ── alias in both first and second branches ───────────────────────────────────

#[test]
fn alias_in_both_branches_violation() {
    // First branch alias is fine, second branch alias is flagged.
    let diags = check(
        "SELECT a AS x FROM t1 UNION SELECT b AS y FROM t2",
    );
    assert_eq!(diags.len(), 1);
    assert!(diags[0].message.contains("ignored"));
}

// ── no UNION — plain SELECT ───────────────────────────────────────────────────

#[test]
fn no_union_no_violation() {
    let diags = check(
        "SELECT a AS x, b AS y FROM t",
    );
    assert!(diags.is_empty());
}

// ── first branch alias — no violation ────────────────────────────────────────

#[test]
fn first_branch_alias_no_violation() {
    let diags = check(
        "SELECT a AS col1, b AS col2 FROM t1 UNION SELECT c, d FROM t2",
    );
    assert!(diags.is_empty());
}

// ── multiple aliases in single non-first branch ───────────────────────────────

#[test]
fn multiple_aliases_in_non_first_branch() {
    let diags = check(
        "SELECT a, b FROM t1 UNION SELECT c AS x, d AS y FROM t2",
    );
    // Two aliases in the second branch — two violations.
    assert_eq!(diags.len(), 2);
}

// ── by dialect ───────────────────────────────────────────────────────────────

fn check_in(dialect: &str, sql: &str) -> Vec<sqrust_core::Diagnostic> {
    let ctx = FileContext::from_source_with_dialect(sql, "test.sql", Some(dialect));
    assert!(ctx.parse_errors.is_empty(), "{:?}", ctx.parse_errors);
    UnionColumnAlias.check(&ctx)
}

#[test]
fn union_by_name_no_violation() {
    for quantifier in ["BY NAME", "ALL BY NAME", "DISTINCT BY NAME"] {
        let sql = format!("SELECT 1 AS x UNION {quantifier} SELECT 2 AS y;");
        assert!(check_in("duckdb", &sql).is_empty(), "{sql}");
    }
}

#[test]
fn union_by_name_inside_a_branch_keeps_its_aliases() {
    let sql = "SELECT 1 AS x UNION ALL (SELECT 2 AS y UNION ALL BY NAME SELECT 3 AS y)";
    assert!(check_in("duckdb", sql).is_empty());
    let sql = "SELECT 1 AS x UNION ALL SELECT 2 AS y UNION ALL BY NAME SELECT 3 AS x";
    let diags = check_in("duckdb", sql);
    assert_eq!(diags.len(), 1);
    assert_eq!((diags[0].line, diags[0].col), (1, 37));
}

#[test]
fn position_is_the_alias() {
    let sql = "SELECT 1 AS x UNION ALL SELECT 2 AS x, 3 AS \"Long Alias\";\n\
               SELECT 'a' AS 'x' UNION\nSELECT 'x' AS 'x'";
    let positions: Vec<_> = check(sql).iter().map(|d| (d.line, d.col)).collect();
    assert_eq!(positions, [(1, 37), (1, 45), (3, 15)]);
}
