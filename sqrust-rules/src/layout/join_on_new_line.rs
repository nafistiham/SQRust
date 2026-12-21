use super::clause_after_on_same_line;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct JoinOnNewLine;

impl Rule for JoinOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/JoinOnNewLine"
    }

    /// Most projects write `JOIN b ON a.id = b.id` on one line.
    fn enabled_by_default(&self) -> bool {
        false
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        clause_after_on_same_line(ctx, &["ON"], &[&["JOIN"]])
            .map(|(line, col)| Diagnostic {
                rule: self.name(),
                message: "ON clause is on the same line as JOIN; prefer placing ON on the next line for readability".to_string(),
                line,
                col,
            })
            .collect()
    }
}
