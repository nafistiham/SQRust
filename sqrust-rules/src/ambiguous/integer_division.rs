use super::{diagnostics, is_dialect};
use crate::tree::{Node, Tree};
use sqlparser::ast::{BinaryOperator, Expr, Value};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct IntegerDivision;

/// Dialects where `1 / 4` is 0.25.
const DIVIDE_EXACTLY: &[&str] = &["bigquery", "snowflake", "duckdb", "mysql"];

impl Rule for IntegerDivision {
    fn name(&self) -> &'static str {
        "Ambiguous/IntegerDivision"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if is_dialect(ctx, DIVIDE_EXACTLY) {
            return Vec::new();
        }
        let mut found = Vec::new();
        Tree::new(ctx).walk(|node, at| {
            let Node::Expr(expr) = node else { return };
            if let Some((left, right)) = divided_integers(expr) {
                let message = format!(
                    "Integer division {left} / {right} truncates towards zero \
                     — use CAST(expr AS FLOAT) or add .0 to a literal for decimal division"
                );
                found.push((at, message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

fn divided_integers(expr: &Expr) -> Option<(&str, &str)> {
    match expr {
        Expr::BinaryOp {
            left,
            op: BinaryOperator::Divide,
            right,
        } => Some((integer(left)?, integer(right)?)),
        _ => None,
    }
}

fn integer(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Value(Value::Number(number, _)) if !number.contains('.') => Some(number),
        _ => None,
    }
}
