use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct LeadingComma;

impl Rule for LeadingComma {
    fn name(&self) -> &'static str {
        "Layout/LeadingComma"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        ctx.tokens()
            .iter()
            .filter(|token| {
                token.is_symbol(&ctx.source, ',') && is_first_on_line(&ctx.source, token.start)
            })
            .map(|token| {
                let (line, col) = line_col(&ctx.source, token.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Comma at start of line; place commas at the end of the previous line"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if only whitespace is before `at` on its line. A `{% %}` tag counts as
/// text, so `{% if not loop.last %},{% endif %}` has no leading comma.
fn is_first_on_line(source: &str, at: usize) -> bool {
    let before = source[..at].trim_end_matches([' ', '\t']);
    before.is_empty() || before.ends_with('\n')
}
