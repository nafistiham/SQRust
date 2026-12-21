use super::keyword_before;
use sqlparser::ast::{Query, SetExpr, Spanned, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UpdateWithoutWhere;

impl Rule for UpdateWithoutWhere {
    fn name(&self) -> &'static str {
        "Lint/UpdateWithoutWhere"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse — AST may be incomplete.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            check_statement(stmt, ctx, &mut diags);
        }
        diags
    }
}

fn check_statement(stmt: &Statement, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match stmt {
        Statement::Update {
            selection: None, ..
        } => {
            let (line, col) = keyword_before(ctx, "UPDATE", stmt.span().start);
            diags.push(Diagnostic {
                rule: "Lint/UpdateWithoutWhere",
                message: "UPDATE without WHERE clause will update all rows".to_string(),
                line,
                col,
            });
        }
        Statement::Query(query) => check_query(query, ctx, diags),
        _ => {}
    }
}

/// `WITH x AS (...) UPDATE ...` is a query to the parser, and PostgreSQL allows
/// an `UPDATE` inside a CTE as well.
fn check_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    for cte in query.with.iter().flat_map(|with| &with.cte_tables) {
        check_query(&cte.query, ctx, diags);
    }
    match query.body.as_ref() {
        SetExpr::Update(stmt) => check_statement(stmt, ctx, diags),
        SetExpr::Query(inner) => check_query(inner, ctx, diags),
        _ => {}
    }
}
