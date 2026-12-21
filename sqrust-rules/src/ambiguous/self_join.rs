use super::{diagnostics, relation_name, relations};
use crate::tree::{Node, Tree};
use sqlparser::ast::{Select, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::collections::HashMap;

pub struct SelfJoin;

impl Rule for SelfJoin {
    fn name(&self) -> &'static str {
        "Ambiguous/SelfJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let Node::From(select) = node else { return };
            for relation in repeated_tables(select) {
                let TableFactor::Table { name, .. } = relation else {
                    continue;
                };
                let Some(table) = name.0.last() else { continue };
                let message = format!(
                    "Table '{}' is joined to itself without distinct aliases",
                    table.value.to_ascii_lowercase()
                );
                found.push((tree.offset(name.0[0].span).unwrap_or(at), message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// The second occurrence of each table that a SELECT reads from more than once
/// under the same name.
fn repeated_tables(select: &Select) -> Vec<&TableFactor> {
    let mut seen: HashMap<(String, String), usize> = HashMap::new();
    let is_second = |relation: &&TableFactor| {
        let (TableFactor::Table { name, .. }, Some(alias)) = (relation, relation_name(relation))
        else {
            return false;
        };
        let key = (name.to_string().to_lowercase(), alias.value.to_lowercase());
        let count = seen.entry(key).or_default();
        *count += 1;
        *count == 2
    };
    relations(select).filter(is_second).collect()
}
