use std::collections::HashSet;

use super::{arg_expr, child_exprs, start_of, subquery_of, window_exprs, with_rest};
use sqlparser::ast::{
    Distinct, Expr, FunctionArg, GroupByExpr, Join, JoinConstraint, JoinOperator, NamedWindowExpr,
    Query, Select, SelectItem, SetExpr, Spanned, Statement, TableFactor, TableWithJoins,
};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CorrelatedSubquery;

impl Rule for CorrelatedSubquery {
    fn name(&self) -> &'static str {
        "Structure/CorrelatedSubquery"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                collect_from_query(query, &HashSet::new(), &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

/// Reports the correlated subqueries inside `query`. `outer` has the relations
/// of the queries around it.
fn collect_from_query(query: &Query, outer: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            collect_from_query(&cte.query, outer, diags);
        }
    }
    collect_from_set_expr(&query.body, outer, diags);
}

fn collect_from_set_expr(expr: &SetExpr, outer: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            collect_from_select(sel, outer, diags);
        }
        SetExpr::Query(inner) => {
            collect_from_query(inner, outer, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            collect_from_set_expr(left, outer, diags);
            collect_from_set_expr(right, outer, diags);
        }
        _ => {}
    }
}

fn collect_from_select(sel: &Select, outer: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    let mut visible = relation_names(&sel.from);
    visible.extend(outer.iter().cloned());

    for condition in sel.selection.iter().chain(&sel.having) {
        collect_subqueries_in_expr(condition, &visible, diags);
    }

    // Recurse into derived tables in FROM to catch nested violations.
    for twj in &sel.from {
        recurse_table_factor(&twj.relation, outer, diags);
        for join in &twj.joins {
            recurse_table_factor(&join.relation, outer, diags);
        }
    }
}

fn recurse_table_factor(tf: &TableFactor, outer: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        collect_from_query(subquery, outer, diags);
    }
}

fn collect_subqueries_in_expr(expr: &Expr, outer: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    if let Some(query) = subquery_of(expr) {
        if query_uses(query, outer) {
            let (line, col) = start_of(query.span()).unwrap_or((1, 1));
            diags.push(Diagnostic {
                rule: "Structure/CorrelatedSubquery",
                message: "Correlated subquery in WHERE/HAVING may execute once per row; consider rewriting as a JOIN or using EXISTS".to_string(),
                line,
                col,
            });
        }
        // Recurse into the subquery itself for nested violations.
        collect_from_query(query, outer, diags);
    }
    for child in child_exprs(expr) {
        collect_subqueries_in_expr(child, outer, diags);
    }
}

// ── use of outer relations ────────────────────────────────────────────────────

/// True if `query` or a query inside it has a column qualified by one of
/// `names`, the relations of the queries around it. They are in lower case.
pub(super) fn query_uses(query: &Query, names: &HashSet<String>) -> bool {
    let mut ctes = query.with.iter().flat_map(|with| &with.cte_tables);
    let mut sort_keys = query.order_by.iter().flat_map(|order_by| &order_by.exprs);
    // ORDER BY sees the relations of the SELECT before it.
    let visible = match query.body.as_ref() {
        SetExpr::Select(select) => names_not_in(&select.from, names),
        _ => names.clone(),
    };
    ctes.any(|cte| query_uses(&cte.query, names))
        || set_expr_uses(&query.body, names)
        || sort_keys.any(|key| expr_uses(&key.expr, &visible))
}

fn set_expr_uses(body: &SetExpr, names: &HashSet<String>) -> bool {
    match body {
        SetExpr::Select(select) => {
            let visible = names_not_in(&select.from, names);
            select_exprs(select)
                .into_iter()
                .any(|expr| expr_uses(expr, &visible))
                || select.from.iter().any(|table| table_uses(table, &visible))
        }
        SetExpr::Query(query) => query_uses(query, names),
        SetExpr::SetOperation { left, right, .. } => {
            set_expr_uses(left, names) || set_expr_uses(right, names)
        }
        _ => false,
    }
}

fn table_uses(table: &TableWithJoins, names: &HashSet<String>) -> bool {
    let mut conditions = table.joins.iter().flat_map(join_conditions);
    relation_uses(&table.relation, names)
        || table
            .joins
            .iter()
            .any(|join| relation_uses(&join.relation, names))
        || conditions.any(|condition| expr_uses(condition, names))
}

/// True for a derived table or a table function that uses one of `names`, such
/// as `UNNEST(o.items)`.
pub(super) fn relation_uses(factor: &TableFactor, names: &HashSet<String>) -> bool {
    match factor {
        TableFactor::Derived { subquery, .. } => query_uses(subquery, names),
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => table_uses(table_with_joins, names),
        TableFactor::UNNEST { array_exprs, .. } => array_exprs.iter().any(|e| expr_uses(e, names)),
        TableFactor::TableFunction { expr, .. } => expr_uses(expr, names),
        TableFactor::Function { args, .. } => args_use(args, names),
        TableFactor::Table {
            args: Some(args), ..
        } => args_use(&args.args, names),
        _ => false,
    }
}

fn args_use(args: &[FunctionArg], names: &HashSet<String>) -> bool {
    args.iter()
        .filter_map(arg_expr)
        .any(|expr| expr_uses(expr, names))
}

/// Like [`query_uses`], for an expression.
pub(super) fn expr_uses(expr: &Expr, names: &HashSet<String>) -> bool {
    let is_qualified = match expr {
        Expr::CompoundIdentifier(parts) => parts.split_last().is_some_and(|(_, qualifiers)| {
            qualifiers
                .iter()
                .any(|q| names.contains(&q.value.to_lowercase()))
        }),
        _ => false,
    };
    is_qualified
        || child_exprs(expr)
            .into_iter()
            .any(|child| expr_uses(child, names))
        || subquery_of(expr).is_some_and(|query| query_uses(query, names))
}

/// The expressions of all clauses of `select` except FROM.
pub(super) fn select_exprs(select: &Select) -> Vec<&Expr> {
    let mut exprs = Vec::new();
    for item in &select.projection {
        if let SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } = item {
            exprs.push(expr);
        }
    }
    if let Some(Distinct::On(keys)) = &select.distinct {
        exprs.extend(keys);
    }
    if let GroupByExpr::Expressions(keys, _) = &select.group_by {
        exprs.extend(keys);
    }
    let conditions = [
        &select.prewhere,
        &select.selection,
        &select.having,
        &select.qualify,
    ];
    exprs.extend(conditions.into_iter().flatten());
    for window in &select.named_window {
        if let NamedWindowExpr::WindowSpec(spec) = &window.1 {
            exprs.extend(window_exprs(spec));
        }
    }
    exprs.extend(select.lateral_views.iter().map(|view| &view.lateral_view));
    exprs.extend(
        select
            .cluster_by
            .iter()
            .chain(&select.distribute_by)
            .chain(&select.sort_by),
    );
    if let Some(connect_by) = &select.connect_by {
        exprs.extend(with_rest(&connect_by.condition, &connect_by.relationships));
    }
    exprs
}

/// The expressions of a join's ON, or of the MATCH_CONDITION of an ASOF join.
pub(super) fn join_conditions(join: &Join) -> Vec<&Expr> {
    let (constraint, matched) = match &join.join_operator {
        JoinOperator::Inner(on)
        | JoinOperator::LeftOuter(on)
        | JoinOperator::RightOuter(on)
        | JoinOperator::FullOuter(on)
        | JoinOperator::Semi(on)
        | JoinOperator::LeftSemi(on)
        | JoinOperator::RightSemi(on)
        | JoinOperator::Anti(on)
        | JoinOperator::LeftAnti(on)
        | JoinOperator::RightAnti(on) => (on, None),
        JoinOperator::AsOf {
            match_condition,
            constraint,
        } => (constraint, Some(match_condition)),
        JoinOperator::CrossJoin | JoinOperator::CrossApply | JoinOperator::OuterApply => {
            return Vec::new();
        }
    };
    let on = match constraint {
        JoinConstraint::On(condition) => Some(condition),
        _ => None,
    };
    matched.into_iter().chain(on).collect()
}

/// The `names` that no relation in `from` hides by having the same name.
fn names_not_in(from: &[TableWithJoins], names: &HashSet<String>) -> HashSet<String> {
    names.difference(&relation_names(from)).cloned().collect()
}

/// The names, in lower case, by which columns of the tables in `from` can be
/// qualified.
fn relation_names(from: &[TableWithJoins]) -> HashSet<String> {
    let mut names = HashSet::new();
    for table in from {
        let joined = table.joins.iter().map(|join| &join.relation);
        for factor in std::iter::once(&table.relation).chain(joined) {
            add_names(factor, &mut names);
        }
    }
    names
}

fn add_names(factor: &TableFactor, names: &mut HashSet<String>) {
    let (alias, name) = match factor {
        TableFactor::Table { alias, name, .. } => (alias, name.0.last()),
        TableFactor::NestedJoin {
            alias,
            table_with_joins,
        } => {
            names.extend(relation_names(std::slice::from_ref(
                table_with_joins.as_ref(),
            )));
            (alias, None)
        }
        TableFactor::Pivot { alias, .. }
        | TableFactor::Unpivot { alias, .. }
        | TableFactor::MatchRecognize { alias, .. }
        | TableFactor::Derived { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::Function { alias, .. }
        | TableFactor::UNNEST { alias, .. }
        | TableFactor::JsonTable { alias, .. }
        | TableFactor::OpenJsonTable { alias, .. } => (alias, None),
    };
    let name = alias.as_ref().map(|alias| &alias.name).or(name);
    names.extend(name.map(|name| name.value.to_lowercase()));
}
