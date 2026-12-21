use super::{is_in_expression, phrase_at, spans_lines, starts_line};
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ClauseOnNewLine;

/// The clauses that should start a line when their statement has several.
const CLAUSES: &[&[&str]] = &[
    &["FROM"],
    &["JOIN"],
    &["WHERE"],
    &["GROUP", "BY"],
    &["HAVING"],
    &["ORDER", "BY"],
    &["LIMIT"],
    &["OFFSET"],
    &["UNION"],
    &["INTERSECT"],
    &["EXCEPT"],
];

/// Words that can come before `JOIN` and are part of the clause.
const JOIN_WORDS: &[&str] = &[
    "NATURAL",
    "INNER",
    "LEFT",
    "RIGHT",
    "FULL",
    "OUTER",
    "CROSS",
    "SEMI",
    "ANTI",
    "ASOF",
    "POSITIONAL",
];

impl Rule for ClauseOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/ClauseOnNewLine"
    }

    /// Reports the first clause in the middle of each line. Clauses inside
    /// parentheses belong to a window, a subquery or a function and may stay.
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let mut diags = Vec::new();
        let mut line_is_reported = false;

        for i in 0..tokens.len() {
            if starts_line(ctx, i) {
                line_is_reported = false;
            }
            if line_is_reported || tokens[i].depth > 0 {
                continue;
            }
            let Some((start, end)) = clause_at(ctx, i) else {
                continue;
            };
            if starts_line(ctx, start) || !spans_lines(ctx, start) {
                continue;
            }
            let clause: Vec<_> = tokens[start..end]
                .iter()
                .map(|token| token.text(&ctx.source).to_ascii_uppercase())
                .collect();
            let (line, col) = ctx.line_col(tokens[start].start);
            diags.push(Diagnostic {
                rule: self.name(),
                message: format!("Clause '{}' should start on its own line", clause.join(" ")),
                line,
                col,
            });
            line_is_reported = true;
        }

        diags
    }
}

/// The first and the end token of the clause keywords at `i`. The words before
/// a `JOIN` are included, so that a line may start with `LEFT OUTER JOIN`.
fn clause_at(ctx: &FileContext, i: usize) -> Option<(usize, usize)> {
    let words = CLAUSES.iter().find(|words| phrase_at(ctx, i, words))?;
    if is_in_expression(ctx, i) || is_part_of_phrase(ctx, i) {
        return None;
    }
    let mut start = i;
    while words[0] == "JOIN" && start > 0 && is_one_of(ctx, start - 1, JOIN_WORDS) {
        start -= 1;
    }
    Some((start, i + words.len()))
}

/// True for the `FROM` in `DELETE FROM t` and the `OFFSET` in
/// `UNNEST(a) WITH OFFSET` and `LIMIT 10 OFFSET 20`.
fn is_part_of_phrase(ctx: &FileContext, i: usize) -> bool {
    i > 0
        && (phrase_at(ctx, i - 1, &["DELETE", "FROM"])
            || phrase_at(ctx, i - 1, &["WITH", "OFFSET"]))
        || i > 1 && phrase_at(ctx, i, &["OFFSET"]) && phrase_at(ctx, i - 2, &["LIMIT"])
}

fn is_one_of(ctx: &FileContext, i: usize, words: &[&str]) -> bool {
    words
        .iter()
        .any(|word| ctx.tokens()[i].is_word(&ctx.source, word))
}
