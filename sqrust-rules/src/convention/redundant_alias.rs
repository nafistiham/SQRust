use sqlparser::ast::{Expr, Ident, Query, SelectItem, SetExpr, Statement, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct RedundantAlias;

impl Rule for RedundantAlias {
    fn name(&self) -> &'static str {
        "Convention/RedundantAlias"
    }

    /// `Lint/SelfAlias` reports the same.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, &mut diags);
            }
        }
        diags
    }
}

fn check_query(query: &Query, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, diags);
        }
    }
    check_set_expr(&query.body, diags);
}

fn check_set_expr(expr: &SetExpr, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            for item in &sel.projection {
                if let SelectItem::ExprWithAlias { expr, alias } = item {
                    if column_name(expr).is_some_and(|column| is_same_name(column, alias)) {
                        let start = alias.span.start;
                        diags.push(Diagnostic {
                            rule: "Convention/RedundantAlias",
                            message: format!(
                                "Column alias '{}' is identical to the column name — alias is redundant",
                                alias.value
                            ),
                            line: start.line as usize,
                            col: start.column as usize,
                        });
                    }
                }
            }

            // Recurse into subqueries in the FROM clause.
            for table in &sel.from {
                check_table_factor(&table.relation, diags);
                for join in &table.joins {
                    check_table_factor(&join.relation, diags);
                }
            }
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, diags);
            check_set_expr(right, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, diags);
        }
        _ => {}
    }
}

fn check_table_factor(tf: &TableFactor, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, diags);
    }
}

/// The column that `expr` is, without its table, or `None` if it's more than
/// that.
fn column_name(expr: &Expr) -> Option<&Ident> {
    match expr {
        Expr::Identifier(ident) => Some(ident),
        Expr::CompoundIdentifier(parts) => parts.last(),
        _ => None,
    }
}

/// Quotes keep the case of a name, so `id AS "ID"` and `"ID" AS id` can rename
/// the column.
fn is_same_name(column: &Ident, alias: &Ident) -> bool {
    match (column.quote_style, alias.quote_style) {
        (None, None) => column.value.eq_ignore_ascii_case(&alias.value),
        (Some(_), Some(_)) => column.value == alias.value,
        _ => false,
    }
}
