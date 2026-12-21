use super::diagnostics;
use crate::tree::{Node, Tree};
use sqlparser::ast::{Expr, Ident, SelectItem};
use sqrust_core::{Diagnostic, FileContext, Rule};
use std::collections::HashMap;

pub struct ColumnNameConflict;

impl Rule for ColumnNameConflict {
    fn name(&self) -> &'static str {
        "Ambiguous/ColumnNameConflict"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let Node::Select(select) = node else { return };
            for name in repeated_names(&select.projection) {
                let message = format!(
                    "Column name '{}' appears more than once in SELECT list",
                    name.value.to_ascii_lowercase()
                );
                found.push((tree.offset(name.span).unwrap_or(at), message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// The second occurrence of each name that a select list gives to more than one
/// column.
fn repeated_names(projection: &[SelectItem]) -> Vec<&Ident> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    let is_second = |name: &&Ident| {
        let count = seen.entry(name.value.to_ascii_lowercase()).or_default();
        *count += 1;
        *count == 2
    };
    projection
        .iter()
        .filter_map(output_name)
        .filter(is_second)
        .collect()
}

/// The name of the column that an item makes, if it is written in the query.
fn output_name(item: &SelectItem) -> Option<&Ident> {
    match item {
        SelectItem::ExprWithAlias { alias, .. } => Some(alias),
        SelectItem::UnnamedExpr(Expr::Identifier(name)) => Some(name),
        SelectItem::UnnamedExpr(Expr::CompoundIdentifier(names)) => names.last(),
        _ => None,
    }
}
