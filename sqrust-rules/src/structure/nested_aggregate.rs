use super::start_of;
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, Query, Select, SelectItem,
    SetExpr, Spanned, Statement, TableFactor,
};

pub struct NestedAggregate;

impl Rule for NestedAggregate {
    fn name(&self) -> &'static str {
        "Structure/NestedAggregate"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();
        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(
    query: &Query,
    diags: &mut Vec<Diagnostic>,
) {
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, diags);
        }
    }
    check_set_expr(&query.body, diags);
}

fn check_set_expr(
    expr: &SetExpr,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, diags);
            check_set_expr(right, diags);
        }
        _ => {}
    }
}

fn check_select(
    select: &Select,
    diags: &mut Vec<Diagnostic>,
) {
    // SELECT projection.
    for item in &select.projection {
        match item {
            SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } => {
                walk_expr(e, diags);
            }
            _ => {}
        }
    }

    // HAVING clause.
    if let Some(having) = &select.having {
        walk_expr(having, diags);
    }

    // FROM — recurse into derived (subquery) tables.
    for table_with_joins in &select.from {
        recurse_table_factor(&table_with_joins.relation, diags);
        for join in &table_with_joins.joins {
            recurse_table_factor(&join.relation, diags);
        }
    }
}

fn recurse_table_factor(
    tf: &TableFactor,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, diags);
    }
}

/// Walk an expression, looking for aggregate functions that contain aggregate
/// function calls in their arguments. Reports one violation per outer aggregate
/// that has at least one nested aggregate in its args.
fn walk_expr(
    expr: &Expr,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        Expr::Function(func) => {
            let outer_name = func
                .name
                .0
                .last()
                .map(|id| id.value.to_ascii_lowercase())
                .unwrap_or_default();

            // `SUM(SUM(x)) OVER ()` adds up the sums of the groups.
            if is_aggregate(&outer_name) && func.over.is_none() {
                // Check if any argument contains a nested aggregate call.
                if args_contain_aggregate(func) {
                    let (line, col) = start_of(func.span()).unwrap_or((1, 1));
                    diags.push(Diagnostic {
                        rule: "Structure/NestedAggregate",
                        message: "Aggregate function nested inside another aggregate — consider restructuring with a subquery or CTE".to_string(),
                        line,
                        col,
                    });
                }
                // Still walk the args to catch additional nesting levels or
                // multiple aggregate pairs in the same expression.
                walk_func_args(func, diags);
            } else {
                // Non-aggregate function: walk its args for deeper detection.
                walk_func_args(func, diags);
            }
        }
        Expr::BinaryOp { left, right, .. } => {
            walk_expr(left, diags);
            walk_expr(right, diags);
        }
        Expr::UnaryOp { expr: inner, .. } => {
            walk_expr(inner, diags);
        }
        Expr::Nested(inner) => {
            walk_expr(inner, diags);
        }
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            if let Some(op) = operand {
                walk_expr(op, diags);
            }
            for cond in conditions {
                walk_expr(cond, diags);
            }
            for res in results {
                walk_expr(res, diags);
            }
            if let Some(else_e) = else_result {
                walk_expr(else_e, diags);
            }
        }
        _ => {}
    }
}

/// Walk the args of a function, calling `walk_expr` on each.
fn walk_func_args(
    func: &Function,
    diags: &mut Vec<Diagnostic>,
) {
    let args = match &func.args {
        FunctionArguments::List(list) => list.args.as_slice(),
        _ => return,
    };
    for arg in args {
        let inner_expr = match arg {
            FunctionArg::Named { arg, .. }
            | FunctionArg::Unnamed(arg)
            | FunctionArg::ExprNamed { arg, .. } => match arg {
                FunctionArgExpr::Expr(e) => e,
                _ => continue,
            },
        };
        walk_expr(inner_expr, diags);
    }
}

// ── Aggregate helpers ─────────────────────────────────────────────────────────

fn is_aggregate(name: &str) -> bool {
    matches!(
        name,
        "sum" | "count"
            | "avg"
            | "min"
            | "max"
            | "stddev"
            | "variance"
            | "array_agg"
            | "string_agg"
            | "listagg"
            | "group_concat"
    )
}

/// Returns `true` if any argument of `func` contains an aggregate call.
fn args_contain_aggregate(func: &Function) -> bool {
    let args = match &func.args {
        FunctionArguments::List(list) => list.args.as_slice(),
        _ => return false,
    };
    for arg in args {
        let inner_expr = match arg {
            FunctionArg::Named { arg, .. }
            | FunctionArg::Unnamed(arg)
            | FunctionArg::ExprNamed { arg, .. } => match arg {
                FunctionArgExpr::Expr(e) => e,
                _ => continue,
            },
        };
        if contains_aggregate(inner_expr) {
            return true;
        }
    }
    false
}

/// Returns `true` if `expr` is or contains an aggregate function call at any depth.
fn contains_aggregate(expr: &Expr) -> bool {
    match expr {
        Expr::Function(f) => {
            let name = f
                .name
                .0
                .last()
                .map(|id| id.value.to_ascii_lowercase())
                .unwrap_or_default();
            if is_aggregate(&name) {
                return true;
            }
            // Check inside this function's args too.
            args_contain_aggregate(f)
        }
        Expr::BinaryOp { left, right, .. } => {
            contains_aggregate(left) || contains_aggregate(right)
        }
        Expr::UnaryOp { expr: inner, .. } => contains_aggregate(inner),
        Expr::Nested(inner) => contains_aggregate(inner),
        _ => false,
    }
}
