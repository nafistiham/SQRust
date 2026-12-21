use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct AvoidIif;

impl Rule for AvoidIif {
    fn name(&self) -> &'static str {
        "Convention/AvoidIif"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        super::foreign_calls(ctx, &["IIF"])
            .map(|(_, i)| {
                let (line, col) = ctx.line_col(ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "IIF() is SQL Server-specific — use CASE WHEN condition THEN value ELSE other END for portability"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
