use super::{name_position, visit_expr, visit_query};
use sqlparser::ast::{Expr, Statement};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct NonDeterministicFunction;

/// Function names (uppercased) that are considered non-deterministic.
const NON_DETERMINISTIC: &[&str] = &[
    "RAND",
    "RANDOM",
    "UUID",
    "NEWID",
    "NEWSEQUENTIALID",
    "GEN_RANDOM_UUID",
];

impl Rule for NonDeterministicFunction {
    fn name(&self) -> &'static str {
        "Lint/NonDeterministicFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse — AST may be incomplete.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            visit_statement(stmt, &mut |expr| diags.extend(check_expr(ctx, expr)));
        }
        diags
    }
}

/// Calls `visit` for every expression that is evaluated for a query or a change
/// of rows. A default such as `id UUID DEFAULT gen_random_uuid()` is not.
fn visit_statement(stmt: &Statement, visit: &mut dyn FnMut(&Expr)) {
    match stmt {
        Statement::Query(query) => visit_query(query, visit),
        Statement::Insert(insert) => {
            if let Some(query) = &insert.source {
                visit_query(query, visit);
            }
        }
        Statement::Update {
            selection,
            assignments,
            ..
        } => {
            let values = assignments.iter().map(|assignment| &assignment.value);
            for expr in values.chain(selection) {
                visit_expr(expr, visit);
            }
        }
        Statement::Delete(delete) => {
            if let Some(expr) = &delete.selection {
                visit_expr(expr, visit);
            }
        }
        _ => {}
    }
}

fn check_expr(ctx: &FileContext, expr: &Expr) -> Option<Diagnostic> {
    let Expr::Function(function) = expr else {
        return None;
    };
    // The last part, since a call can be qualified with a schema.
    let name = function.name.0.last()?.value.to_ascii_uppercase();
    if !NON_DETERMINISTIC.contains(&name.as_str()) {
        return None;
    }
    let (line, col) = name_position(ctx, &function.name.0);
    Some(Diagnostic {
        rule: "Lint/NonDeterministicFunction",
        message: format!(
            "Non-deterministic function {name}() produces different results on each call"
        ),
        line,
        col,
    })
}
