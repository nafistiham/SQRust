use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct TrailingNewline;

impl Rule for TrailingNewline {
    fn name(&self) -> &'static str {
        "Layout/TrailingNewline"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Empty file — no violation
        if ctx.source.is_empty() {
            return Vec::new();
        }
        // File already ends with a newline — no violation
        if ctx.source.ends_with('\n') {
            return Vec::new();
        }
        // Missing trailing newline — emit one diagnostic
        let (line, col) = line_col(&ctx.source, ctx.source.len());
        vec![Diagnostic {
            rule: self.name(),
            message: "File must end with a newline".to_string(),
            line,
            col,
        }]
    }
}
