use super::starts_line;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct CaseEndNewLine;

impl Rule for CaseEndNewLine {
    fn name(&self) -> &'static str {
        "Layout/CaseEndNewLine"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        multi_line_cases(ctx)
            .into_iter()
            .filter(|case| !starts_line(ctx, case.end))
            .map(|case| {
                let (line, col) = ctx.line_col(ctx.tokens()[case.end].start);
                Diagnostic {
                    rule: self.name(),
                    message: "END keyword should be on its own line in multi-line CASE expressions"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// The tokens of one `CASE ... END`. Those of a `CASE` nested in it are left out.
pub(super) struct Case {
    start: usize,
    pub whens: Vec<usize>,
    end: usize,
}

/// Every `CASE` that has its `END` on a later line, in the order they end.
pub(super) fn multi_line_cases(ctx: &FileContext) -> Vec<Case> {
    let tokens = ctx.tokens();
    let is_keyword = |i: usize, word| {
        let is_column = i > 0 && tokens[i - 1].is_symbol(&ctx.source, '.');
        tokens[i].is_word(&ctx.source, word) && !is_column
    };
    let mut open: Vec<Case> = Vec::new();
    let mut cases = Vec::new();

    for i in 0..tokens.len() {
        // The second word of `END CASE` opens nothing.
        if is_keyword(i, "CASE") && !(i > 0 && is_keyword(i - 1, "END")) {
            open.push(Case {
                start: i,
                whens: Vec::new(),
                end: i,
            });
        } else if is_keyword(i, "WHEN") {
            if let Some(case) = open.last_mut() {
                case.whens.push(i);
            }
        } else if is_keyword(i, "END") {
            // Without an open CASE it ends a BEGIN block.
            if let Some(case) = open.pop() {
                cases.push(Case { end: i, ..case });
            }
        }
    }

    cases.retain(|case| (case.start + 1..=case.end).any(|i| starts_line(ctx, i)));
    cases
}
