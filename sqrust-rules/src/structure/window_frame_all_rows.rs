use super::window_without_order_by::resolve_window;
use super::{child_exprs, keywords_after, subquery_of};
use sqrust_core::{Diagnostic, FileContext, Rule};
use sqlparser::ast::{
    Expr, Function, NamedWindowDefinition, Query, Select, SelectItem, SetExpr, Spanned, Statement,
    TableFactor, WindowFrameBound, WindowFrameUnits,
};

pub struct WindowFrameAllRows;

impl Rule for WindowFrameAllRows {
    fn name(&self) -> &'static str {
        "Structure/WindowFrameAllRows"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, self.name(), ctx, &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(
    query: &Query,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    // Visit CTEs.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, rule, ctx, diags);
        }
    }

    check_set_expr(&query.body, rule, ctx, diags);

    // Check ORDER BY expressions at query level.
    if let Some(order_by) = &query.order_by {
        let named = match query.body.as_ref() {
            SetExpr::Select(sel) => sel.named_window.as_slice(),
            _ => &[],
        };
        for ob in &order_by.exprs {
            check_expr(&ob.expr, named, rule, ctx, diags);
        }
    }
}

fn check_set_expr(
    expr: &SetExpr,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, rule, ctx, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, rule, ctx, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, rule, ctx, diags);
            check_set_expr(right, rule, ctx, diags);
        }
        _ => {}
    }
}

fn check_select(
    sel: &Select,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    for item in &sel.projection {
        if let SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } = item {
            check_expr(e, &sel.named_window, rule, ctx, diags);
        }
    }

    if let Some(selection) = &sel.selection {
        check_expr(selection, &sel.named_window, rule, ctx, diags);
    }

    if let Some(having) = &sel.having {
        check_expr(having, &sel.named_window, rule, ctx, diags);
    }

    for twj in &sel.from {
        check_table_factor(&twj.relation, rule, ctx, diags);
        for join in &twj.joins {
            check_table_factor(&join.relation, rule, ctx, diags);
        }
    }
}

fn check_table_factor(
    tf: &TableFactor,
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, rule, ctx, diags);
    }
}

/// `named` has the windows that the WINDOW clause of the SELECT defines.
fn check_expr(
    expr: &Expr,
    named: &[NamedWindowDefinition],
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    if let Expr::Function(func) = expr {
        check_function(func, named, rule, ctx, diags);
    }
    if let Some(query) = subquery_of(expr) {
        check_query(query, rule, ctx, diags);
    }
    for child in child_exprs(expr) {
        check_expr(child, named, rule, ctx, diags);
    }
}

/// Check a Function node: flag window functions with ROWS BETWEEN UNBOUNDED
/// PRECEDING AND UNBOUNDED FOLLOWING but no PARTITION BY.
fn check_function(
    func: &Function,
    named: &[NamedWindowDefinition],
    rule: &'static str,
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(window) = func.over.as_ref().map(|over| resolve_window(over, named)) else {
        return;
    };
    let is_all_rows = window.window_frame.as_ref().is_some_and(is_rows_unbounded_all);
    if window.partition_by.is_empty() && is_all_rows {
        let (line, col) = keywords_after(ctx, func.span().start, 0, "OVER").unwrap_or((1, 1));
        diags.push(Diagnostic {
            rule,
            message: "Window function with ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING and no PARTITION BY processes the entire table — verify this is intentional".to_string(),
            line,
            col,
        });
    }
}

/// Returns true when the frame is exactly `ROWS BETWEEN UNBOUNDED PRECEDING
/// AND UNBOUNDED FOLLOWING`.
fn is_rows_unbounded_all(frame: &sqlparser::ast::WindowFrame) -> bool {
    if frame.units != WindowFrameUnits::Rows {
        return false;
    }
    let start_ok = matches!(frame.start_bound, WindowFrameBound::Preceding(None));
    let end_ok = matches!(
        frame.end_bound,
        Some(WindowFrameBound::Following(None))
    );
    start_ok && end_ok
}
