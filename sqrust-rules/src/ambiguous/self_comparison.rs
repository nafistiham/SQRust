use super::{diagnostics, is_comparison};
use crate::tree::{Node, Tree};
use sqlparser::ast::{BinaryOperator, Expr, Ident};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelfComparison;

impl Rule for SelfComparison {
    fn name(&self) -> &'static str {
        "Ambiguous/SelfComparison"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let Node::Expr(Expr::BinaryOp { left, op, right }) = node else {
                return;
            };
            let names = column(left);
            if !is_comparison(op) || names.is_empty() || !is_same(names, column(right)) {
                return;
            }
            let parts: Vec<&str> = names.iter().map(|name| name.value.as_str()).collect();
            let message = format!(
                "Expression compares '{}' to itself; this is always {} or NULL",
                parts.join("."),
                result(op)
            );
            found.push((tree.offset(names[0].span).unwrap_or(at), message));
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// The parts of a column's name, which may be in parentheses. Empty for any
/// other expression.
fn column(mut expr: &Expr) -> &[Ident] {
    while let Expr::Nested(inner) = expr {
        expr = inner;
    }
    match expr {
        Expr::Identifier(name) => std::slice::from_ref(name),
        Expr::CompoundIdentifier(names) => names,
        _ => &[],
    }
}

fn is_same(a: &[Ident], b: &[Ident]) -> bool {
    let mut pairs = a.iter().zip(b);
    a.len() == b.len() && pairs.all(|(a, b)| a.value.eq_ignore_ascii_case(&b.value))
}

/// What comparing a value to itself gives, unless it is NULL.
fn result(op: &BinaryOperator) -> &'static str {
    match op {
        BinaryOperator::Eq | BinaryOperator::LtEq | BinaryOperator::GtEq => "TRUE",
        _ => "FALSE",
    }
}
