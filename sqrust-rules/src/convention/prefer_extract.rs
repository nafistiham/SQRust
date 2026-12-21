use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct PreferExtract;

impl Rule for PreferExtract {
    fn name(&self) -> &'static str {
        "Convention/PreferExtract"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }
        if super::is_native(ctx, "YEAR") {
            return Vec::new();
        }
        super::foreign_calls(ctx, &["YEAR", "MONTH", "DAY", "HOUR", "MINUTE", "SECOND"])
            .map(|(_, i)| {
                let (line, col) = ctx.line_col(ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "YEAR()/MONTH()/DAY() are dialect-specific \
     — use EXTRACT(YEAR FROM x) for portable date part extraction"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
