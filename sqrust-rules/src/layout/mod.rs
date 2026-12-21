pub mod alias_on_new_line;
pub mod arithmetic_operator_at_line_end;
pub mod arithmetic_operator_padding;
pub mod blank_line_after_cte;
pub mod blank_line_between_ctes;
pub mod blank_line_between_statements;
pub mod case_end_new_line;
pub mod clause_on_new_line;
pub mod closing_paren_new_line;
pub mod comma_after_last_column;
pub mod comment_spacing;
pub mod comment_style;
pub mod comparison_operator_spacing;
pub mod consistent_comment_style;
pub mod consistent_quote_style;
pub mod function_call_spacing;
pub mod group_by_column_per_line;
pub mod group_by_on_new_line;
pub mod having_on_new_line;
pub mod indentation_consistency;
pub mod join_on_new_line;
pub mod leading_comma;
pub mod leading_operator;
pub mod limit_on_new_line;
pub mod long_lines;
pub mod max_blank_lines;
pub mod max_identifier_length;
pub mod max_line_count;
pub mod max_statement_length;
pub mod mixed_line_endings;
pub mod nested_parentheses;
pub mod no_double_spaces;
pub mod no_multiple_statements_on_line;
pub mod no_space_after_unary_minus;
pub mod no_space_around_dot;
pub mod no_space_before_open_paren;
pub mod no_space_inside_brackets;
pub mod operator_at_line_start;
pub mod order_by_column_per_line;
pub mod order_by_on_new_line;
pub mod parenthesis_spacing;
pub mod select_column_per_line;
pub mod select_star_spacing;
pub mod select_target_new_line;
pub mod set_operator_new_line;
pub mod single_space_after_comma;
pub mod space_after_as;
pub mod space_after_keyword;
pub mod space_after_not;
pub mod space_after_semicolon;
pub mod space_around_bitwise_operator;
pub mod space_around_concat_operator;
pub mod space_around_equals;
pub mod space_around_modulo;
pub mod space_before_comma;
pub mod space_before_in;
pub mod statement_semicolons;
pub mod tab_indentation;
pub mod trailing_blank_lines;
pub mod trailing_newline;
pub mod trailing_whitespace;
pub mod unicode_identifiers;
pub mod unnecessary_alias_quoting;
pub mod when_on_new_line;
pub mod where_on_new_line;
pub mod whitespace_before_semicolon;

use sqrust_core::{FileContext, TokenKind};

/// True if the tokens from `i` on are the given keywords in a row.
pub(crate) fn phrase_at(ctx: &FileContext, i: usize, words: &[&str]) -> bool {
    let tokens = ctx.tokens();
    tokens.len() >= i + words.len()
        && words
            .iter()
            .zip(&tokens[i..])
            .all(|(word, token)| token.is_word(&ctx.source, word))
}

/// The line and column of every `clause` that has one of `earlier` before it on
/// the same line. Both have to be in the same parentheses, so the `FROM` in
/// `EXTRACT(YEAR FROM d)` is not taken for the clause.
pub(crate) fn clause_after_on_same_line<'a>(
    ctx: &'a FileContext,
    clause: &'a [&'a str],
    earlier: &'a [&'a [&'a str]],
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let tokens = ctx.tokens();
    let mut line_start = 0;
    (0..tokens.len()).filter_map(move |i| {
        if i > 0 && ctx.source[tokens[i - 1].start..tokens[i].start].contains('\n') {
            line_start = i;
        }
        let follows_one = phrase_at(ctx, i, clause)
            && (line_start..i).any(|j| {
                tokens[j].depth == tokens[i].depth
                    && earlier.iter().any(|words| phrase_at(ctx, j, words))
            });
        follows_one.then(|| ctx.line_col(tokens[i].start))
    })
}

/// True if a token is the first one on its line. A line break inside a comment
/// doesn't count, and neither does a `{% %}` tag before the token.
pub(crate) fn starts_line(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    i == 0
        || (tokens[i - 1].end..tokens[i].start)
            .any(|at| ctx.source.as_bytes()[at] == b'\n' && ctx.skip_map().is_code(at))
}

/// True if the statement around a token is on more than one line. Inside
/// parentheses, only the text between them counts, so the `ORDER BY` of
/// `OVER (ORDER BY a, b)` is on one line wherever the window is.
pub(crate) fn spans_lines(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let is_outside = |j: usize| tokens[j].depth < tokens[i].depth;

    let mut first = i;
    while !starts_statement(ctx, first) {
        if starts_line(ctx, first) {
            return true;
        }
        if is_outside(first - 1) {
            break;
        }
        first -= 1;
    }
    for (j, token) in tokens.iter().enumerate().skip(i + 1) {
        if token.is_symbol(&ctx.source, ';') {
            return false;
        }
        if starts_line(ctx, j) {
            return true;
        }
        if is_outside(j) {
            return false;
        }
    }
    false
}

/// True if a token is the first one of a statement. The tags at the top of a
/// dbt model, such as `{{ config(...) }}`, are not part of the query.
pub(crate) fn starts_statement(ctx: &FileContext, i: usize) -> bool {
    let before = &ctx.tokens()[..i];
    before
        .last()
        .is_some_and(|token| token.is_symbol(&ctx.source, ';'))
        || before.iter().all(|token| token.kind == TokenKind::Jinja)
}

/// True for a clause keyword that is part of an expression: the `FROM` in
/// `a IS DISTINCT FROM b` and the `EXCEPT` in `SELECT * EXCEPT (a)`.
pub(crate) fn is_in_expression(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let Some(before) = i.checked_sub(1).map(|j| &tokens[j]) else {
        return false;
    };
    (tokens[i].is_word(&ctx.source, "FROM") && before.is_word(&ctx.source, "DISTINCT"))
        || (tokens[i].is_word(&ctx.source, "EXCEPT") && before.is_symbol(&ctx.source, '*'))
}
