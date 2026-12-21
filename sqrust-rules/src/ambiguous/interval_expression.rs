use super::diagnostics;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct IntervalExpression;

const MESSAGE: &str = "INTERVAL expression syntax varies across databases — \
     SQL Server uses DATEADD(), MySQL/BigQuery use INTERVAL N UNIT, \
     PostgreSQL uses INTERVAL 'N unit'; consider using a date \
     arithmetic function abstraction";

impl Rule for IntervalExpression {
    fn name(&self) -> &'static str {
        "Ambiguous/IntervalExpression"
    }

    // DateArithmetic, DateaddFunction and AddMonthsFunction recommend INTERVAL.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let found = (0..tokens.len())
            .filter(|&i| tokens[i].is_word(&ctx.source, "INTERVAL") && has_value(ctx, i))
            .map(|i| (tokens[i].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}

/// True for `INTERVAL '1' DAY` or `INTERVAL (n) DAY`. A column can have the same
/// name.
fn has_value(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let is_qualified = i > 0 && tokens[i - 1].is_symbol(&ctx.source, '.');
    let is_value = tokens.get(i + 1).is_some_and(|next| {
        let starts_value = |c: char| c.is_ascii_digit() || matches!(c, '-' | '(');
        matches!(next.kind, TokenKind::String | TokenKind::Jinja)
            || next.text(&ctx.source).starts_with(starts_value)
    });
    is_value && !is_qualified
}
