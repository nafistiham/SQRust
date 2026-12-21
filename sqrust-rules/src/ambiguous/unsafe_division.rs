use super::between_reversed_bounds::number_at;
use super::{diagnostics, is_dialect};
use crate::tree::closing_bracket;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct UnsafeDivision;

const MESSAGE: &str = "Division without NULLIF guard may produce divide-by-zero errors; \
     consider using expr / NULLIF(denominator, 0)";

impl Rule for UnsafeDivision {
    fn name(&self) -> &'static str {
        "Ambiguous/UnsafeDivision"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let found = (0..tokens.len())
            .filter(|&i| is_division(ctx, i) && i + 1 < tokens.len() && !is_never_zero(ctx, i + 1))
            .map(|i| (tokens[i].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}

fn is_division(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let is_slash = |i: usize| tokens.get(i).is_some_and(|t| t.is_symbol(&ctx.source, '/'));
    let is_double = is_slash(i + 1) || (i > 0 && is_slash(i - 1));
    is_slash(i) && !is_double && !is_in_stage_path(ctx, i)
}

/// True for the slashes of `@stage/orders/2024/`. In MySQL `@total` is a
/// variable.
fn is_in_stage_path(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    if is_dialect(ctx, &["mysql"]) {
        return false;
    }
    let mut start = i;
    while start > 0 && tokens[start - 1].end == tokens[start].start {
        start -= 1;
    }
    tokens[start..i]
        .iter()
        .any(|t| t.is_symbol(&ctx.source, '@'))
}

/// True if the denominator at token `i` is a constant or has a guard. A literal
/// zero is for DivisionByZero to report.
fn is_never_zero(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let Some(token) = tokens.get(i) else {
        return false;
    };
    if token.is_symbol(&ctx.source, '-') || token.is_symbol(&ctx.source, '+') {
        return is_never_zero(ctx, i + 1);
    }
    let is_guard = |i: usize| tokens[i].is_word(&ctx.source, "NULLIF");
    if let Some(close) = closing_bracket(&ctx.source, tokens, i) {
        let mut inside = i + 1..close;
        let is_constant = |i: usize| tokens[i].kind == TokenKind::Symbol || is_number(ctx, i);
        // In `(NULLIF(a, 0) + b)` the guard is only a part.
        let is_whole = || closing_bracket(&ctx.source, tokens, i + 2) == Some(close - 1);
        return inside.all(is_constant) || (is_guard(i + 1) && is_whole());
    }
    is_guard(i) || number_at(ctx, i).is_some()
}

fn is_number(ctx: &FileContext, i: usize) -> bool {
    ctx.tokens()[i]
        .text(&ctx.source)
        .starts_with(|c: char| c.is_ascii_digit())
}
