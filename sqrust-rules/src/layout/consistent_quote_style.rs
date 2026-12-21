use super::statement_semicolons::is_template;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, TokenKind};

pub struct ConsistentQuoteStyle;

impl Rule for ConsistentQuoteStyle {
    fn name(&self) -> &'static str {
        "Layout/ConsistentQuoteStyle"
    }

    /// Only BigQuery and MySQL have strings in double quotes. Elsewhere those
    /// hold a name, and single quotes would turn it into a string.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let has_two_styles = matches!(ctx.dialect.as_deref(), Some("bigquery" | "mysql"));
        if !has_two_styles || is_template(ctx) {
            return Vec::new();
        }
        let first_with = |quote| {
            ctx.tokens().iter().find(|token| {
                token.kind == TokenKind::String && token.text(&ctx.source).starts_with(quote)
            })
        };
        let (Some(_), Some(double_quoted)) = (first_with('\''), first_with('"')) else {
            return Vec::new();
        };
        let (line, col) = line_col(&ctx.source, double_quoted.start);
        vec![Diagnostic {
            rule: self.name(),
            message: "Mixed string quote styles detected \u{2014} use single quotes consistently for string literals".to_string(),
            line,
            col,
        }]
    }
}
