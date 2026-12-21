pub mod aggregate_in_where;
pub mod aggregate_star;
pub mod anti_join_pattern;
pub mod case_when_count;
pub mod column_count;
pub mod correlated_subquery;
pub mod count_distinct_in_group;
pub mod cross_apply;
pub mod deep_cte_chain;
pub mod deeply_nested_case;
pub mod distinct_group_by;
pub mod duplicate_group_by_column;
pub mod duplicate_order_by_column;
pub mod except_all;
pub mod excessive_group_by_columns;
pub mod excessive_union_chain;
pub mod excessive_where_conditions;
pub mod function_call_depth;
pub mod having_conditions_count;
pub mod having_without_aggregate;
pub mod having_without_select_agg;
pub mod insert_select_star;
pub mod insert_values_limit;
pub mod large_in_list;
pub mod large_offset;
pub mod lateral_column_alias;
pub mod lateral_join;
pub mod limit_without_order_by;
pub mod max_join_on_conditions;
pub mod max_select_columns;
pub mod mixed_aggregate_and_columns;
pub mod multiple_statements_in_file;
pub mod natural_join;
pub mod nested_aggregate;
pub mod nested_case_in_else;
pub mod nested_subquery;
pub mod order_by_in_cte;
pub mod order_by_in_subquery;
pub mod scalar_subquery_in_select;
pub mod select_only_literals;
pub mod select_star_in_cte;
pub mod set_op_precedence;
pub mod subquery_in_having;
pub mod subquery_in_join_condition;
pub mod subquery_in_select;
pub mod too_many_ctes;
pub mod too_many_joins;
pub mod too_many_order_by_columns;
pub mod too_many_subqueries;
pub mod too_many_unions;
pub mod too_many_window_functions;
pub mod union_all;
pub mod union_branch_limit;
pub mod union_column_alias;
pub mod unqualified_column_in_join;
pub mod unused_join;
pub mod update_with_join;
pub mod wildcard_in_union;
pub mod window_frame_all_rows;
pub mod window_frame_full_partition;
pub mod window_function_in_where;
pub mod window_without_order_by;
pub mod zero_limit_clause;

use sqlparser::ast::{
    Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentClause, FunctionArguments, Query,
    SetExpr, Spanned, Subscript, WindowSpec, WindowType,
};
use sqlparser::tokenizer::{Location, Span};
use sqrust_core::{line_spans, FileContext};

// ── positions ─────────────────────────────────────────────────────────────────

/// The line and column where `span` starts. `None` if the parser left it empty,
/// as it does for literals and for aliases written as a string.
fn start_of(span: Span) -> Option<(usize, usize)> {
    (span != Span::empty()).then_some((span.start.line as usize, span.start.column as usize))
}

/// Where a clause of `query` itself starts, such as its `ORDER BY`, as opposed
/// to a clause of one of its subqueries.
fn clause_position(ctx: &FileContext, query: &Query, keywords: &str) -> Option<(usize, usize)> {
    let start = query.body.span().start;
    // The parser gives no position for `VALUES (1), (2)`.
    let values = || {
        ctx.tokens()
            .iter()
            .filter(|t| t.is_word(&ctx.source, "VALUES"))
    };
    keywords_after(ctx, start, leading_brackets(&query.body), keywords)
        .or_else(|| values().find_map(|t| keywords_from(ctx, t.start, 0, keywords)))
}

/// How much deeper the first SELECT is than the end of the query, which in
/// `(SELECT 1) UNION SELECT 2 ORDER BY 1` is one bracket.
fn leading_brackets(body: &SetExpr) -> usize {
    match body {
        SetExpr::SetOperation { left, .. } => leading_brackets(left),
        SetExpr::Query(inner) if inner.with.is_none() => 1 + leading_brackets(&inner.body),
        SetExpr::Query(_) => 1,
        _ => 0,
    }
}

/// The first place after `from` that has these words, separated by one space in
/// `keywords`, as deep as the text at `from` less that many `brackets`.
fn keywords_after(
    ctx: &FileContext,
    from: Location,
    brackets: usize,
    keywords: &str,
) -> Option<(usize, usize)> {
    keywords_from(ctx, offset_of(ctx.sql(), from)?, brackets, keywords)
}

/// Like [`keywords_after`], from a byte offset.
fn keywords_from(
    ctx: &FileContext,
    from: usize,
    brackets: usize,
    keywords: &str,
) -> Option<(usize, usize)> {
    let tokens = ctx.tokens();
    let tokens = &tokens[tokens.partition_point(|t| t.start < from)..];
    let depth = tokens.first()?.depth.checked_sub(brackets)?;
    tokens
        .windows(keywords.split(' ').count())
        .take_while(|w| w[0].depth >= depth && !w[0].is_symbol(&ctx.source, ';'))
        .filter(|w| w[0].depth == depth)
        .find(|w| {
            w.iter()
                .zip(keywords.split(' '))
                .all(|(t, word)| t.is_word(&ctx.source, word))
        })
        .map(|w| ctx.line_col(w[0].start))
}

fn offset_of(sql: &str, at: Location) -> Option<usize> {
    let line = line_spans(sql).nth((at.line as usize).checked_sub(1)?)?;
    let column = (at.column as usize).checked_sub(1)?;
    let (offset, _) = sql[line.start..].char_indices().nth(column)?;
    Some(line.start + offset)
}

// ── expressions ───────────────────────────────────────────────────────────────

/// True if `test` holds for `expr` or anything inside it, not counting
/// subqueries.
fn any_expr(expr: &Expr, test: &dyn Fn(&Expr) -> bool) -> bool {
    test(expr)
        || child_exprs(expr)
            .into_iter()
            .any(|child| any_expr(child, test))
}

/// The query that `expr` itself holds, as in `(SELECT ...)`, `x IN (SELECT ...)`
/// or `ARRAY(SELECT ...)`.
fn subquery_of(expr: &Expr) -> Option<&Query> {
    match expr {
        Expr::Subquery(query)
        | Expr::InSubquery {
            subquery: query, ..
        }
        | Expr::Exists {
            subquery: query, ..
        }
        | Expr::Function(Function {
            args: FunctionArguments::Subquery(query),
            ..
        }) => Some(query),
        _ => None,
    }
}

/// The expressions directly inside `expr`. Those of a subquery are left out,
/// since names mean something else there.
fn child_exprs(expr: &Expr) -> Vec<&Expr> {
    match expr {
        Expr::UnaryOp { expr, .. }
        | Expr::Nested(expr)
        | Expr::Cast { expr, .. }
        | Expr::Convert { expr, .. }
        | Expr::Collate { expr, .. }
        | Expr::Extract { expr, .. }
        | Expr::Ceil { expr, .. }
        | Expr::Floor { expr, .. }
        | Expr::Named { expr, .. }
        | Expr::CompositeAccess { expr, .. }
        | Expr::JsonAccess { value: expr, .. }
        | Expr::InSubquery { expr, .. }
        | Expr::OuterJoin(expr)
        | Expr::Prior(expr)
        | Expr::IsNull(expr)
        | Expr::IsNotNull(expr)
        | Expr::IsTrue(expr)
        | Expr::IsNotTrue(expr)
        | Expr::IsFalse(expr)
        | Expr::IsNotFalse(expr)
        | Expr::IsUnknown(expr)
        | Expr::IsNotUnknown(expr) => vec![expr],
        Expr::Interval(interval) => vec![&interval.value],
        Expr::Lambda(lambda) => vec![&lambda.body],

        Expr::BinaryOp { left, right, .. }
        | Expr::AnyOp { left, right, .. }
        | Expr::AllOp { left, right, .. }
        | Expr::IsDistinctFrom(left, right)
        | Expr::IsNotDistinctFrom(left, right)
        | Expr::Like {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::ILike {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::RLike {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::SimilarTo {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::InUnnest {
            expr: left,
            array_expr: right,
            ..
        }
        | Expr::AtTimeZone {
            timestamp: left,
            time_zone: right,
        }
        | Expr::Position {
            expr: left,
            r#in: right,
        } => vec![left, right],
        Expr::Between {
            expr, low, high, ..
        } => vec![expr, low, high],

        Expr::InList { expr, list, .. } => with_rest(expr, list),
        Expr::Substring {
            expr,
            substring_from,
            substring_for,
            ..
        } => with_rest(
            expr,
            substring_from.iter().chain(substring_for).map(|e| &**e),
        ),
        Expr::Trim {
            expr,
            trim_what,
            trim_characters,
            ..
        } => {
            let characters = trim_characters.iter().flatten();
            with_rest(expr, trim_what.iter().map(|e| &**e).chain(characters))
        }
        Expr::Overlay {
            expr,
            overlay_what,
            overlay_from,
            overlay_for,
        } => {
            let rest = [overlay_what, overlay_from].into_iter().chain(overlay_for);
            with_rest(expr, rest.map(|e| &**e))
        }
        Expr::MapAccess { column, keys } => with_rest(column, keys.iter().map(|k| &k.key)),
        Expr::Subscript { expr, subscript } => with_rest(expr, subscript_exprs(subscript)),
        Expr::Method(method) => with_rest(
            &method.expr,
            method.method_chain.iter().flat_map(function_exprs),
        ),

        Expr::Tuple(values) | Expr::Struct { values, .. } => values.iter().collect(),
        Expr::Array(array) => array.elem.iter().collect(),
        Expr::Rollup(sets) | Expr::Cube(sets) | Expr::GroupingSets(sets) => {
            sets.iter().flatten().collect()
        }
        Expr::Dictionary(fields) => fields.iter().map(|field| &*field.value).collect(),
        Expr::Map(map) => map
            .entries
            .iter()
            .flat_map(|e| [&*e.key, &*e.value])
            .collect(),
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            let ends = operand.iter().chain(else_result).map(|e| &**e);
            ends.chain(conditions).chain(results).collect()
        }
        Expr::Function(function) => function_exprs(function),
        _ => Vec::new(),
    }
}

fn with_rest<'a>(first: &'a Expr, rest: impl IntoIterator<Item = &'a Expr>) -> Vec<&'a Expr> {
    std::iter::once(first).chain(rest).collect()
}

fn subscript_exprs(subscript: &Subscript) -> Vec<&Expr> {
    match subscript {
        Subscript::Index { index } => vec![index],
        Subscript::Slice {
            lower_bound,
            upper_bound,
            stride,
        } => lower_bound
            .iter()
            .chain(upper_bound)
            .chain(stride)
            .collect(),
    }
}

fn function_exprs(function: &Function) -> Vec<&Expr> {
    let mut exprs = Vec::new();
    if let FunctionArguments::List(list) = &function.args {
        exprs.extend(list.args.iter().filter_map(arg_expr));
        for clause in &list.clauses {
            if let FunctionArgumentClause::OrderBy(keys) = clause {
                exprs.extend(keys.iter().map(|key| &key.expr));
            }
        }
    }
    exprs.extend(function.filter.as_deref());
    exprs.extend(function.within_group.iter().map(|key| &key.expr));
    if let Some(WindowType::WindowSpec(spec)) = &function.over {
        exprs.extend(window_exprs(spec));
    }
    exprs
}

fn arg_expr(arg: &FunctionArg) -> Option<&Expr> {
    let (FunctionArg::Named { arg, .. }
    | FunctionArg::ExprNamed { arg, .. }
    | FunctionArg::Unnamed(arg)) = arg;
    match arg {
        FunctionArgExpr::Expr(expr) => Some(expr),
        FunctionArgExpr::QualifiedWildcard(_) | FunctionArgExpr::Wildcard => None,
    }
}

fn window_exprs(spec: &WindowSpec) -> impl Iterator<Item = &Expr> {
    spec.partition_by
        .iter()
        .chain(spec.order_by.iter().map(|key| &key.expr))
}
