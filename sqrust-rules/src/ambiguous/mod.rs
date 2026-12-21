pub mod ambiguous_bool_op;
pub mod subquery_in_order_by;
pub mod non_deterministic_group_by;
pub mod function_on_filtered_column;
pub mod self_join;
pub mod chained_comparisons;
pub mod subquery_in_group_by;
pub mod mixed_join_types;
pub mod nulls_ordering;
pub mod column_name_conflict;
pub mod cross_join_keyword;
pub mod division_by_zero;
pub mod full_outer_join;
pub mod group_by_position;
pub mod having_without_group_by;
pub mod implicit_cross_join;
pub mod join_without_condition;
pub mod order_by_position;
pub mod or_in_join_condition;
pub mod redundant_between;
pub mod select_distinct_with_group_by;
pub mod select_null_expression;
pub mod select_star_with_other_columns;
pub mod self_comparison;
pub mod table_alias_conflict;
pub mod unaliased_expression;
pub mod union_column_mismatch;
pub mod window_function_without_partition;
pub mod inconsistent_order_by_direction;
pub mod inconsistent_column_reference;
pub mod floating_point_comparison;
pub mod ambiguous_date_format;
pub mod case_null_check;
pub mod multiple_count_distinct;
pub mod coalesce_with_single_arg;
pub mod in_subquery_multi_column;
pub mod exists_select_list;
pub mod between_null_boundary;
pub mod concat_function_null_arg;
pub mod distinct_with_window_function;
pub mod integer_division;
pub mod date_arithmetic;
pub mod select_distinct_order_by;
pub mod cast_to_varchar;
pub mod regexp_function;
pub mod interval_expression;
pub mod implicit_order_direction;
pub mod null_safe_equality;
pub mod substring_function;
pub mod format_function;
pub mod implicit_boolean_comparison;
pub mod string_to_number_comparison;
pub mod date_trunc_function;
pub mod unsafe_division;
pub mod year_month_day_function;
pub mod convert_function;
pub mod dateadd_function;
pub mod add_months_function;
pub mod cast_without_length;
pub mod undelimited_date_string;
pub mod overlapping_case_when;
pub mod like_escape_char;
pub mod string_literal_newline;
pub mod between_reversed_bounds;
pub mod case_when_same_result;

use crate::tree::{each_child, Node, Tree};
use sqlparser::ast::{BinaryOperator, Expr, Function, Ident, Select, TableFactor, Value};
use sqrust_core::{Diagnostic, FileContext};

// ── Reporting ─────────────────────────────────────────────────────────────────

/// A diagnostic for each byte offset and message, in the order of the text.
pub(crate) fn diagnostics(
    ctx: &FileContext,
    rule: &'static str,
    mut found: Vec<(usize, String)>,
) -> Vec<Diagnostic> {
    found.sort_by_key(|(offset, _)| *offset);
    // One pass over the text for all of them. Counting lines from the top for
    // each one takes seconds in a file with thousands.
    let mut chars = ctx.source.char_indices().peekable();
    let (mut line, mut col) = (1, 1);
    let mut diagnostics = Vec::with_capacity(found.len());
    for (offset, message) in found {
        while let Some((_, c)) = chars.next_if(|(i, _)| *i < offset) {
            (line, col) = if c == '\n' {
                (line + 1, 1)
            } else {
                (line, col + 1)
            };
        }
        diagnostics.push(Diagnostic {
            rule,
            message,
            line,
            col,
        });
    }
    diagnostics
}

/// Report `message` at each part of a query that `is_bad` is true for.
pub(crate) fn report_nodes<'a>(
    ctx: &'a FileContext,
    rule: &'static str,
    message: &str,
    mut is_bad: impl FnMut(Node<'a>) -> bool,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    Tree::new(ctx).walk(|node, at| {
        if is_bad(node) {
            found.push((at, message.to_string()));
        }
    });
    diagnostics(ctx, rule, found)
}

/// True if the file's dialect is one of `names`. Never true without a dialect.
pub(crate) fn is_dialect(ctx: &FileContext, names: &[&str]) -> bool {
    ctx.dialect.as_deref().is_some_and(|dialect| {
        let dialect = if dialect == "postgresql" {
            "postgres"
        } else {
            dialect
        };
        names.contains(&dialect)
    })
}

// ── Syntax tree ───────────────────────────────────────────────────────────────

/// True if the function has this name, which may follow a schema.
pub(crate) fn is_named(function: &Function, name: &str) -> bool {
    let last = function.name.0.last();
    last.is_some_and(|last| last.value.eq_ignore_ascii_case(name))
}

/// An expression and every part of it. Subqueries are not looked into.
pub(crate) fn parts(expr: &Expr) -> Vec<&Expr> {
    let mut parts = vec![expr];
    let mut next = 0;
    while let Some(&part) = parts.get(next) {
        each_child(part, &mut |child| parts.push(child));
        next += 1;
    }
    parts
}

pub(crate) fn has_subquery(expr: &Expr) -> bool {
    parts(expr).iter().any(|part| {
        matches!(
            part,
            Expr::Subquery(_) | Expr::Exists { .. } | Expr::InSubquery { .. }
        )
    })
}

pub(crate) fn is_null(expr: &Expr) -> bool {
    matches!(expr, Expr::Value(Value::Null))
}

pub(crate) fn is_comparison(op: &BinaryOperator) -> bool {
    use BinaryOperator::{Eq, Gt, GtEq, Lt, LtEq, NotEq};
    matches!(op, Eq | NotEq | Lt | LtEq | Gt | GtEq)
}

/// The tables and subqueries that a SELECT reads from directly.
pub(crate) fn relations(select: &Select) -> impl Iterator<Item = &TableFactor> {
    select.from.iter().flat_map(|tables| {
        let joined = tables.joins.iter().map(|join| &join.relation);
        std::iter::once(&tables.relation).chain(joined)
    })
}

/// The name that columns of a relation are qualified with.
pub(crate) fn relation_name(relation: &TableFactor) -> Option<&Ident> {
    match relation {
        TableFactor::Table { name, alias, .. } => alias
            .as_ref()
            .map_or_else(|| name.0.last(), |alias| Some(&alias.name)),
        TableFactor::Derived { alias, .. }
        | TableFactor::TableFunction { alias, .. }
        | TableFactor::Function { alias, .. }
        | TableFactor::UNNEST { alias, .. } => alias.as_ref().map(|alias| &alias.name),
        _ => None,
    }
}

// ── Tokens ────────────────────────────────────────────────────────────────────

/// True if token `i` is one of these keywords. In `t.end` it is the name of a
/// column.
pub(crate) fn is_keyword(ctx: &FileContext, i: usize, words: &[&str]) -> bool {
    let tokens = ctx.tokens();
    let is_name = i > 0 && tokens[i - 1].is_symbol(&ctx.source, '.');
    !is_name && words.iter().any(|word| tokens[i].is_word(&ctx.source, word))
}

/// A function that not every database has.
pub(crate) struct ForeignFunction {
    pub name: &'static str,
    /// The dialects where it is the normal way to write this.
    pub native_to: &'static [&'static str],
    pub message: &'static str,
}

/// Report each call of a function that isn't native to the file's dialect.
pub(crate) fn foreign_calls(
    ctx: &FileContext,
    rule: &'static str,
    functions: &[ForeignFunction],
) -> Vec<Diagnostic> {
    let found = functions
        .iter()
        .filter(|function| !is_dialect(ctx, function.native_to))
        .flat_map(|function| {
            calls(ctx, function.name).map(|i| (ctx.tokens()[i].start, function.message.to_string()))
        });
    diagnostics(ctx, rule, found.collect())
}

/// The token of each `name` that is called. A table with a list of columns after
/// it, as in `INSERT INTO format (a)`, is not.
pub(crate) fn calls<'a>(ctx: &'a FileContext, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    const BEFORE_TABLE: &[&str] = &["INTO", "TABLE", "EXISTS", "VIEW", "WITH", "REFERENCES"];
    let tokens = ctx.tokens();
    let is_table = |i: usize| i > 0 && is_keyword(ctx, i - 1, BEFORE_TABLE);
    (0..tokens.len().saturating_sub(1)).filter(move |&i| {
        tokens[i].is_word(&ctx.source, name)
            && tokens[i + 1].is_symbol(&ctx.source, '(')
            && !is_table(i)
    })
}
