use super::{relation_name, relations, report_nodes};
use crate::tree::Node;
use sqlparser::ast::{Select, TableFactor};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ImplicitCrossJoin;

const MESSAGE: &str = "Implicit cross join from comma-separated tables; use explicit JOIN syntax";

impl Rule for ImplicitCrossJoin {
    fn name(&self) -> &'static str {
        "Ambiguous/ImplicitCrossJoin"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(
            ctx,
            self.name(),
            MESSAGE,
            |node| matches!(node, Node::From(select) if joins_by_comma(select)),
        )
    }
}

/// True for `FROM a, b`, but not for `FROM a, UNNEST(a.items)`.
pub(super) fn joins_by_comma(select: &Select) -> bool {
    let mut others = select.from.iter().skip(1);
    others.any(|tables| !is_correlated(&tables.relation, select))
}

/// True for a relation that is worked out for each row of the ones before it,
/// such as `UNNEST(t.items)`, or plain `t.items` in BigQuery. Joining one of
/// those is no cross join, although it has no condition.
pub(super) fn is_correlated(relation: &TableFactor, select: &Select) -> bool {
    match relation {
        TableFactor::Table { args: Some(_), .. }
        | TableFactor::TableFunction { .. }
        | TableFactor::Function { .. }
        | TableFactor::UNNEST { .. }
        | TableFactor::JsonTable { .. }
        | TableFactor::OpenJsonTable { .. } => true,
        TableFactor::Derived { lateral, .. } => *lateral,
        TableFactor::Table { name, .. } => match name.0.as_slice() {
            [table, _, ..] => relations(select)
                .filter(|other| !std::ptr::eq(*other, relation))
                .filter_map(relation_name)
                .any(|other| other.value.eq_ignore_ascii_case(&table.value)),
            _ => false,
        },
        _ => false,
    }
}
