use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct DistinctParenthesis;

/// Words after `)` that make it part of a longer expression, where removing the
/// parentheses may change what the operator applies to.
const OPERATORS: &[&str] = &[
    "AND", "AT", "BETWEEN", "COLLATE", "DIV", "ILIKE", "IN", "IS", "LIKE", "MOD", "NOT", "OR",
    "REGEXP", "RLIKE", "SIMILAR",
];

impl Rule for DistinctParenthesis {
    fn name(&self) -> &'static str {
        "Convention/DistinctParenthesis"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        ctx.tokens()
            .windows(3)
            .enumerate()
            .filter(|(i, window)| {
                window[0].is_word(&ctx.source, "SELECT")
                    && window[1].is_word(&ctx.source, "DISTINCT")
                    && window[2].is_symbol(&ctx.source, '(')
                    && is_redundant(ctx, i + 2)
            })
            .map(|(_, window)| {
                let (line, col) = line_col(&ctx.source, window[2].start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "DISTINCT is not a function; write DISTINCT col instead of DISTINCT(col)"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if the parentheses that open at token `open` hold one whole column.
/// They matter in `(a, b)`, `(a + b) * 2` and `(SELECT 1)`.
fn is_redundant(ctx: &FileContext, open: usize) -> bool {
    let source = &ctx.source;
    let tokens = &ctx.tokens()[open..];
    let depth = tokens[0].depth;
    let is_close = |token: &Token| token.depth == depth && token.is_symbol(source, ')');
    let Some(close) = tokens.iter().position(is_close) else {
        return false;
    };

    let inside = &tokens[1..close];
    let is_row = inside
        .iter()
        .any(|token| token.depth == depth + 1 && token.is_symbol(source, ','));
    let is_subquery = ["SELECT", "WITH", "VALUES"].iter().any(|word| {
        inside
            .first()
            .is_some_and(|token| token.is_word(source, word))
    });
    let goes_on = tokens.get(close + 1).is_some_and(|next| {
        let ends_column = [',', ';', ')'].iter().any(|&c| next.is_symbol(source, c));
        let is_operator = OPERATORS.iter().any(|word| next.is_word(source, word));
        is_operator || (next.kind == TokenKind::Symbol && !ends_column)
    });
    !is_row && !is_subquery && !goes_on
}
