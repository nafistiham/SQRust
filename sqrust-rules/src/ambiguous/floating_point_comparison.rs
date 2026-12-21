use super::between_reversed_bounds::number_at;
use super::diagnostics;
use super::implicit_boolean_comparison::equality_checks;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct FloatingPointComparison;

const MESSAGE: &str = "Exact equality comparison with floating-point literal; floating-point values are imprecise — consider using a range check or ROUND()";

impl Rule for FloatingPointComparison {
    fn name(&self) -> &'static str {
        "Ambiguous/FloatingPointComparison"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let found = equality_checks(ctx)
            .into_iter()
            .filter(|(_, value)| is_decimal(ctx, *value))
            .map(|(operator, _)| (ctx.tokens()[operator].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}

/// True if a number with a decimal point, maybe with a sign, starts at token `i`.
fn is_decimal(ctx: &FileContext, i: usize) -> bool {
    let has_sign = ctx.tokens().get(i).is_some_and(|token| {
        token.is_symbol(&ctx.source, '-') || token.is_symbol(&ctx.source, '+')
    });
    number_at(ctx, i + usize::from(has_sign)).is_some_and(|(number, _)| number.contains('.'))
}
