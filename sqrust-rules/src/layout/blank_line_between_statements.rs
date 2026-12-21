use super::starts_line;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct BlankLineBetweenStatements;

impl Rule for BlankLineBetweenStatements {
    fn name(&self) -> &'static str {
        "Layout/BlankLineBetweenStatements"
    }

    /// Two statements on one line are left to `SpaceAfterSemicolon`.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        (1..tokens.len())
            .filter(|&next| {
                tokens[next - 1].is_symbol(&ctx.source, ';')
                    && starts_line(ctx, next)
                    && !has_blank_line_before(ctx, next)
            })
            .map(|next| {
                let (line, col) = line_col(&ctx.source, tokens[next].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Statements must be separated by a blank line".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if a line is empty between a token and the one before it. Comments may
/// come before or after that line, but an empty line inside one doesn't count.
pub(super) fn has_blank_line_before(ctx: &FileContext, i: usize) -> bool {
    let tokens = ctx.tokens();
    let (Some(token), Some(before)) = (tokens.get(i), i.checked_sub(1).map(|j| &tokens[j])) else {
        return false;
    };
    let mut line_is_empty = false;
    for at in before.end..token.start {
        if !ctx.skip_map().is_code(at) {
            line_is_empty = false;
        } else if ctx.source.as_bytes()[at] == b'\n' {
            if line_is_empty {
                return true;
            }
            line_is_empty = true;
        }
    }
    false
}
