use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct UnicodeIdentifiers;

impl Rule for UnicodeIdentifiers {
    fn name(&self) -> &'static str {
        "Layout/UnicodeIdentifiers"
    }

    /// Strings, comments and quoted names may hold any character.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse entirely.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        ctx.source
            .char_indices()
            .filter(|&(at, c)| !c.is_ascii() && ctx.skip_map().is_code(at))
            .map(|(at, _)| {
                let (line, col) = ctx.line_col(at);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "Non-ASCII character found in SQL; use ASCII identifiers for portability"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
