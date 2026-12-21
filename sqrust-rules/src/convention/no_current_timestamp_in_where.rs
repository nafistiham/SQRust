use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct NoCurrentTimestampInWhere;

/// Timestamp functions that need no brackets. CURRENT_DATE isn't one of them:
/// it rarely changes between two runs of a query.
const KEYWORDS: &[&str] = &["CURRENT_TIMESTAMP", "SYSDATE"];

/// Without brackets these are ordinary names, such as a column `now`.
const FUNCTIONS: &[&str] = &["NOW", "GETDATE"];

/// Words that start a new part of a query, to tell which part a function is in.
const CLAUSES: &[&str] = &[
    "SELECT",
    "FROM",
    "JOIN",
    "ON",
    "WHERE",
    "BY",
    "HAVING",
    "QUALIFY",
    "SET",
    "UPDATE",
    "VALUES",
    "RETURNING",
];

impl Rule for NoCurrentTimestampInWhere {
    fn name(&self) -> &'static str {
        "Convention/NoCurrentTimestampInWhere"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        if !ctx.parse_errors.is_empty() {
            return Vec::new();
        }

        let mut diags: Vec<Diagnostic> = super::clauses(ctx, CLAUSES)
            .into_iter()
            .enumerate()
            .filter(|(i, clause)| {
                matches!(clause, Some("WHERE" | "HAVING" | "ON")) && is_timestamp(ctx, *i)
            })
            .map(|(i, _)| {
                let (line, col) = line_col(&ctx.source, ctx.tokens()[i].start);
                Diagnostic {
                    rule: self.name(),
                    message: "Avoid CURRENT_TIMESTAMP/NOW() in WHERE/HAVING/JOIN; results may be non-deterministic".to_string(),
                    line,
                    col,
                }
            })
            .collect();
        // Once per line is enough for `BETWEEN NOW() - 7 AND NOW()`.
        diags.dedup_by_key(|diag| diag.line);
        diags
    }
}

/// True if token `i` is a timestamp function rather than a column of that name.
fn is_timestamp(ctx: &FileContext, i: usize) -> bool {
    let source = &ctx.source;
    let tokens = ctx.tokens();
    let is_any = |words: &[&str]| words.iter().any(|word| tokens[i].is_word(source, word));
    let is_call = || {
        tokens
            .get(i + 1)
            .is_some_and(|next| next.is_symbol(source, '('))
    };
    let is_qualified = i > 0 && tokens[i - 1].is_symbol(source, '.');
    !is_qualified && (is_any(KEYWORDS) || (is_any(FUNCTIONS) && is_call()))
}
