use super::unnecessary_case_when::{two_way_cases, TwoWayCase};
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct PreferCoalesceOverNullCase;

impl Rule for PreferCoalesceOverNullCase {
    fn name(&self) -> &'static str {
        "Convention/PreferCoalesceOverNullCase"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        two_way_cases(ctx)
            .iter()
            .filter(|case| is_coalesce(ctx, case))
            .map(|case| {
                let (line, col) = line_col(&ctx.source, case.start);
                Diagnostic {
                    rule: self.name(),
                    message:
                        "CASE WHEN x IS NULL THEN y ELSE x END can be simplified to COALESCE(x, y)"
                            .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if the condition is `x IS NULL` and the ELSE is the same `x`.
fn is_coalesce(ctx: &FileContext, case: &TwoWayCase) -> bool {
    let is_word = |token: &Token, word: &str| token.is_word(&ctx.source, word);
    let [tested @ .., is, null] = case.condition else {
        return false;
    };
    // In `NOT a IS NULL` the test is about `a`, not about `NOT a`.
    let is_logic = |token: &Token| ["AND", "OR", "NOT"].iter().any(|word| is_word(token, word));
    is_word(is, "IS")
        && is_word(null, "NULL")
        && !tested.iter().any(is_logic)
        && is_same(ctx, tested, case.other)
}

/// True if both are the same SQL, whatever its spacing and the case of words.
fn is_same(ctx: &FileContext, a: &[Token], b: &[Token]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            let (text_a, text_b) = (a.text(&ctx.source), b.text(&ctx.source));
            let is_word = a.kind == TokenKind::Word && b.kind == TokenKind::Word;
            text_a == text_b || (is_word && text_a.eq_ignore_ascii_case(text_b))
        })
}
