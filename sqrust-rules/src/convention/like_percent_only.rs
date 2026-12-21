use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token};

pub struct LikePercentOnly;

impl Rule for LikePercentOnly {
    fn name(&self) -> &'static str {
        "Convention/LikePercentOnly"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        likes(ctx)
            .filter(|like| !like.ignores_case && like.pattern == "%")
            .map(|like| {
                let (line, col) = line_col(&ctx.source, like.keyword.start);
                let message = if like.is_negated {
                    "NOT LIKE '%' is never true, not even for NULL; check the intended condition"
                } else {
                    "LIKE '%' matches everything; use IS NOT NULL instead"
                };
                Diagnostic {
                    rule: self.name(),
                    message: message.to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// A `[NOT] LIKE` or `[NOT] ILIKE` whose whole pattern is one string literal.
pub(super) struct Like<'a> {
    pub keyword: &'a Token,
    /// The text between the quotes.
    pub pattern: &'a str,
    pub is_negated: bool,
    /// It is an `ILIKE`.
    pub ignores_case: bool,
}

pub(super) fn likes(ctx: &FileContext) -> impl Iterator<Item = Like<'_>> {
    let source = &ctx.source;
    let tokens = ctx.tokens();
    tokens.windows(2).enumerate().filter_map(move |(i, pair)| {
        let ignores_case = pair[0].is_word(source, "ILIKE");
        if !ignores_case && !pair[0].is_word(source, "LIKE") {
            return None;
        }
        // In `LIKE '%' || name || '%'` the literal is only the first part.
        let goes_on = tokens
            .get(i + 2)
            .is_some_and(|next| next.is_symbol(source, '|') || next.is_symbol(source, '+'));
        if goes_on {
            return None;
        }
        Some(Like {
            keyword: &pair[0],
            pattern: pair[1]
                .text(source)
                .strip_prefix('\'')?
                .strip_suffix('\'')?,
            is_negated: i > 0 && tokens[i - 1].is_word(source, "NOT"),
            ignores_case,
        })
    })
}
