use super::phrase_at;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct GroupByOnNewLine;

impl Rule for GroupByOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/GroupByOnNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (1..tokens.len())
            .filter(|&i| phrase_at(ctx, i, &["GROUP", "BY"]))
            .filter(|&i| !ctx.source[tokens[i - 1].start..tokens[i].start].contains('\n'))
            .map(|i| {
                let (line, col) = line_col(&ctx.source, tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "GROUP BY clause is not at the start of a new line; prefer placing GROUP BY on a new line for readability".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
