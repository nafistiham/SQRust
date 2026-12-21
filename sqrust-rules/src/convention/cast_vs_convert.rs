use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct CastVsConvert;

impl Rule for CastVsConvert {
    fn name(&self) -> &'static str {
        "Convention/CastVsConvert"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        super::foreign_calls(ctx, &["CONVERT"])
            .map(|(_, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "CONVERT() is dialect-specific — use CAST(expression AS type) for portable type conversion".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
