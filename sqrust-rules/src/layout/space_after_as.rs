use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct SpaceAfterAs;

impl Rule for SpaceAfterAs {
    fn name(&self) -> &'static str {
        "Layout/SpaceAfterAs"
    }

    /// Only a quoted alias can follow `AS` without a space. `ASalias` is one
    /// word and can't be told apart from names such as `asset_id`.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        ctx.tokens()
            .windows(2)
            .filter(|pair| {
                pair[0].is_word(&ctx.source, "AS")
                    && matches!(
                        pair[1].kind,
                        TokenKind::QuotedIdentifier | TokenKind::String
                    )
                    && pair[0].end == pair[1].start
            })
            .map(|pair| {
                let (line, col) = ctx.line_col(pair[0].start);
                let alias = pair[1].text(&ctx.source);
                Diagnostic {
                    rule: self.name(),
                    message: format!("Missing space after AS — write 'AS {alias}' not 'AS{alias}'"),
                    line,
                    col,
                }
            })
            .collect()
    }
}
