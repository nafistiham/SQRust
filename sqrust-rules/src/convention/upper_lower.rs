use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UpperLower;

impl Rule for UpperLower {
    fn name(&self) -> &'static str {
        "Convention/UpperLower"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        super::foreign_calls(ctx, &["UCASE", "LCASE"])
            .map(|(name, i)| {
                let message = match name {
                    "UCASE" => {
                        "UCASE() is MySQL-specific — use UPPER() for portable string uppercasing"
                    }
                    _ => "LCASE() is MySQL-specific — use LOWER() for portable string lowercasing",
                };
                let (line, col) = ctx.line_col(ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: message.to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
