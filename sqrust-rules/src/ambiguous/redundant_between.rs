use super::diagnostics;
use crate::tree::{Node, Tree};
use sqlparser::ast::{Expr, Value};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct RedundantBetween;

impl Rule for RedundantBetween {
    fn name(&self) -> &'static str {
        "Ambiguous/RedundantBetween"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        Tree::new(ctx).walk(|node, at| {
            let Node::Expr(Expr::Between {
                negated, low, high, ..
            }) = node
            else {
                return;
            };
            if is_simple(low) && low == high {
                let message = if *negated {
                    "NOT BETWEEN with identical bounds; use != instead"
                } else {
                    "BETWEEN with identical bounds; use = instead"
                };
                found.push((at, message.to_string()));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// True for a bound that has the same value wherever it is written.
fn is_simple(bound: &Expr) -> bool {
    matches!(
        bound,
        Expr::Value(Value::Number(..) | Value::SingleQuotedString(_) | Value::Boolean(_))
            | Expr::Identifier(_)
    )
}
