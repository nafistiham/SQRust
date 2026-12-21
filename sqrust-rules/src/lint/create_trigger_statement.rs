use super::find_create;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct CreateTriggerStatement;

impl Rule for CreateTriggerStatement {
    fn name(&self) -> &'static str {
        "Lint/CreateTriggerStatement"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_create(ctx, "TRIGGER")
            .into_iter()
            .map(|(create, _)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[create].start);
                Diagnostic {
                    rule: self.name(),
                    message: "CREATE TRIGGER statements should not appear in SQL files".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
