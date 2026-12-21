pub mod arithmetic_operator_at_line_end;
pub mod max_statement_length;
pub mod long_lines;
pub mod tab_indentation;
pub mod trailing_newline;
pub mod single_space_after_comma;
pub mod trailing_whitespace;
pub mod space_before_comma;
pub mod trailing_blank_lines;
pub mod comment_spacing;
pub mod space_around_equals;
pub mod no_double_spaces;
pub mod statement_semicolons;
pub mod parenthesis_spacing;
pub mod max_blank_lines;
pub mod unicode_identifiers;
pub mod mixed_line_endings;
pub mod space_after_semicolon;
pub mod blank_line_between_statements;
pub mod leading_comma;
pub mod leading_operator;
pub mod nested_parentheses;
pub mod comment_style;
pub mod consistent_comment_style;
pub mod whitespace_before_semicolon;
pub mod max_identifier_length;
pub mod clause_on_new_line;
pub mod no_multiple_statements_on_line;
pub mod comparison_operator_spacing;
pub mod select_target_new_line;
pub mod set_operator_new_line;
pub mod arithmetic_operator_padding;
pub mod blank_line_after_cte;
pub mod consistent_quote_style;
pub mod space_around_concat_operator;
pub mod function_call_spacing;
pub mod indentation_consistency;
pub mod no_space_around_dot;
pub mod unnecessary_alias_quoting;
pub mod max_line_count;
pub mod no_space_after_unary_minus;
pub mod space_after_not;
pub mod space_before_in;
pub mod space_after_keyword;
pub mod no_space_inside_brackets;
pub mod space_after_as;
pub mod blank_line_between_ctes;
pub mod comma_after_last_column;
pub mod select_star_spacing;
pub mod alias_on_new_line;
pub mod no_space_before_open_paren;
pub mod closing_paren_new_line;
pub mod operator_at_line_start;
pub mod join_on_new_line;
pub mod select_column_per_line;
pub mod where_on_new_line;
pub mod having_on_new_line;
pub mod order_by_on_new_line;
pub mod limit_on_new_line;
pub mod group_by_on_new_line;
pub mod when_on_new_line;
pub mod case_end_new_line;
pub mod order_by_column_per_line;
pub mod group_by_column_per_line;
pub mod space_around_modulo;
pub mod space_around_bitwise_operator;

use sqrust_core::{line_col, FileContext};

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
        follows_one.then(|| line_col(&ctx.source, tokens[i].start))
    })
}
