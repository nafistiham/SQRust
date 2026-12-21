use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct UnionAll;

impl Rule for UnionAll {
    fn name(&self) -> &'static str {
        "Structure/UnionAll"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let tokens = ctx.tokens();
        let mut diags = Vec::new();

        for (i, token) in tokens.iter().enumerate() {
            let is_explicit = tokens.get(i + 1).is_some_and(|next| {
                next.is_word(source, "ALL") || next.is_word(source, "DISTINCT")
            });
            if token.is_word(source, "UNION") && !is_explicit {
                let (line, col) = line_col(source, token.start);
                diags.push(Diagnostic {
                    rule: self.name(),
                    message:
                        "Prefer UNION ALL or UNION DISTINCT over bare UNION to make intent explicit"
                            .to_string(),
                    line,
                    col,
                });
            }
        }

        diags
    }
}
