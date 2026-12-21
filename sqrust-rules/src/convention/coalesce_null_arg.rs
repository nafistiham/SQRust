use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CoalesceNullArg;

impl Rule for CoalesceNullArg {
    fn name(&self) -> &'static str {
        "Convention/CoalesceNullArg"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        ctx.tokens()
            .iter()
            .enumerate()
            .filter(|(i, token)| {
                token.is_word(&ctx.source, "COALESCE") && has_null_argument(ctx, *i)
            })
            .map(|(_, token)| {
                let (line, col) = ctx.line_col(token.start);
                Diagnostic {
                    rule: self.name(),
                    message: "NULL argument in COALESCE() is redundant; COALESCE skips NULL values automatically".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if an argument of the call at token `name` is `NULL` and nothing else.
fn has_null_argument(ctx: &FileContext, name: usize) -> bool {
    super::arguments(ctx, name)
        .unwrap_or_default()
        .iter()
        .any(|arg| matches!(arg, [token] if token.is_word(&ctx.source, "NULL")))
}
