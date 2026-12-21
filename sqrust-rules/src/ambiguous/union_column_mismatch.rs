use super::diagnostics;
use crate::tree::{Node, Tree};
use sqlparser::ast::{Select, SelectItem, SetExpr};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UnionColumnMismatch;

impl Rule for UnionColumnMismatch {
    fn name(&self) -> &'static str {
        "Ambiguous/UnionColumnMismatch"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let mut found = Vec::new();
        let tree = Tree::new(ctx);
        tree.walk(|node, at| {
            let Node::Query(query) = node else { return };
            if !matches!(query.body.as_ref(), SetExpr::SetOperation { .. }) {
                return;
            }
            let branches = countable_branches(&query.body);
            let Some(expected) = branches.first().map(|first| first.projection.len()) else {
                return;
            };
            let mismatch = branches
                .iter()
                .find(|branch| branch.projection.len() != expected);
            if let Some(branch) = mismatch {
                let message = format!(
                    "UNION branch has {} columns but expected {expected}",
                    branch.projection.len()
                );
                let offset = tree.offset(branch.select_token.0.span);
                found.push((offset.unwrap_or(at), message));
            }
        });
        diagnostics(ctx, self.name(), found)
    }
}

/// The SELECTs that a set operation combines, in the order of the text, without
/// those whose number of columns is hidden behind a `*`.
fn countable_branches(body: &SetExpr) -> Vec<&Select> {
    let mut branches = Vec::new();
    let mut open = vec![body];
    while let Some(body) = open.pop() {
        match body {
            SetExpr::Select(select) if !has_wildcard(select) => branches.push(select.as_ref()),
            SetExpr::SetOperation { left, right, .. } => {
                open.extend([right, left].map(Box::as_ref))
            }
            SetExpr::Query(query) => open.push(&query.body),
            _ => {}
        }
    }
    branches
}

fn has_wildcard(select: &Select) -> bool {
    select.projection.iter().any(|item| {
        matches!(
            item,
            SelectItem::Wildcard(_) | SelectItem::QualifiedWildcard(..)
        )
    })
}
