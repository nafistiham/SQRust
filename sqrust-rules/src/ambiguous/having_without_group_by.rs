use super::{is_named, parts, report_nodes};
use crate::tree::Node;
use sqlparser::ast::{Expr, GroupByExpr, Select, SelectItem};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct HavingWithoutGroupBy;

const MESSAGE: &str = "HAVING without GROUP BY; did you mean WHERE?";

impl Rule for HavingWithoutGroupBy {
    fn name(&self) -> &'static str {
        "Ambiguous/HavingWithoutGroupBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        report_nodes(ctx, self.name(), MESSAGE, |node| match node {
            Node::Having(select) => !is_grouped(select) && !filters_an_aggregate(select),
            _ => false,
        })
    }
}

const AGGREGATES: &[&str] = &[
    "ANY_VALUE",
    "APPROX_COUNT_DISTINCT",
    "ARRAY_AGG",
    "AVG",
    "BIT_AND",
    "BIT_OR",
    "BIT_XOR",
    "BOOL_AND",
    "BOOL_OR",
    "CORR",
    "COUNT",
    "COUNTIF",
    "COUNT_IF",
    "COVAR_POP",
    "COVAR_SAMP",
    "EVERY",
    "GROUP_CONCAT",
    "JSON_AGG",
    "JSON_ARRAYAGG",
    "LISTAGG",
    "LOGICAL_AND",
    "LOGICAL_OR",
    "MAX",
    "MEDIAN",
    "MIN",
    "MODE",
    "PERCENTILE_CONT",
    "PERCENTILE_DISC",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "STRING_AGG",
    "SUM",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
];

fn is_grouped(select: &Select) -> bool {
    match &select.group_by {
        GroupByExpr::All(_) => true,
        GroupByExpr::Expressions(items, _) => !items.is_empty(),
    }
}

/// True if HAVING uses an aggregate, by itself or through its alias in the
/// select list. That is allowed without GROUP BY, and WHERE could not do it.
fn filters_an_aggregate(select: &Select) -> bool {
    let is_aggregate_alias = |name: &str| {
        select.projection.iter().any(|item| match item {
            SelectItem::ExprWithAlias { expr, alias } => {
                alias.value.eq_ignore_ascii_case(name) && has_aggregate(expr)
            }
            _ => false,
        })
    };
    select.having.iter().any(|having| {
        has_aggregate(having)
            || parts(having).iter().any(
                |part| matches!(part, Expr::Identifier(name) if is_aggregate_alias(&name.value)),
            )
    })
}

fn has_aggregate(expr: &Expr) -> bool {
    parts(expr).iter().any(|part| match part {
        Expr::Function(function) => AGGREGATES.iter().any(|name| is_named(function, name)),
        _ => false,
    })
}
