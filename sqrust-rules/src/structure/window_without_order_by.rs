use super::{child_exprs, keywords_after, subquery_of};
use sqlparser::ast::{
    Expr, Function, Ident, NamedWindowDefinition, NamedWindowExpr, Query, Select, SelectItem,
    SetExpr, Spanned, Statement, TableFactor, WindowFrameBound, WindowSpec, WindowType,
};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct WindowWithoutOrderBy;

impl Rule for WindowWithoutOrderBy {
    fn name(&self) -> &'static str {
        "Structure/WindowWithoutOrderBy"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags = Vec::new();

        for stmt in &ctx.statements {
            if let Statement::Query(query) = stmt {
                check_query(query, ctx, &mut diags);
            }
        }

        diags
    }
}

// ── AST walking ───────────────────────────────────────────────────────────────

fn check_query(query: &Query, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // Visit CTEs.
    if let Some(with) = &query.with {
        for cte in &with.cte_tables {
            check_query(&cte.query, ctx, diags);
        }
    }

    check_set_expr(&query.body, ctx, diags);

    // Check ORDER BY expressions at query level.
    if let Some(order_by) = &query.order_by {
        let named = match query.body.as_ref() {
            SetExpr::Select(sel) => sel.named_window.as_slice(),
            _ => &[],
        };
        for ob in &order_by.exprs {
            check_expr(&ob.expr, named, ctx, diags);
        }
    }
}

fn check_set_expr(expr: &SetExpr, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    match expr {
        SetExpr::Select(sel) => {
            check_select(sel, ctx, diags);
        }
        SetExpr::Query(inner) => {
            check_query(inner, ctx, diags);
        }
        SetExpr::SetOperation { left, right, .. } => {
            check_set_expr(left, ctx, diags);
            check_set_expr(right, ctx, diags);
        }
        _ => {}
    }
}

fn check_select(sel: &Select, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    // Check SELECT projection expressions.
    for item in &sel.projection {
        if let SelectItem::UnnamedExpr(e) | SelectItem::ExprWithAlias { expr: e, .. } = item {
            check_expr(e, &sel.named_window, ctx, diags);
        }
    }

    // Check WHERE clause.
    if let Some(selection) = &sel.selection {
        check_expr(selection, &sel.named_window, ctx, diags);
    }

    // Check HAVING clause.
    if let Some(having) = &sel.having {
        check_expr(having, &sel.named_window, ctx, diags);
    }

    // Recurse into subqueries in FROM clause.
    for twj in &sel.from {
        check_table_factor(&twj.relation, ctx, diags);
        for join in &twj.joins {
            check_table_factor(&join.relation, ctx, diags);
        }
    }
}

fn check_table_factor(tf: &TableFactor, ctx: &FileContext, diags: &mut Vec<Diagnostic>) {
    if let TableFactor::Derived { subquery, .. } = tf {
        check_query(subquery, ctx, diags);
    }
}

/// Recursively walk an expression to find window functions that have a frame
/// specification but no ORDER BY clause in the window spec. `named` has the
/// windows that the WINDOW clause of its SELECT defines.
fn check_expr(
    expr: &Expr,
    named: &[NamedWindowDefinition],
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    if let Expr::Function(func) = expr {
        check_function(func, named, ctx, diags);
    }
    if let Some(query) = subquery_of(expr) {
        check_query(query, ctx, diags);
    }
    for child in child_exprs(expr) {
        check_expr(child, named, ctx, diags);
    }
}

/// Check a Function node: if it has a window spec with a frame but no ORDER BY,
/// emit a diagnostic.
fn check_function(
    func: &Function,
    named: &[NamedWindowDefinition],
    ctx: &FileContext,
    diags: &mut Vec<Diagnostic>,
) {
    let Some(window) = func.over.as_ref().map(|over| resolve_window(over, named)) else {
        return;
    };
    if window.window_frame.is_some() && window.order_by.is_empty() && !ignores_order(func, &window)
    {
        let (line, col) = keywords_after(ctx, func.span().start, 0, "OVER").unwrap_or((1, 1));
        diags.push(Diagnostic {
            rule: "Structure/WindowWithoutOrderBy",
            message: "Window function has a frame specification but no ORDER BY; results are non-deterministic".to_string(),
            line,
            col,
        });
    }
}

/// Aggregates that give the same result for the same rows in any order.
const UNORDERED_AGGREGATES: &[&str] = &[
    "AVG",
    "BIT_AND",
    "BIT_OR",
    "BIT_XOR",
    "BOOL_AND",
    "BOOL_OR",
    "COUNT",
    "COUNTIF",
    "COUNT_IF",
    "EVERY",
    "MAX",
    "MEDIAN",
    "MIN",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "SUM",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
];

/// True if `func` is such an aggregate and its frame is the whole partition, so
/// that every row gets the same rows whatever the order.
fn ignores_order(func: &Function, window: &WindowSpec) -> bool {
    let is_whole_partition = window.window_frame.as_ref().is_some_and(|frame| {
        matches!(frame.start_bound, WindowFrameBound::Preceding(None))
            && matches!(frame.end_bound, Some(WindowFrameBound::Following(None)))
    });
    let name = func
        .name
        .0
        .last()
        .map(|name| name.value.to_ascii_uppercase());
    is_whole_partition && name.is_some_and(|name| UNORDERED_AGGREGATES.contains(&name.as_str()))
}

/// The window that `over` stands for, together with what it takes over from the
/// windows in `named`: `OVER (w ROWS ...)` has the ORDER BY of `w`.
pub(super) fn resolve_window(over: &WindowType, named: &[NamedWindowDefinition]) -> WindowSpec {
    let mut window = match over {
        WindowType::WindowSpec(spec) => spec.clone(),
        WindowType::NamedWindow(name) => same_as(name),
    };
    // Windows that name each other would go on forever.
    for _ in named {
        let Some(name) = window.window_name.take() else {
            break;
        };
        let has_name = |w: &&NamedWindowDefinition| w.0.value.eq_ignore_ascii_case(&name.value);
        let base = match named.iter().find(has_name).map(|w| &w.1) {
            Some(NamedWindowExpr::WindowSpec(spec)) => spec.clone(),
            Some(NamedWindowExpr::NamedWindow(name)) => same_as(name),
            None => break,
        };
        window = WindowSpec {
            window_name: base.window_name,
            partition_by: or_else(window.partition_by, base.partition_by),
            order_by: or_else(window.order_by, base.order_by),
            window_frame: window.window_frame.or(base.window_frame),
        };
    }
    window
}

/// A window that is only another name for the window `name`.
fn same_as(name: &Ident) -> WindowSpec {
    WindowSpec {
        window_name: Some(name.clone()),
        partition_by: Vec::new(),
        order_by: Vec::new(),
        window_frame: None,
    }
}

fn or_else<T>(own: Vec<T>, inherited: Vec<T>) -> Vec<T> {
    if own.is_empty() {
        inherited
    } else {
        own
    }
}
