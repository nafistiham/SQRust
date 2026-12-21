use super::{diagnostics, is_named, parts};
use crate::tree::{Node, Tree};
use sqlparser::ast::Expr;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct NonDeterministicGroupBy;

const NON_DETERMINISTIC: &[&str] = &[
    "RAND",
    "RANDOM",
    "UUID",
    "UUID4",
    "NEWID",
    "GEN_RANDOM_UUID",
    "SYS_GUID",
];

const MESSAGE: &str = "Non-deterministic function in GROUP BY makes grouping unpredictable";

impl Rule for NonDeterministicGroupBy {
    fn name(&self) -> &'static str {
        "Ambiguous/NonDeterministicGroupBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let Node::GroupBy(item) = node else { return };
            for part in parts(item) {
                let Expr::Function(function) = part else {
                    continue;
                };
                if NON_DETERMINISTIC
                    .iter()
                    .any(|name| is_named(function, name))
                {
                    let name = function.name.0.last();
                    let offset = name.and_then(|name| tree.offset(name.span));
                    found.push((offset.unwrap_or(at), MESSAGE.to_string()));
                }
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}
