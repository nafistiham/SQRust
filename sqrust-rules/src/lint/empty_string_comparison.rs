use crate::convention::clauses;
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};

pub struct EmptyStringComparison;

/// Words that say whether an `=` after them compares or, for `SET`, assigns.
const CLAUSES: &[&str] = &[
    "SET", "SELECT", "WHERE", "ON", "HAVING", "QUALIFY", "WHEN", "THEN", "ELSE",
];

impl Rule for EmptyStringComparison {
    fn name(&self) -> &'static str {
        "Lint/EmptyStringComparison"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let clauses = clauses(ctx, CLAUSES);
        let tokens = ctx.tokens();
        let is_symbol = |i: usize, symbol| tokens[i].is_symbol(&ctx.source, symbol);

        (1..tokens.len())
            // An empty string is just its two quotes. `''''` holds an apostrophe.
            .filter(|&i| tokens[i].kind == TokenKind::String && tokens[i].text(&ctx.source) == "''")
            .filter_map(|i| {
                let follows = |first| i >= 2 && is_symbol(i - 2, first);
                if is_symbol(i - 1, '=') {
                    let is_not_equal = follows('!');
                    // `f(a => '')`, `@a := ''` and `UPDATE t SET a = ''` give a value.
                    let assigns = follows(':') || clauses[i] == Some("SET");
                    let is_ordering = follows('<') || follows('>');
                    let start = if is_not_equal { i - 2 } else { i - 1 };
                    (!is_ordering && !assigns).then_some(start)
                } else {
                    (is_symbol(i - 1, '>') && follows('<')).then_some(i - 2)
                }
            })
            .map(|operator| {
                let (line, col) = ctx.line_col(tokens[operator].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Comparison with empty string; consider checking for NULL as well"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}
