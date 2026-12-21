use super::{calls, diagnostics};
use crate::tree::closing_bracket;
use sqrust_core::{Diagnostic, FileContext, Rule, Token, TokenKind};
use std::ops::Range;

pub struct UndelimitedDateString;

/// The part of a BigQuery table name that a wildcard stands for. Those names have
/// no dashes.
const TABLE_SUFFIX: &str = "_TABLE_SUFFIX";

impl Rule for UndelimitedDateString {
    fn name(&self) -> &'static str {
        "Ambiguous/UndelimitedDateString"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let formatted = formatted_dates(ctx);
        let mut found = Vec::new();
        let mut is_table_suffix = false;
        for (i, token) in ctx.tokens().iter().enumerate() {
            if !is_in_comparison(ctx, token) {
                is_table_suffix = token.is_word(&ctx.source, TABLE_SUFFIX);
            }
            let text = token.text(&ctx.source).trim_matches(['\'', '"']);
            if token.kind != TokenKind::String || !is_compact_date(text) {
                continue;
            }
            let has_format = formatted.iter().any(|range| range.contains(&i));
            if has_format || is_table_suffix || is_before_suffix(ctx, i) {
                continue;
            }
            let (year, month, day) = (&text[..4], &text[4..6], &text[6..]);
            let message = format!(
                "Date string '{text}' uses compact YYYYMMDD format without separators; \
                 prefer ISO 8601 with dashes: '{year}-{month}-{day}'"
            );
            found.push((token.start, message));
        }
        diagnostics(ctx, self.name(), found)
    }
}

/// True for eight digits that can be a year, a month and a day.
fn is_compact_date(text: &str) -> bool {
    if text.len() != 8 || !text.bytes().all(|b| b.is_ascii_digit()) {
        return false;
    }
    let is_in = |part: &str, range: Range<u32>| part.parse().is_ok_and(|n| range.contains(&n));
    is_in(&text[..4], 1000..3000) && is_in(&text[4..6], 1..13) && is_in(&text[6..], 1..32)
}

/// True for what can be between a column and a value it is compared with.
fn is_in_comparison(ctx: &FileContext, token: &Token) -> bool {
    match token.kind {
        TokenKind::String => true,
        TokenKind::Symbol => "=<>!(,".contains(token.text(&ctx.source)),
        _ => ["BETWEEN", "AND", "IN", "NOT"]
            .iter()
            .any(|word| token.is_word(&ctx.source, word)),
    }
}

/// True for `'20240101' <= _TABLE_SUFFIX`.
fn is_before_suffix(ctx: &FileContext, string: usize) -> bool {
    let mut after = ctx.tokens()[string + 1..].iter();
    let next = after.find(|token| !"=<>!".contains(token.text(&ctx.source)));
    next.is_some_and(|token| token.is_word(&ctx.source, TABLE_SUFFIX))
}

/// The tokens inside each call that parses a date by a format it is given, such
/// as `TO_DATE('01/02/2024', 'MM/DD/YYYY')`.
pub(super) fn formatted_dates(ctx: &FileContext) -> Vec<Range<usize>> {
    const PARSERS: &[&str] = &[
        "TO_DATE",
        "TO_TIMESTAMP",
        "TO_TIMESTAMP_LTZ",
        "TO_TIMESTAMP_NTZ",
        "TO_TIMESTAMP_TZ",
        "TRY_TO_DATE",
        "TRY_TO_TIMESTAMP",
        "PARSE_DATE",
        "PARSE_DATETIME",
        "PARSE_TIMESTAMP",
        "STR_TO_DATE",
        "STRPTIME",
        "TRY_STRPTIME",
    ];
    let tokens = ctx.tokens();
    let arguments = |name: usize| {
        let open = name + 1;
        let inside = open + 1..closing_bracket(&ctx.source, tokens, open)?;
        let has_format = tokens[inside.clone()]
            .iter()
            .any(|t| t.depth == tokens[open].depth + 1 && t.is_symbol(&ctx.source, ','));
        has_format.then_some(inside)
    };
    let names = PARSERS.iter().flat_map(|name| calls(ctx, name));
    names.filter_map(arguments).collect()
}
