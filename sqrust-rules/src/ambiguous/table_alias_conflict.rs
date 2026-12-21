use super::{diagnostics, relation_name, relations};
use crate::tree::{Node, Tree};
use sqlparser::ast::{Ident, Select};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::collections::HashMap;

pub struct TableAliasConflict;

impl Rule for TableAliasConflict {
    fn name(&self) -> &'static str {
        "Ambiguous/TableAliasConflict"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let Node::From(select) = node else { return };
            for name in repeated_names(select) {
                let message = format!(
                    "Table alias '{}' is used more than once in this FROM clause",
                    name.value.to_ascii_lowercase()
                );
                found.push((tree.offset(name.span).unwrap_or(at), message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// The second occurrence of each name that more than one relation has.
fn repeated_names(select: &Select) -> Vec<&Ident> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let is_second = |name: &&Ident| {
        let count = seen.entry(name.value.to_ascii_lowercase()).or_default();
        *count += 1;
        *count == 2
    };
    relations(select)
        .filter_map(relation_name)
        .filter(is_second)
        .collect()
}
