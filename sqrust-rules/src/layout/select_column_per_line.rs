use super::{is_in_expression, phrase_at, starts_line};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct SelectColumnPerLine;

impl Rule for SelectColumnPerLine {
    fn name(&self) -> &'static str {
        "Layout/SelectColumnPerLine"
    }

    /// Columns on the line of the `SELECT` itself are fine: `SELECT a, b` is a
    /// list on one line, and only the lines after it hold a column each.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        select_lists(ctx)
            .flat_map(|first| {
                let next_line = (first..tokens.len()).find(|&i| starts_line(ctx, i));
                inline_commas(ctx, first, SELECT_LIST_ENDS)
                    .filter(move |&comma| next_line.is_some_and(|start| comma > start))
            })
            .map(|i| {
                let (line, col) = ctx.line_col(tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Multiple SELECT columns on one line; prefer placing each column expression on its own line".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// What can follow a SELECT list. A `{% set %}` block can hold a query without a
/// FROM, and then the next one starts right after it.
pub(super) const SELECT_LIST_ENDS: &[&[&str]] = &[
    &["WITH"],
    &["SELECT"],
    &["INTO"],
    &["FROM"],
    &["WHERE"],
    &["GROUP", "BY"],
    &["HAVING"],
    &["WINDOW"],
    &["QUALIFY"],
    &["ORDER", "BY"],
    &["LIMIT"],
    &["FETCH"],
    &["UNION"],
    &["INTERSECT"],
    &["EXCEPT"],
];

/// The first token of every SELECT list. The privilege in `GRANT SELECT,
/// INSERT ON t TO a, b` has none.
pub(super) fn select_lists(ctx: &FileContext) -> impl Iterator<Item = usize> + '_ {
    let tokens = ctx.tokens();
    let is = move |i: usize, words: &[&str]| {
        words
            .iter()
            .any(|word| tokens[i].is_word(&ctx.source, word))
    };
    (1..tokens.len()).filter(move |&i| {
        let is_privilege = (i > 1 && is(i - 2, &["GRANT", "REVOKE"]))
            || tokens[i].is_symbol(&ctx.source, ',')
            || is(i, &["ON"]);
        is(i - 1, &["SELECT"]) && !is_privilege
    })
}

/// The first comma on each line that has an item of its list before and after it
/// on that line. The list starts at token `first`, after a keyword, and lasts
/// until one of `ends` or the closing parenthesis. Commas in brackets are not
/// part of it.
pub(super) fn inline_commas<'a>(
    ctx: &'a FileContext,
    first: usize,
    ends: &'a [&'a [&'a str]],
) -> impl Iterator<Item = usize> + 'a {
    let tokens = ctx.tokens();
    let depth = tokens[first - 1].depth;
    let is_end = move |i: usize| {
        tokens[i].depth < depth
            || tokens[i].is_symbol(&ctx.source, ';')
            || (tokens[i].depth == depth
                && ends.iter().any(|words| phrase_at(ctx, i, words))
                && !is_in_expression(ctx, i))
    };
    let mut line_is_reported = false;
    (first..tokens.len())
        .take_while(move |&i| !is_end(i))
        .filter(move |&i| {
            if starts_line(ctx, i) {
                line_is_reported = false;
                return false;
            }
            let is_inline = !line_is_reported
                && tokens[i].depth == depth
                && tokens[i].is_symbol(&ctx.source, ',')
                && i + 1 < tokens.len()
                && !starts_line(ctx, i + 1)
                && !is_end(i + 1);
            line_is_reported |= is_inline;
            is_inline
        })
}
