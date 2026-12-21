use crate::layout::phrase_at;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token};

pub struct NullInNotIn;

impl Rule for NullInNotIn {
    fn name(&self) -> &'static str {
        "Lint/NullInNotIn"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let tokens = ctx.tokens();
        (0..tokens.len())
            .filter(|&i| phrase_at(ctx, i, &["NOT", "IN"]))
            .filter(|&i| lists_null(&ctx.source, &tokens[i + 2..]))
            .map(|i| {
                let (line, col) = line_col(&ctx.source, tokens[i].start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "NOT IN list contains NULL; this will always produce an empty result set"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if the tokens start with a list in parentheses and one of its items is
/// `NULL`.
fn lists_null(source: &str, tokens: &[Token]) -> bool {
    let Some((open, rest)) = tokens.split_first() else {
        return false;
    };
    if !open.is_symbol(source, '(') {
        return false;
    }
    let end = rest.iter().position(|token| token.depth <= open.depth);
    rest[..end.unwrap_or(rest.len())]
        .split(|token| token.depth == open.depth + 1 && token.is_symbol(source, ','))
        .any(|item| matches!(item, [only] if only.is_word(source, "NULL")))
}
