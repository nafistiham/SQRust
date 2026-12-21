use super::diagnostics;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct BetweenReversedBounds;

impl Rule for BetweenReversedBounds {
    fn name(&self) -> &'static str {
        "Ambiguous/BetweenReversedBounds"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let mut found = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            let Some((low, high)) = bounds(ctx, i).filter(|(low, high)| low > high) else {
                continue;
            };
            let is_negated = i > 0 && tokens[i - 1].is_word(&ctx.source, "NOT");
            let result = if is_negated { "true" } else { "false" };
            let message = format!(
                "BETWEEN bounds appear reversed ({low} AND {high}) — condition is always {result}"
            );
            found.push((token.start, message));
        }
        diagnostics(ctx, self.name(), found)
    }
}

/// The bounds of the BETWEEN at token `i`, if both are plain numbers.
fn bounds(ctx: &FileContext, i: usize) -> Option<(f64, f64)> {
    let tokens = ctx.tokens();
    if !tokens[i].is_word(&ctx.source, "BETWEEN") {
        return None;
    }
    let (low, and) = signed_number(ctx, i + 1)?;
    if !tokens.get(and)?.is_word(&ctx.source, "AND") {
        return None;
    }
    let (high, after) = signed_number(ctx, and + 1)?;
    // In `2 * 60` the number is only the start of the bound.
    let goes_on = tokens.get(after).is_some_and(|token| {
        token.kind == TokenKind::Symbol && !"),;]".contains(token.text(&ctx.source))
    });
    (!goes_on).then_some((low, high))
}

fn signed_number(ctx: &FileContext, i: usize) -> Option<(f64, usize)> {
    let is_negative = ctx.tokens().get(i)?.is_symbol(&ctx.source, '-');
    let (number, end) = number_at(ctx, i + usize::from(is_negative))?;
    let number: f64 = number.parse().ok()?;
    Some((if is_negative { -number } else { number }, end))
}

/// The number that starts at token `i`, as written, and the token after it.
/// The parts of `1.5` are separate tokens.
pub(super) fn number_at(ctx: &FileContext, i: usize) -> Option<(&str, usize)> {
    let tokens = ctx.tokens();
    let start = tokens.get(i)?.start;
    let mut end = i;
    while let Some(token) = tokens.get(end) {
        let continues = end == i || token.start == tokens[end - 1].end;
        let is_part = token.kind == TokenKind::Word || token.is_symbol(&ctx.source, '.');
        if !continues || !is_part {
            break;
        }
        end += 1;
    }
    let text = &ctx.source[start..tokens[end.max(i + 1) - 1].end];
    let is_number = text.contains(|c: char| c.is_ascii_digit())
        && !text.starts_with(|c: char| c.is_alphabetic() || c == '_')
        && text.parse::<f64>().is_ok();
    is_number.then_some((text, end))
}
