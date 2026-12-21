use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoDecodeFunction;

/// Oracle's `DECODE(value, search, result, ...)`. With fewer arguments it is
/// another function, which turns text such as base64 into bytes.
const MIN_ARGUMENTS: usize = 3;

impl Rule for NoDecodeFunction {
    fn name(&self) -> &'static str {
        "Convention/NoDecodeFunction"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        super::foreign_calls(ctx, &["DECODE"])
            .filter(|&(_, i)| {
                super::arguments(ctx, i).is_some_and(|args| args.len() >= MIN_ARGUMENTS)
            })
            .map(|(_, i)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "DECODE() is an Oracle-specific function; use CASE WHEN ... THEN ... END instead"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
