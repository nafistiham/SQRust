use super::{is_in_expression, phrase_at, starts_line};
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct SetOperatorNewLine;

const SET_OPERATORS: &[&str] = &["UNION", "INTERSECT", "EXCEPT"];

/// What can follow a set operator and belongs on its line.
const MODIFIERS: &[&[&str]] = &[&["ALL"], &["DISTINCT"], &["BY", "NAME"]];

impl Rule for SetOperatorNewLine {
    fn name(&self) -> &'static str {
        "Layout/SetOperatorNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| is_set_operator(ctx, i) && !is_alone_on_line(ctx, i))
            .map(|i| {
                let (line, col) = line_col(&ctx.source, tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Set operator (UNION/INTERSECT/EXCEPT) must be on its own line, surrounded by newlines".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

fn is_set_operator(ctx: &FileContext, i: usize) -> bool {
    SET_OPERATORS.iter().any(|word| ctx.tokens()[i].is_word(&ctx.source, word))
        && !is_in_expression(ctx, i)
}

fn is_alone_on_line(ctx: &FileContext, i: usize) -> bool {
    let mut next = i + 1;
    while let Some(words) = MODIFIERS.iter().find(|words| phrase_at(ctx, next, words)) {
        next += words.len();
    }
    starts_line(ctx, i) && (next == ctx.tokens().len() || starts_line(ctx, next))
}
