use super::case_end_new_line::multi_line_cases;
use super::starts_line;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct WhenOnNewLine;

impl Rule for WhenOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/WhenOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        multi_line_cases(ctx)
            .into_iter()
            .flat_map(|case| case.whens)
            .filter(|&when| !starts_line(ctx, when))
            .map(|when| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[when].start);
                Diagnostic {
                    rule: self.name(),
                    message: "WHEN clause should start on a new line for readability".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
