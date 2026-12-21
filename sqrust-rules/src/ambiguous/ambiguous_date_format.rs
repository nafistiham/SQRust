use super::diagnostics;
use super::undelimited_date_string::formatted_dates;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct AmbiguousDateFormat;

const MESSAGE: &str = "Date literal uses slash-separated format which is locale-dependent (MM/DD vs DD/MM); use ISO 8601 format ('YYYY-MM-DD') instead";

impl Rule for AmbiguousDateFormat {
    fn name(&self) -> &'static str {
        "Ambiguous/AmbiguousDateFormat"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let formatted = formatted_dates(ctx);
        let found = ctx
            .tokens()
            .iter()
            .enumerate()
            .filter(|(i, token)| {
                token.kind == TokenKind::String
                    && is_slash_date(token.text(&ctx.source).trim_matches(['\'', '"']))
                    && !formatted.iter().any(|range| range.contains(i))
            })
            .map(|(_, token)| (token.start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}

/// True for `D/M/YY` or `DD/MM/YYYY`, maybe with a time after it. A year in
/// front leaves no doubt.
fn is_slash_date(text: &str) -> bool {
    let text = text.trim();
    let date = text.split([' ', 'T']).next().unwrap_or(text);
    let mut parts = date.split('/');
    let (Some(first), Some(second), Some(year), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    let is_number = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let is_day = |part: &str| matches!(part.len(), 1 | 2) && is_number(part);
    let can_be_first = first.parse().is_ok_and(|n: u32| n <= 31);
    is_day(first)
        && can_be_first
        && is_day(second)
        && matches!(year.len(), 2 | 4)
        && is_number(year)
}
