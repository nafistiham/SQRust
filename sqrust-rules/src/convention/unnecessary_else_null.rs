use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct UnnecessaryElseNull;

impl Rule for UnnecessaryElseNull {
    fn name(&self) -> &'static str {
        "Convention/UnnecessaryElseNull"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // `END` has to follow, since `ELSE NULL IS NULL` is not NULL.
        const PATTERN: [&str; 3] = ["ELSE", "NULL", "END"];
        ctx.tokens()
            .windows(PATTERN.len())
            .filter(|tokens| {
                tokens.iter().zip(PATTERN).all(|(token, word)| token.is_word(&ctx.source, word))
            })
            .map(|tokens| {
                let (line, col) = line_col(&ctx.source, tokens[0].start);
                Diagnostic {
                    rule: self.name(),
                    message: "ELSE NULL is redundant in CASE expression; omit ELSE to get the same result".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
