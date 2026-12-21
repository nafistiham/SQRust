use super::find_create;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct CreateSequenceStatement;

impl Rule for CreateSequenceStatement {
    fn name(&self) -> &'static str {
        "Lint/CreateSequenceStatement"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_create(ctx, "SEQUENCE")
            .into_iter()
            .map(|(create, _)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[create].start);
                Diagnostic {
                    rule: self.name(),
                    message: "CREATE SEQUENCE is not universally supported; MySQL uses AUTO_INCREMENT, SQLite uses AUTOINCREMENT — check dialect compatibility".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
