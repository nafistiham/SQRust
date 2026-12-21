use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct IfNullFunction;

/// Functions that COALESCE replaces. NVL2 isn't one: `NoNvl2` covers it.
const FUNCTIONS: &[&str] = &["ISNULL", "IFNULL", "NVL"];

impl Rule for IfNullFunction {
    fn name(&self) -> &'static str {
        "Convention/IfNullFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        super::foreign_calls(ctx, FUNCTIONS)
            .map(|(name, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: format!(
                        "IFNULL/NVL is vendor-specific; use COALESCE() for portability (found {name})"
                    ),
                    line,
                    col,
                }
            })
            .collect()
    }
}
