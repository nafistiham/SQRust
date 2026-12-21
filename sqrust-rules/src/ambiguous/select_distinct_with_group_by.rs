use super::report_nodes;
use super::select_distinct_order_by::selects;
use crate::tree::Node;
use sqlparser::ast::{Distinct, Expr, GroupByExpr, Select, SelectItem, Value};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelectDistinctWithGroupBy;

const MESSAGE: &str = "SELECT DISTINCT with GROUP BY is redundant; GROUP BY already deduplicates";

impl Rule for SelectDistinctWithGroupBy {
    fn name(&self) -> &'static str {
        "Ambiguous/SelectDistinctWithGroupBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Select(select) => {
                matches!(select.distinct, Some(Distinct::Distinct)) && has_unique_rows(select)
            }
            _ => false,
        })
    }
}

/// True if everything in GROUP BY is also selected. Otherwise two groups can
/// give the same row, and DISTINCT is needed.
fn has_unique_rows(select: &Select) -> bool {
    match &select.group_by {
        GroupByExpr::All(_) => true,
        GroupByExpr::Expressions(items, _) => {
            !items.is_empty() && items.iter().all(|item| is_selected(item, select))
        }
    }
}

fn is_selected(item: &Expr, select: &Select) -> bool {
    // `GROUP BY 1` is about an item of the select list.
    let is_position = matches!(item, Expr::Value(Value::Number(..)));
    let is_same = |selected: &SelectItem| match selected {
        SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } => expr == item,
        _ => false,
    };
    is_position
        || select
            .projection
            .iter()
            .any(|selected| is_same(selected) || selects(selected, item))
}
