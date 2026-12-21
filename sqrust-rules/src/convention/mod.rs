pub mod no_null_default;
pub mod unnecessary_case_when;
pub mod leading_zero_numeric;
pub mod select_top_n;
pub mod boolean_comparison;
pub mod coalesce_null_arg;
pub mod exists_over_in;
pub mod like_tautology;
pub mod no_current_timestamp_in_where;
pub mod colon_cast;
pub mod concat_operator;
pub mod case_else;
pub mod coalesce;
pub mod comma_style;
pub mod count_star;
pub mod distinct_parenthesis;
pub mod if_null_function;
pub mod in_null_comparison;
pub mod in_single_value;
pub mod is_null;
pub mod like_percent_only;
pub mod like_without_wildcard;
pub mod no_char_type;
pub mod no_select_all;
pub mod no_using_clause;
pub mod not_equal;
pub mod order_by_with_offset;
pub mod select_distinct_star;
pub mod select_star;
pub mod trailing_comma;
pub mod unnecessary_else_null;
pub mod left_join;
pub mod join_condition_style;
pub mod explicit_alias;
pub mod or_instead_of_in;
pub mod redundant_alias;
pub mod nullable_concat;
pub mod explicit_join_type;
pub mod negated_not_like;
pub mod avoid_iif;
pub mod cast_vs_convert;
pub mod get_date;
pub mod explicit_column_alias;
pub mod len_function;
pub mod upper_lower;
pub mod prefer_extract;
pub mod no_if_function;
pub mod pivot_unpivot;
pub mod n_string_literal;
pub mod try_cast;
pub mod string_agg_separator;
pub mod top_n_without_order;
pub mod no_values_function;
pub mod no_decode_function;
pub mod no_charindex_function;
pub mod use_current_date;
pub mod nvl_function;
pub mod no_rownum;
pub mod no_minus_operator;
pub mod no_isnull_function;
pub mod no_dual_table;
pub mod no_sysdate;
pub mod no_nvl2;
pub mod no_table_hint;
pub mod prefer_ansi_trim;
pub mod no_ilike;
pub mod prefer_coalesce_over_null_case;
pub mod no_similar_to;
pub mod no_money_type;

use sqrust_core::{FileContext, Token};

/// True if the file's dialect has built in a function that standard SQL lacks.
/// For someone who chose that dialect it is no portability problem.
fn is_native(ctx: &FileContext, function: &str) -> bool {
    let native: &[&str] = match ctx.dialect.as_deref() {
        Some("bigquery") => &["IF", "IFNULL", "INSTR", "SAFE_CAST"],
        Some("duckdb") => &[
            "GROUP_CONCAT",
            "IF",
            "IFNULL",
            "INSTR",
            "LCASE",
            "LEN",
            "LISTAGG",
            "NOW",
            "TRY_CAST",
            "UCASE",
            "YEAR",
        ],
        Some("mysql") => &[
            "CONVERT",
            "GROUP_CONCAT",
            "IF",
            "IFNULL",
            "INSTR",
            "ISNULL",
            "LCASE",
            "LOCATE",
            "NOW",
            "SYSDATE",
            "UCASE",
            "VALUES",
            "YEAR",
        ],
        Some("postgres") | Some("postgresql") => &["CONVERT", "NOW"],
        Some("snowflake") => &[
            "CHARINDEX",
            "DECODE",
            "GETDATE",
            "IFNULL",
            "LEN",
            "LISTAGG",
            "NVL",
            "NVL2",
            "SYSDATE",
            "TRY_CAST",
            "YEAR",
        ],
        _ => &[],
    };
    native.contains(&function)
}

/// True if the file's dialect is one of `dialects`. For syntax, which the
/// function table above doesn't cover.
fn has_dialect(ctx: &FileContext, dialects: &[&str]) -> bool {
    match ctx.dialect.as_deref() {
        Some("postgresql") => dialects.contains(&"postgres"),
        Some(dialect) => dialects.contains(&dialect),
        None => false,
    }
}

/// Every call of a function in `names` that isn't native to the file's dialect:
/// its name as spelled in `names`, and the index of the token.
fn foreign_calls<'a>(
    ctx: &'a FileContext,
    names: &'a [&'static str],
) -> impl Iterator<Item = (&'static str, usize)> + 'a {
    ctx.tokens()
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[1].is_symbol(&ctx.source, '('))
        .filter_map(|(i, pair)| {
            let is_name = |name: &&str| pair[0].is_word(&ctx.source, name);
            Some((names.iter().copied().find(is_name)?, i))
        })
        .filter(|(name, _)| !is_native(ctx, name))
}

/// The arguments of the call whose name is token `name`, or `None` if it isn't
/// a call or its bracket is never closed. `f()` has one, which is empty.
fn arguments(ctx: &FileContext, name: usize) -> Option<Vec<&[Token]>> {
    let (open, rest) = ctx.tokens().get(name + 1..)?.split_first()?;
    if !open.is_symbol(&ctx.source, '(') {
        return None;
    }
    let close = rest.iter().position(|token| token.depth <= open.depth)?;
    let is_comma =
        |token: &Token| token.depth == open.depth + 1 && token.is_symbol(&ctx.source, ',');
    Some(rest[..close].split(is_comma).collect())
}

/// For each token, the word of `words` that applies to it: the last one before
/// it inside the same brackets, else the one that applies to the brackets.
fn clauses(ctx: &FileContext, words: &[&'static str]) -> Vec<Option<&'static str>> {
    let mut by_depth: Vec<Option<&'static str>> = Vec::new();
    let mut previous: Option<&Token> = None;
    let mut found = Vec::with_capacity(ctx.tokens().len());
    for token in ctx.tokens() {
        let outer = by_depth.last().copied().flatten();
        by_depth.resize(token.depth + 1, outer);
        found.push(by_depth[token.depth]);

        // The `ON` of `SELECT DISTINCT ON (a) b` starts no join condition.
        let after_distinct = previous.is_some_and(|p| p.is_word(&ctx.source, "DISTINCT"));
        let is_word = |word: &&str| token.is_word(&ctx.source, word);
        if token.is_symbol(&ctx.source, ';') {
            by_depth.clear();
        } else if let Some(word) = words.iter().copied().find(is_word) {
            if !(after_distinct && word == "ON") {
                by_depth[token.depth] = Some(word);
            }
        }
        previous = Some(token);
    }
    found
}

/// SQL to quote in a message: on one line, without comments, and `...` if long.
fn excerpt(ctx: &FileContext, tokens: &[Token]) -> String {
    const MAX_LENGTH: usize = 60;
    let mut text = String::new();
    let mut end = None;
    for token in tokens {
        if end.is_some_and(|end| end < token.start) {
            text.push(' ');
        }
        text.push_str(token.text(&ctx.source));
        end = Some(token.end);
    }
    if text.len() > MAX_LENGTH {
        "...".to_string()
    } else {
        text
    }
}
