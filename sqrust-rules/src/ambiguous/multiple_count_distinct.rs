use super::{is_named, report_nodes};
use crate::tree::Node;
use sqlparser::ast::{DuplicateTreatment, Expr, FunctionArguments, SelectItem};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct MultipleCountDistinct;

const MESSAGE: &str =
    "Several COUNT(DISTINCT ...) in one SELECT can be slow on a large table; consider counting in separate subqueries";

impl Rule for MultipleCountDistinct {
    fn name(&self) -> &'static str {
        "Ambiguous/MultipleCountDistinct"
    }

    // The counts are exact in every database, so this is only about speed.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Select(select) => {
                select
                    .projection
                    .iter()
                    .filter(|item| counts_distinct(item))
                    .count()
                    > 1
            }
            _ => false,
        })
    }
}

fn counts_distinct(item: &SelectItem) -> bool {
    let (SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. }) = item else {
        return false;
    };
    let Expr::Function(function) = expr else {
        return false;
    };
    let is_distinct = matches!(
        &function.args,
        FunctionArguments::List(list)
            if list.duplicate_treatment == Some(DuplicateTreatment::Distinct)
    );
    is_distinct && is_named(function, "COUNT")
}
