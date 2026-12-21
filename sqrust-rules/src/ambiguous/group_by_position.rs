use super::{diagnostics, is_keyword};
use sqrust_core::{Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct GroupByPosition;

const MESSAGE: &str = "Avoid positional GROUP BY references; use column names";

impl Rule for GroupByPosition {
    fn name(&self) -> &'static str {
        "Ambiguous/GroupByPosition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        diagnostics(ctx, self.name(), find_positions(ctx, "GROUP", MESSAGE))
    }
}

/// Every column number in a `GROUP BY` or `ORDER BY` list.
pub(super) fn find_positions(
    ctx: &FileContext,
    keyword: &str,
    message: &str,
) -> Vec<(usize, String)> {
    by_lists(ctx, keyword)
        .flat_map(|(_, items)| items)
        .filter(|item| is_position(ctx, item))
        .map(|item| (item[0].start, message.to_string()))
        .collect()
}

/// The words that end a GROUP BY or ORDER BY list, if they are not the first in
/// an item. `ROWS`, `RANGE` and `GROUPS` start a window frame, and `SEPARATOR`
/// comes after the ORDER BY inside a `GROUP_CONCAT`.
const AFTER_BY_LIST: &[&str] = &[
    "HAVING",
    "ORDER",
    "LIMIT",
    "OFFSET",
    "FETCH",
    "FOR",
    "UNION",
    "INTERSECT",
    "EXCEPT",
    "MINUS",
    "QUALIFY",
    "WINDOW",
    "WITH",
    "ROWS",
    "RANGE",
    "GROUPS",
    "SEPARATOR",
];

/// Each `GROUP BY` or `ORDER BY` in the file: the token it starts with, and the
/// tokens of each item in its list.
pub(super) fn by_lists<'a>(
    ctx: &'a FileContext,
    keyword: &'a str,
) -> impl Iterator<Item = (usize, Vec<&'a [Token]>)> + 'a {
    let tokens = ctx.tokens();
    (0..tokens.len().saturating_sub(1)).filter_map(move |i| {
        let is_start =
            tokens[i].is_word(&ctx.source, keyword) && tokens[i + 1].is_word(&ctx.source, "BY");
        is_start.then(|| (i, by_items(ctx, i + 2)))
    })
}

fn by_items(ctx: &FileContext, first: usize) -> Vec<&[Token]> {
    let tokens = ctx.tokens();
    let depth = tokens[first - 1].depth;
    let mut items = Vec::new();
    let mut start = first;
    let mut end = first;
    while let Some(token) = tokens.get(end) {
        let is_outside = token.depth < depth || token.is_symbol(&ctx.source, ';');
        let ends_list = end > start && token.depth == depth && is_keyword(ctx, end, AFTER_BY_LIST);
        if is_outside || ends_list {
            break;
        }
        if token.depth == depth && token.is_symbol(&ctx.source, ',') {
            items.push(&tokens[start..end]);
            start = end + 1;
        }
        end += 1;
    }
    items.push(&tokens[start.min(end)..end]);
    items.retain(|item| !item.is_empty());
    items
}

/// An item of a GROUP BY or ORDER BY list without `ASC`, `DESC`, `NULLS FIRST`
/// or `NULLS LAST` at its end.
pub(super) fn without_order<'a>(ctx: &FileContext, mut item: &'a [Token]) -> &'a [Token] {
    let is = |token: &Token, word| token.is_word(&ctx.source, word);
    if let [rest @ .., nulls, place] = item {
        if is(nulls, "NULLS") && (is(place, "FIRST") || is(place, "LAST")) {
            item = rest;
        }
    }
    match item {
        [rest @ .., last] if !rest.is_empty() && (is(last, "ASC") || is(last, "DESC")) => rest,
        _ => item,
    }
}

/// True if an ORDER BY item says `ASC` or `DESC`, and `None` if a template does
/// that instead.
pub(super) fn has_direction(ctx: &FileContext, item: &[Token]) -> Option<bool> {
    let rest = without_order(ctx, item);
    let last = item.last()?;
    if last.kind == TokenKind::Jinja {
        return None;
    }
    let is_direction =
        |token: &Token| token.is_word(&ctx.source, "ASC") || token.is_word(&ctx.source, "DESC");
    Some(item[rest.len()..].iter().any(is_direction))
}

/// True if a GROUP BY or ORDER BY item is the number of a column.
pub(super) fn is_position(ctx: &FileContext, item: &[Token]) -> bool {
    match without_order(ctx, item) {
        [number] => number.text(&ctx.source).bytes().all(|b| b.is_ascii_digit()),
        _ => false,
    }
}
