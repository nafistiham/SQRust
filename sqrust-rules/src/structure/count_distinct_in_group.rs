use super::start_of;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{
    DuplicateTreatment, Expr, FunctionArg, FunctionArgExpr, FunctionArguments, GroupByExpr, Query,
    Select, SelectItem, SetExpr, Spanned, Statement, TableFactor,
};

pub struct CountDistinctInGroup;

impl Rule for CountDistinctInGroup {
    fn name(&self) -> &'static str {
        "Structure/CountDistinctInGroup"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, self.name(), &mut diags);
            }
        }
        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(
    query: &Query,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, rule, diags);
        }
    }
    check_set_expr(&query.body, rule, diags);
}

fn check_set_expr(
    expr: &SetExpr,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, rule, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, rule, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, rule, diags);
            check_set_expr(right, rule, diags);
        }
        _ => {}
    }
}

fn check_select(
    sel: &Select,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    // Collect GROUP BY column names (case-insensitive).
    let group_by_cols = collect_group_by_cols(sel);

    if !group_by_cols.is_empty() {
        // Walk the projection looking for COUNT(DISTINCT <ident>) where <ident>
        // is also in GROUP BY.
        for item in &sel.projection {
            let expr = match item {
                SelectItem::UnnamedExpr(e) => e,
                SelectItem::ExprWithAlias { expr: e, .. } => e,
                _ => continue,
            };

            if let Some(col) = count_distinct_col(expr) {
                let col_upper = col.to_ascii_uppercase();
                if group_by_cols.iter().any(|g| g.to_ascii_uppercase() == col_upper) {
                    let (line, col_pos) = start_of(expr.span()).unwrap_or((1, 1));
                    diags.push(Diagnostic {
                        rule,
                        message: format!(
                            "COUNT(DISTINCT {col}) with GROUP BY {col} is redundant \
                             — after grouping by {col}, each group has at most one distinct value"
                        ),
                        line,
                        col: col_pos,
                    });
                }
            }
        }
    }

    // Recurse into subqueries in FROM.
    for table_with_joins in &sel.from {
        recurse_table_factor(&table_with_joins.relation, rule, diags);
        for join in &table_with_joins.joins {
            recurse_table_factor(&join.relation, rule, diags);
        }
    }
}

fn recurse_table_factor(
    tf: &TableFactor,
    rule: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, rule, diags);
    }
}

// ── helpers ───────────────────────────────────────────────────────────────────

/// Collect all simple identifier names from the GROUP BY clause.
fn collect_group_by_cols(sel: &Select) -> Vec<String> {
    if let GroupByExpr::Expressions(exprs, _) = &sel.group_by {
        exprs
            .iter()
            .filter_map(|e| {
                if let Expr::Identifier(ident) = e {
                    Some(ident.value.clone())
                } else {
                    None
                }
            })
            .collect()
    } else {
        Vec::new()
    }
}

/// If `expr` is `COUNT(DISTINCT <simple_ident>)`, return the identifier name.
/// Returns `None` for any other expression.
fn count_distinct_col(expr: &Expr) -> Option<String> {
    if let Expr::Function(func) = expr {
        let func_name = func
            .name
            .0
            .last()
            .map(|ident| ident.value.to_ascii_uppercase())
            .unwrap_or_default();

        // A window counts across the groups, not inside one.
        if func_name != "COUNT" || func.over.is_some() {
            return None;
        }

        if let FunctionArguments::List(arg_list) = &func.args {
            if arg_list.duplicate_treatment == Some(DuplicateTreatment::Distinct) {
                // Exactly one argument that is a simple identifier.
                if arg_list.args.len() == 1 {
                    if let FunctionArg::Unnamed(FunctionArgExpr::Expr(Expr::Identifier(ident))) =
                        &arg_list.args[0]
                    {
                        return Some(ident.value.clone());
                    }
                }
            }
        }
    }
    None
}
