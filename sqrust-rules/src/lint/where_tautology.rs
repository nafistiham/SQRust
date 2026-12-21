use sqrust_core::{line_col, Diagnostic, FileContext, Rule, Token, TokenKind};

pub struct WhereTautology;

/// Words that carry on the expression before them, as in `TRUE IS NOT active`.
const OPERATORS: &[&str] = &[
    "IS", "IN", "NOT", "BETWEEN", "LIKE", "ILIKE", "RLIKE", "REGEXP", "GLOB", "SIMILAR", "COLLATE",
    "XOR", "DIV", "MOD",
];

impl Rule for WhereTautology {
    fn name(&self) -> &'static str {
        "Lint/WhereTautology"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse.
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let source = &ctx.source;
        let tokens = ctx.tokens();
        tokens
            .iter()
            .enumerate()
            .filter(|(_, token)| token.is_word(source, "WHERE") || token.is_word(source, "AND"))
            .filter(|&(i, _)| starts_with_tautology(source, &tokens[i + 1..]))
            .map(|(_, keyword)| {
                let (line, col) = line_col(source, keyword.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Tautological WHERE condition always evaluates to true".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// True if the first condition is just `TRUE` or `1 = 1`. In `TRUE = active` and
/// `1 = 1.5` that is only the start of it.
fn starts_with_tautology(source: &str, condition: &[Token]) -> bool {
    let is = |i: usize, text: &str| {
        let token = condition.get(i);
        token.is_some_and(|token| token.text(source).eq_ignore_ascii_case(text))
    };
    let length = if is(0, "TRUE") {
        1
    } else if is(0, "1") && is(1, "=") && is(2, "1") {
        3
    } else {
        return false;
    };
    let Some(next) = condition.get(length) else {
        return true;
    };
    match next.kind {
        TokenKind::Symbol => matches!(next.text(source), ";" | ")" | ","),
        _ => !OPERATORS.iter().any(|word| next.is_word(source, word)),
    }
}
