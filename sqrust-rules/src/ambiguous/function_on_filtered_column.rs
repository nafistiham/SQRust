use super::{diagnostics, is_comparison, is_dialect};
use crate::tree::{arguments, join_condition, Node, Tree};
use sqlparser::ast::{Expr, Function};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct FunctionOnFilteredColumn;

const MESSAGE: &str = "Function applied to column in WHERE/JOIN prevents index usage: \
     use a computed column or rewrite the condition";

impl Rule for FunctionOnFilteredColumn {
    fn name(&self) -> &'static str {
        "Ambiguous/FunctionOnFilteredColumn"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // They have no indexes to lose.
        if is_dialect(ctx, &["bigquery", "snowflake"]) {
            return Vec::new();
        }
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let condition = match node {
                Node::Select(select) => select.selection.as_ref(),
                Node::Join(join, _) => join_condition(join),
                _ => None,
            };
            let mut functions = Vec::new();
            if let Some(condition) = condition {
                collect_filters(condition, &mut functions);
            }
            for function in functions {
                let name = function.name.0.last();
                let offset = name.and_then(|name| tree.offset(name.span));
                found.push((offset.unwrap_or(at), MESSAGE.to_string()));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// Collect the functions of a bare column whose result a condition compares.
fn collect_filters<'a>(condition: &'a Expr, functions: &mut Vec<&'a Function>) {
    match condition {
        Expr::BinaryOp { left, op, right } if is_comparison(op) => {
            functions.extend([left, right].into_iter().filter_map(|side| of_column(side)));
        }
        Expr::BinaryOp { left, right, .. } => {
            collect_filters(left, functions);
            collect_filters(right, functions);
        }
        Expr::Nested(inner) | Expr::UnaryOp { expr: inner, .. } => {
            collect_filters(inner, functions);
        }
        _ => {}
    }
}

/// The function, if its only argument is a column.
fn of_column(expr: &Expr) -> Option<&Function> {
    let Expr::Function(function) = expr else {
        return None;
    };
    let mut arguments = arguments(function);
    let is_column = matches!(
        arguments.next(),
        Some(Expr::Identifier(_) | Expr::CompoundIdentifier(_))
    );
    (is_column && arguments.next().is_none()).then_some(function)
}
