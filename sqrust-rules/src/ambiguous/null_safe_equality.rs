use super::{diagnostics, is_dialect};
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct NullSafeEquality;

const MESSAGE: &str = "The <=> null-safe equality operator is MySQL/MariaDB-specific — use 'IS NOT DISTINCT FROM' (ANSI) or 'COALESCE(a, sentinel) = COALESCE(b, sentinel)' for portable null-safe comparison";

impl Rule for NullSafeEquality {
    fn name(&self) -> &'static str {
        "Ambiguous/NullSafeEquality"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if is_dialect(ctx, &["mysql"]) {
            return Vec::new();
        }
        let found = ctx
            .tokens()
            .iter()
            .filter(|token| {
                token.kind == TokenKind::Symbol && ctx.source[token.start..].starts_with("<=>")
            })
            .map(|token| (token.start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}
