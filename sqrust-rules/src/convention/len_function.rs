use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct LenFunction;

impl Rule for LenFunction {
    fn name(&self) -> &'static str {
        "Convention/LenFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        super::foreign_calls(ctx, &["LEN"])
            .map(|(_, i)| {
                let (line, col) = ctx.line_col(ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "LEN() is SQL Server-specific — use LENGTH() for portable string length"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
