use super::function_call_spacing::gaps_in_function_calls;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoSpaceBeforeOpenParen;

impl Rule for NoSpaceBeforeOpenParen {
    fn name(&self) -> &'static str {
        "Layout/NoSpaceBeforeOpenParen"
    }

    /// `FunctionCallSpacing` reports spaces, this rule reports tabs.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        gaps_in_function_calls(ctx)
            .filter(|gap| gap.whitespace.contains('\t') && !gap.whitespace.contains('\n'))
            .map(|gap| {
                let (line, col) = line_col(&ctx.source, gap.start);
                let function = gap.function;
                Diagnostic {
                    rule: self.name(),
                    message: format!("Function call '{function}' has a tab character before '(' — write '{function}(...)' without whitespace"),
                    line,
                    col,
                }
            })
            .collect()
    }
}
