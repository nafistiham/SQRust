use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct NoIFFunction;

impl Rule for NoIFFunction {
    fn name(&self) -> &'static str {
        "Convention/NoIFFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        super::foreign_calls(ctx, &["IF"])
            // `IF (a > b) THEN` is a statement. The function takes three arguments.
            .filter(|&(_, i)| super::arguments(ctx, i).is_some_and(|args| args.len() == 3))
            .map(|(_, i)| {
                let (line, col) = ctx.line_col(ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "IF() is dialect-specific (MySQL/BigQuery) \
     — use CASE WHEN ... THEN ... ELSE ... END for portable conditional logic"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
