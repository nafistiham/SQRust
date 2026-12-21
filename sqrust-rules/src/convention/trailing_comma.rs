use sqrust_core::{apply_edits, Diagnostic, FileContext, Region, Rule, TokenKind};
use std::ops::Range;

pub struct TrailingComma;

/// The keywords that end a SELECT list.
const TERMINATORS: &[&str] = &[
    "FROM",
    "WHERE",
    "GROUP",
    "HAVING",
    "ORDER",
    "LIMIT",
    "UNION",
    "INTERSECT",
    "EXCEPT",
];

impl Rule for TrailingComma {
    fn name(&self) -> &'static str {
        "Convention/TrailingComma"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_trailing_commas(ctx)
            .into_iter()
            .map(|comma| {
                let (line, col) = ctx.line_col(comma.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Trailing comma before SQL keyword".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_trailing_commas(ctx)
            .into_iter()
            .map(|comma| (comma, ""))
            .collect();
        apply_edits(&ctx.source, &edits)
    }
}

/// Every comma right before a keyword that ends the SELECT list.
///
/// The comma of `{% for c in cols %}{{ c }},{% endfor %} FROM t` also separates
/// the columns, so a tag in between rules it out.
fn find_trailing_commas(ctx: &FileContext) -> Vec<Range<usize>> {
    let tokens = ctx.tokens();
    let has_tag = |from: usize, to: usize| {
        (from..to).any(|i| ctx.skip_map().region(i) == Some(Region::Jinja))
    };
    (1..tokens.len())
        .filter(|&i| tokens[i - 1].is_symbol(&ctx.source, ',') && ends_list(ctx, i))
        .map(|i| (tokens[i - 1], tokens[i]))
        .filter(|(comma, keyword)| !has_tag(comma.end, keyword.start))
        .map(|(comma, _)| comma.start..comma.end)
        .collect()
}

/// True if token `i` starts a clause. A name can look like one, as in
/// `limit.id`, `order AS o` or `SELECT a, limit, b`.
fn ends_list(ctx: &FileContext, i: usize) -> bool {
    let is_word = |i: usize, word: &str| {
        ctx.tokens()
            .get(i)
            .is_some_and(|token| token.is_word(&ctx.source, word))
    };
    if !TERMINATORS.iter().any(|word| is_word(i, word)) {
        return false;
    }
    if is_word(i, "GROUP") || is_word(i, "ORDER") {
        return is_word(i + 1, "BY");
    }
    match ctx.tokens().get(i + 1) {
        None => true,
        Some(next) if next.kind == TokenKind::Symbol => {
            ["(", "@", "-", "*"].contains(&next.text(&ctx.source))
        }
        Some(_) => !is_word(i + 1, "AS") && !is_word(i + 1, "FROM"),
    }
}
