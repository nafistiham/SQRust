use super::wildcard_in_union::wildcard_position;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{Query, SetExpr, Statement, TableFactor};

pub struct SelectStarInCTE;

impl Rule for SelectStarInCTE {
    fn name(&self) -> &'static str {
        "Structure/SelectStarInCTE"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query_for_cte_stars(query, self.name(), &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

/// Walk the query. If it has a WITH clause, check each CTE body for SELECT *.
/// The main query body is NOT checked — only CTE bodies.
fn check_query_for_cte_stars(
    query: &Query,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            let cte_name = cte.alias.name.value.as_str();
            check_set_expr_for_stars(&cte.query.body, cte_name, rule, diags);

            // Also recurse into nested CTEs inside this CTE's query.
            if let Some(inner_with) = &cte.query.with {
                for inner_cte in &inner_with.cte_tables {
                    let inner_name = inner_cte.alias.name.value.as_str();
                    check_set_expr_for_stars(
                        &inner_cte.query.body,
                        inner_name,
                        rule,
                        diags,
                    );
                }
            }
        }
    }

    // Recurse into the main query body only to find nested subqueries that
    // themselves contain CTEs (e.g. a derived table that uses WITH).
    check_set_expr_for_nested_ctes(&query.body, rule, diags);
}

/// Walk a SetExpr checking it (as a CTE body) for SELECT * at any level.
fn check_set_expr_for_stars(
    body: &SetExpr,
    cte_name: &str,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    match body {
        SetExpr::Select(sel) => {
            // Check the projection list for wildcards.
            if let Some((line, col)) = wildcard_position(sel) {
                diags.push(Diagnostic {
                    rule,
                    message: format!(
                        "SELECT * inside CTE '{cte_name}' \
                         — explicitly list columns in CTE definitions \
                         for documentation and refactoring safety"
                    ),
                    line,
                    col,
                });
            }

            // Recurse into subqueries in the FROM clause.
            for twj in &sel.from {
                check_table_factor_for_stars(&twj.relation, cte_name, rule, diags);
                for join in &twj.joins {
                    check_table_factor_for_stars(
                        &join.relation,
                        cte_name,
                        rule,
                        diags,
                    );
                }
            }
        }
        SetExpr::Query(inner) => {
            check_set_expr_for_stars(&inner.body, cte_name, rule, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr_for_stars(left, cte_name, rule, diags);
            check_set_expr_for_stars(right, cte_name, rule, diags);
        }
        _ => {}
    }
}

/// Walk a SetExpr that is part of the MAIN query body, looking only for nested
/// subqueries that themselves introduce CTEs. CTE bodies inside those nested
/// subqueries are also checked.
fn check_set_expr_for_nested_ctes(
    body: &SetExpr,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    match body {
        SetExpr::Select(sel) => {
            for twj in &sel.from {
                check_table_factor_for_nested_ctes(&twj.relation, rule, diags);
                for join in &twj.joins {
                    check_table_factor_for_nested_ctes(
                        &join.relation,
                        rule,
                        diags,
                    );
                }
            }
        }
        SetExpr::Query(inner) => {
            check_query_for_cte_stars(inner, rule, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr_for_nested_ctes(left, rule, diags);
            check_set_expr_for_nested_ctes(right, rule, diags);
        }
        _ => {}
    }
}

fn check_table_factor_for_stars(
    tf: &TableFactor,
    cte_name: &str,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_set_expr_for_stars(&subquery.body, cte_name, rule, diags);
    }
}

fn check_table_factor_for_nested_ctes(
    tf: &TableFactor,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query_for_cte_stars(subquery, rule, diags);
    }
}
