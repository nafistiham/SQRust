use super::arithmetic_operator_padding::has_spaces_around;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct SpaceAroundConcatOperator;

impl Rule for SpaceAroundConcatOperator {
    fn name(&self) -> &'static str {
        "Layout/SpaceAroundConcatOperator"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        ctx.tokens()
            .windows(2)
            .filter(|pair| {
                pair.iter().all(|token| token.is_symbol(&ctx.source, '|'))
                    && pair[0].end == pair[1].start
                    && !has_spaces_around(&ctx.source, pair[0].start, pair[1].end)
            })
            .map(|pair| {
                let (line, col) = line_col(&ctx.source, pair[0].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Missing space around || concat operator \u{2014} use 'a || b' style"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
