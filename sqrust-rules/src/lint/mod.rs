pub mod add_column_without_default;
pub mod alter_column_type;
pub mod alter_table_add_not_null_without_default;
pub mod alter_table_drop_column;
pub mod alter_table_rename_column;
pub mod alter_table_set_not_null;
pub mod alter_view_statement;
pub mod call_statement;
pub mod column_alias_in_where;
pub mod comment_without_space;
pub mod consecutive_semicolons;
pub mod create_index_if_not_exists;
pub mod create_or_replace;
pub mod create_schema_statement;
pub mod create_sequence_statement;
pub mod create_table_without_primary_key;
pub mod create_temp_table;
pub mod create_trigger_statement;
pub mod create_view_with_select_star;
pub mod cross_database_reference;
pub mod delete_without_where;
pub mod drop_column_if_exists;
pub mod drop_index;
pub mod drop_schema_statement;
pub mod drop_table_if_exists;
pub mod drop_view_if_exists;
pub mod duplicate_alias;
pub mod duplicate_column_in_create;
pub mod duplicate_condition;
pub mod duplicate_cte_names;
pub mod duplicate_join;
pub mod duplicate_select_column;
pub mod empty_in_list;
pub mod empty_string_comparison;
pub mod execute_statement;
pub mod explain_statement;
pub mod grant_all_privileges;
pub mod insert_ignore;
pub mod insert_or_replace;
pub mod insert_overwrite;
pub mod insert_without_column_list;
pub mod keyword_identifier;
pub mod lock_table_statement;
pub mod merge_statement;
pub mod multiple_primary_keys;
pub mod negated_is_null;
pub mod non_deterministic_function;
pub mod null_in_not_in;
pub mod on_conflict_clause;
pub mod order_by_in_view;
pub mod recursive_cte;
pub mod select_for_update;
pub mod select_into_table;
pub mod select_without_from;
pub mod self_alias;
pub mod set_variable_statement;
pub mod subquery_without_alias;
pub mod truncate_table;
pub mod unused_cte;
pub mod unused_table_alias;
pub mod update_set_duplicate;
pub mod update_without_where;
pub mod where_tautology;

use sqlparser::ast::{
    Distinct, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArgumentClause,
    FunctionArguments, GroupByExpr, Ident, JoinConstraint, JoinOperator, NamedWindowExpr,
    OrderByExpr, Query, Select, SelectItem, SetExpr, Subscript, TableFactor, TableWithJoins,
    WindowSpec, WindowType,
};
use sqlparser::tokenizer::Location;
use sqrust_core::{FileContext, TokenKind};
use std::collections::HashMap;

/// Words that may stand between `CREATE` and the kind of object it creates.
const CREATE_MODIFIERS: &[&str] = &[
    "OR",
    "REPLACE",
    "ALTER",
    "TEMP",
    "TEMPORARY",
    "LOCAL",
    "GLOBAL",
    "VOLATILE",
    "TRANSIENT",
    "UNLOGGED",
    "EXTERNAL",
    "MATERIALIZED",
    "SECURE",
    "RECURSIVE",
    "FORCE",
    "CONSTRAINT",
    "EVENT",
    "ALGORITHM",
    "DEFINER",
    "SQL",
    "SECURITY",
    "INVOKER",
];

/// A key that two names share if the database takes them for the same name.
/// Case never counts in some dialects. In the others double quotes keep it.
pub(crate) fn identifier_key(ident: &Ident, dialect: Option<&str>) -> String {
    let ignores_case = matches!(dialect, Some("mysql" | "bigquery" | "duckdb"));
    if ident.quote_style == Some('"') && !ignores_case {
        return ident.value.clone();
    }
    match dialect {
        Some("snowflake" | "ansi") => ident.value.to_ascii_uppercase(),
        _ => ident.value.to_ascii_lowercase(),
    }
}

/// The second use of each name that occurs more than once. A name has several
/// parts if it is qualified, as in `o.id`.
pub(crate) fn repeated_names<'a>(
    names: impl IntoIterator<Item = &'a [Ident]>,
    dialect: Option<&str>,
) -> Vec<&'a [Ident]> {
    let mut uses: HashMap<Vec<String>, usize> = HashMap::new();
    names
        .into_iter()
        .filter(|name| {
            let key = name.iter().map(|part| identifier_key(part, dialect));
            let count = uses.entry(key.collect()).or_insert(0);
            *count += 1;
            *count == 2
        })
        .collect()
}

/// A name for use in a message, without quotes.
pub(crate) fn display_name(name: &[Ident]) -> String {
    let parts: Vec<&str> = name.iter().map(|part| part.value.as_str()).collect();
    parts.join(".")
}

/// The line and column where a name from the syntax tree starts. The parser has
/// no place for a few, such as an alias in single quotes. Those get (1, 1).
pub(crate) fn name_position(ctx: &FileContext, name: &[Ident]) -> (usize, usize) {
    let start = name
        .first()
        .and_then(|part| offset_of(ctx.sql(), part.span.start));
    ctx.line_col(start.unwrap_or(0))
}

/// The line and column of the last `keyword` before `end`. The syntax tree says
/// where the names in a statement are, but not the keyword that starts it.
pub(crate) fn keyword_before(ctx: &FileContext, keyword: &str, end: Location) -> (usize, usize) {
    let end = offset_of(ctx.sql(), end).unwrap_or(0);
    ctx.tokens()
        .iter()
        .take_while(|token| token.start < end)
        .filter(|token| token.is_word(&ctx.source, keyword))
        .last()
        .map_or((1, 1), |token| ctx.line_col(token.start))
}

/// The offset of a place in the text that was parsed. It holds for `source` too,
/// where the column may differ after a Jinja tag with an accent in it.
fn offset_of(text: &str, location: Location) -> Option<usize> {
    let line_start = match location.line.checked_sub(2) {
        None => 0,
        Some(n) => text.match_indices('\n').nth(n as usize)?.0 + 1,
    };
    let column = location.column.checked_sub(1)? as usize;
    let (start, _) = text[line_start..].char_indices().nth(column)?;
    Some(line_start + start)
}

/// Each statement that creates an object of the given kind, as the indexes of
/// two tokens: `CREATE` and the kind. Only the word in that place counts, so
/// `CREATE TABLE t (sequence INT)` creates no sequence.
pub(crate) fn find_create(ctx: &FileContext, kind: &str) -> Vec<(usize, usize)> {
    let tokens = ctx.tokens();
    let is_word = |i: usize, word: &str| tokens[i].is_word(&ctx.source, word);
    let is_symbol = |i: usize, symbol: char| tokens[i].is_symbol(&ctx.source, symbol);
    (0..tokens.len())
        .filter(|&i| is_word(i, "CREATE"))
        // `GRANT CREATE TABLE, CREATE VIEW ON ...` and `SHOW CREATE TABLE t`.
        .filter(|&i| {
            let names_a_privilege = |i| ["GRANT", "REVOKE", "SHOW"].iter().any(|w| is_word(i, w));
            i == 0 || !(is_symbol(i - 1, ',') || names_a_privilege(i - 1))
        })
        .filter_map(|create| {
            let found = (create + 1..tokens.len()).find(|&i| {
                // The values in ``DEFINER = `root`@localhost``.
                let is_value = is_symbol(i - 1, '=') || is_symbol(i - 1, '@');
                tokens[i].kind == TokenKind::Word
                    && !is_value
                    && !CREATE_MODIFIERS.iter().any(|word| is_word(i, word))
            })?;
            is_word(found, kind).then_some((create, found))
        })
        .collect()
}

type Visit<'a> = &'a mut dyn FnMut(&Expr);

/// Calls `visit` for every expression in the query, its CTEs and its subqueries,
/// except for the rows of `VALUES` and the counts of `LIMIT` and `OFFSET`.
///
/// sqlparser has a visitor too, but behind a feature that needs one more crate.
pub(crate) fn visit_query(query: &Query, visit: Visit) {
    for cte in query.with.iter().flat_map(|with| &with.cte_tables) {
        visit_query(&cte.query, visit);
    }
    visit_body(&query.body, visit);
    if let Some(order_by) = &query.order_by {
        visit_order_by(&order_by.exprs, visit);
    }
}

fn visit_body(body: &SetExpr, visit: Visit) {
    match body {
        SetExpr::Select(select) => visit_select(select, visit),
        SetExpr::Query(query) => visit_query(query, visit),
        SetExpr::SetOperation { left, right, .. } => {
            visit_body(left, visit);
            visit_body(right, visit);
        }
        SetExpr::Values(_) | SetExpr::Insert(_) | SetExpr::Update(_) | SetExpr::Table(_) => {}
    }
}

fn visit_select(select: &Select, visit: Visit) {
    if let Some(Distinct::On(exprs)) = &select.distinct {
        visit_all(exprs, visit);
    }
    for item in &select.projection {
        if let SelectItem::UnnamedExpr(expr) | SelectItem::ExprWithAlias { expr, .. } = item {
            visit_expr(expr, visit);
        }
    }
    for table in &select.from {
        visit_joins(table, visit);
    }
    visit_all(select.lateral_views.iter().map(|v| &v.lateral_view), visit);
    visit_all(select.prewhere.iter().chain(&select.selection), visit);
    if let GroupByExpr::Expressions(exprs, _) = &select.group_by {
        visit_all(exprs, visit);
    }
    visit_all(&select.cluster_by, visit);
    visit_all(&select.distribute_by, visit);
    visit_all(&select.sort_by, visit);
    visit_all(select.having.iter().chain(&select.qualify), visit);
    for window in &select.named_window {
        if let NamedWindowExpr::WindowSpec(spec) = &window.1 {
            visit_window(spec, visit);
        }
    }
}

fn visit_joins(table: &TableWithJoins, visit: Visit) {
    visit_table(&table.relation, visit);
    for join in &table.joins {
        visit_table(&join.relation, visit);
        if let JoinOperator::AsOf {
            match_condition, ..
        } = &join.join_operator
        {
            visit_expr(match_condition, visit);
        }
        if let Some(JoinConstraint::On(condition)) = join_constraint(&join.join_operator) {
            visit_expr(condition, visit);
        }
    }
}

/// What follows the joined table, or `None` for a kind of join that has no `ON`.
pub(crate) fn join_constraint(join: &JoinOperator) -> Option<&JoinConstraint> {
    match join {
        JoinOperator::Inner(constraint)
        | JoinOperator::LeftOuter(constraint)
        | JoinOperator::RightOuter(constraint)
        | JoinOperator::FullOuter(constraint)
        | JoinOperator::Semi(constraint)
        | JoinOperator::LeftSemi(constraint)
        | JoinOperator::RightSemi(constraint)
        | JoinOperator::Anti(constraint)
        | JoinOperator::LeftAnti(constraint)
        | JoinOperator::RightAnti(constraint)
        | JoinOperator::AsOf { constraint, .. } => Some(constraint),
        JoinOperator::CrossJoin | JoinOperator::CrossApply | JoinOperator::OuterApply => None,
    }
}

fn visit_table(table: &TableFactor, visit: Visit) {
    match table {
        TableFactor::Table { args, .. } => {
            visit_args(args.iter().flat_map(|args| &args.args), visit);
        }
        TableFactor::Function { args, .. } => visit_args(args, visit),
        TableFactor::Derived { subquery, .. } => visit_query(subquery, visit),
        TableFactor::TableFunction { expr, .. }
        | TableFactor::JsonTable {
            json_expr: expr, ..
        }
        | TableFactor::OpenJsonTable {
            json_expr: expr, ..
        } => visit_expr(expr, visit),
        TableFactor::UNNEST { array_exprs, .. } => visit_all(array_exprs, visit),
        TableFactor::NestedJoin {
            table_with_joins, ..
        } => visit_joins(table_with_joins, visit),
        TableFactor::Pivot { table, .. }
        | TableFactor::Unpivot { table, .. }
        | TableFactor::MatchRecognize { table, .. } => visit_table(table, visit),
    }
}

/// Calls `visit` for the expression and everything inside it, subqueries
/// included.
pub(crate) fn visit_expr(expr: &Expr, visit: Visit) {
    visit(expr);
    match expr {
        Expr::IsFalse(inner)
        | Expr::IsNotFalse(inner)
        | Expr::IsTrue(inner)
        | Expr::IsNotTrue(inner)
        | Expr::IsNull(inner)
        | Expr::IsNotNull(inner)
        | Expr::IsUnknown(inner)
        | Expr::IsNotUnknown(inner)
        | Expr::Nested(inner)
        | Expr::OuterJoin(inner)
        | Expr::Prior(inner)
        | Expr::UnaryOp { expr: inner, .. }
        | Expr::Cast { expr: inner, .. }
        | Expr::Convert { expr: inner, .. }
        | Expr::Extract { expr: inner, .. }
        | Expr::Ceil { expr: inner, .. }
        | Expr::Floor { expr: inner, .. }
        | Expr::Collate { expr: inner, .. }
        | Expr::Named { expr: inner, .. }
        | Expr::JsonAccess { value: inner, .. }
        | Expr::CompositeAccess { expr: inner, .. } => visit_expr(inner, visit),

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
        | Expr::SimilarTo {
            expr: left,
            pattern: right,
            ..
        }
        | Expr::RLike {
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
        } => {
            visit_expr(left, visit);
            visit_expr(right, visit);
        }

        Expr::Between {
            expr, low, high, ..
        } => {
            visit_all([expr.as_ref(), low, high], visit);
        }
        Expr::InList { expr, list, .. } => {
            visit_expr(expr, visit);
            visit_all(list, visit);
        }
        Expr::InSubquery { expr, subquery, .. } => {
            visit_expr(expr, visit);
            visit_query(subquery, visit);
        }
        Expr::Exists { subquery, .. } | Expr::Subquery(subquery) => visit_query(subquery, visit),
        Expr::Case {
            operand,
            conditions,
            results,
            else_result,
        } => {
            visit_all(operand.as_deref(), visit);
            visit_all(conditions.iter().chain(results), visit);
            visit_all(else_result.as_deref(), visit);
        }

        Expr::Function(function) => visit_function(function, visit),
        Expr::Method(method) => {
            visit_expr(&method.expr, visit);
            for function in &method.method_chain {
                visit_function(function, visit);
            }
        }
        Expr::Substring {
            expr,
            substring_from,
            substring_for,
            ..
        } => {
            visit_expr(expr, visit);
            visit_all(substring_from.as_deref(), visit);
            visit_all(substring_for.as_deref(), visit);
        }
        Expr::Trim {
            expr,
            trim_what,
            trim_characters,
            ..
        } => {
            visit_expr(expr, visit);
            visit_all(trim_what.as_deref(), visit);
            visit_all(trim_characters.iter().flatten(), visit);
        }
        Expr::Overlay {
            expr,
            overlay_what,
            overlay_from,
            overlay_for,
        } => {
            visit_all([expr.as_ref(), overlay_what, overlay_from], visit);
            visit_all(overlay_for.as_deref(), visit);
        }

        Expr::GroupingSets(sets) | Expr::Cube(sets) | Expr::Rollup(sets) => {
            visit_all(sets.iter().flatten(), visit);
        }
        Expr::Tuple(items) | Expr::Struct { values: items, .. } => visit_all(items, visit),
        Expr::Array(array) => visit_all(&array.elem, visit),
        Expr::Dictionary(fields) => visit_all(fields.iter().map(|f| f.value.as_ref()), visit),
        Expr::Map(map) => {
            for entry in &map.entries {
                visit_all([entry.key.as_ref(), &entry.value], visit);
            }
        }
        Expr::MapAccess { column, keys } => {
            visit_expr(column, visit);
            visit_all(keys.iter().map(|key| &key.key), visit);
        }
        Expr::Subscript { expr, subscript } => {
            visit_expr(expr, visit);
            match subscript.as_ref() {
                Subscript::Index { index } => visit_expr(index, visit),
                Subscript::Slice {
                    lower_bound,
                    upper_bound,
                    stride,
                } => {
                    visit_all(lower_bound.iter().chain(upper_bound).chain(stride), visit);
                }
            }
        }
        Expr::Interval(interval) => visit_expr(&interval.value, visit),
        Expr::Lambda(lambda) => visit_expr(&lambda.body, visit),

        Expr::Identifier(_)
        | Expr::CompoundIdentifier(_)
        | Expr::Value(_)
        | Expr::IntroducedString { .. }
        | Expr::TypedString { .. }
        | Expr::MatchAgainst { .. }
        | Expr::Wildcard(_)
        | Expr::QualifiedWildcard(..) => {}
    }
}

fn visit_function(function: &Function, visit: Visit) {
    for arguments in [&function.parameters, &function.args] {
        match arguments {
            FunctionArguments::None => {}
            FunctionArguments::Subquery(query) => visit_query(query, visit),
            FunctionArguments::List(list) => {
                visit_args(&list.args, visit);
                for clause in &list.clauses {
                    if let FunctionArgumentClause::OrderBy(order_by) = clause {
                        visit_order_by(order_by, visit);
                    }
                }
            }
        }
    }
    visit_all(function.filter.as_deref(), visit);
    visit_order_by(&function.within_group, visit);
    if let Some(WindowType::WindowSpec(spec)) = &function.over {
        visit_window(spec, visit);
    }
}

fn visit_args<'a>(args: impl IntoIterator<Item = &'a FunctionArg>, visit: Visit) {
    for arg in args {
        let (FunctionArg::Named { arg, .. }
        | FunctionArg::ExprNamed { arg, .. }
        | FunctionArg::Unnamed(arg)) = arg;
        if let FunctionArgExpr::Expr(expr) = arg {
            visit_expr(expr, visit);
        }
    }
}

fn visit_window(spec: &WindowSpec, visit: Visit) {
    visit_all(&spec.partition_by, visit);
    visit_order_by(&spec.order_by, visit);
}

fn visit_order_by(items: &[OrderByExpr], visit: Visit) {
    visit_all(items.iter().map(|item| &item.expr), visit);
}

fn visit_all<'a>(exprs: impl IntoIterator<Item = &'a Expr>, visit: Visit) {
    for expr in exprs {
        visit_expr(expr, visit);
    }
}
