use super::clause_after_on_same_line;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct WhereOnNewLine;

impl Rule for WhereOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/WhereOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        clause_after_on_same_line(ctx, &["WHERE"], &[&["FROM"]])
            .map(|(line, col)| Diagnostic {
                rule: self.name(),
                message: "WHERE clause is on the same line as FROM; prefer placing WHERE on a new line for readability".to_string(),
                line,
                col,
            })
            .collect()
    }
}
