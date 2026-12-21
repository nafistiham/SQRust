use sqrust_core::{apply_edits, Diagnostic, FileContext, Rule, TokenKind};
use std::ops::Range;

pub struct IsNull;

impl Rule for IsNull {
    fn name(&self) -> &'static str {
        "Convention/IsNull"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_comparisons(ctx)
            .into_iter()
            .map(|comparison| {
                let (line, col) = ctx.line_col(comparison.range.start);
                Diagnostic {
                    rule: self.name(),
                    message: comparison.message.to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_comparisons(ctx)
            .into_iter()
            .map(|comparison| (comparison.range, comparison.replacement))
            .collect();
        apply_edits(&ctx.source, &edits)
    }
}

struct Comparison {
    /// Only the operator. A comment can stand between it and `NULL`.
    range: Range<usize>,
    replacement: String,
    message: &'static str,
}

/// Every `= NULL`, `<> NULL` and `!= NULL` that compares.
fn find_comparisons(ctx: &FileContext) -> Vec<Comparison> {
    let tokens = ctx.tokens();
    let is_symbol = |i: usize, symbol| tokens[i].is_symbol(&ctx.source, symbol);
    let mut found = Vec::new();

    for i in 1..tokens.len() {
        // `null.a` is a column of a table with that name.
        let is_qualifier = i + 1 < tokens.len() && is_symbol(i + 1, '.');
        if !tokens[i].is_word(&ctx.source, "NULL") || is_qualifier {
            continue;
        }
        let follows =
            |symbol| i >= 2 && is_symbol(i - 2, symbol) && tokens[i - 2].end == tokens[i - 1].start;
        let (operator, is_equal, message) = if is_symbol(i - 1, '=') {
            if follows('!') {
                (i - 2, false, "Use IS NOT NULL instead of != NULL")
            } else if "<>:=+-*/%&|^~".chars().any(follows) || is_assignment(ctx, i - 1) {
                continue;
            } else {
                (i - 1, true, "Use IS NULL instead of = NULL")
            }
        } else if is_symbol(i - 1, '>') && follows('<') {
            (i - 2, false, "Use IS NOT NULL instead of <> NULL")
        } else {
            continue;
        };
        // `a<>NULL` has no spaces to keep the words apart.
        let range = tokens[operator].start..tokens[i - 1].end;
        let is_apart = ctx.source[..range.start].ends_with(|c: char| c.is_whitespace() || c == '(');
        let before = if is_apart { "" } else { " " };
        let word = if is_equal { "IS" } else { "IS NOT" };
        let after = if tokens[i].start > range.end { "" } else { " " };
        found.push(Comparison {
            range,
            replacement: format!("{before}{word}{after}"),
            message,
        });
    }
    found
}

/// True if the `=` at token `equals` sets a value, as in `UPDATE t SET a = NULL`,
/// where `IS NULL` would be a syntax error.
///
/// An assignment has nothing but a name between its `=` and the `SET` or comma
/// before it. In `SET a = b AND c = NULL` the second `=` compares.
fn is_assignment(ctx: &FileContext, equals: usize) -> bool {
    const ASSIGNS: &[&str] = &["SET", "UPDATE", "DECLARE", "EXEC", "EXECUTE"];
    const COMPARES: &[&str] = &[
        "SELECT",
        "WHERE",
        "ON",
        "HAVING",
        "QUALIFY",
        "WHEN",
        "AND",
        "OR",
        "NOT",
        "THEN",
        "ELSE",
        "CASE",
        "IF",
        "CHECK",
        "BY",
        "FILTER",
        "RETURNING",
    ];
    let tokens = &ctx.tokens()[..equals];
    let depth = ctx.tokens()[equals].depth;
    let is_one_of = |i: usize, words: &[&str]| {
        words
            .iter()
            .any(|word| tokens[i].is_word(&ctx.source, word))
    };

    let mut open_cases = 0usize;
    let mut passed_comma = false;
    for i in (0..tokens.len()).rev() {
        if tokens[i].depth < depth || tokens[i].is_symbol(&ctx.source, ';') {
            return false;
        }
        if tokens[i].depth > depth {
            continue;
        }
        if is_one_of(i, &["END"]) {
            open_cases += 1;
        } else if open_cases > 0 {
            open_cases -= usize::from(is_one_of(i, &["CASE"]));
        } else if is_one_of(i, ASSIGNS) {
            return true;
        } else if tokens[i].is_symbol(&ctx.source, ',') {
            passed_comma = true;
        } else if passed_comma {
            // Past the comma only the clause matters, not what the values hold.
            if is_one_of(i, &["SELECT", "WHERE", "ON", "HAVING", "QUALIFY", "BY"]) {
                return false;
            }
        } else {
            let is_name = matches!(
                tokens[i].kind,
                TokenKind::Word | TokenKind::QuotedIdentifier | TokenKind::Jinja
            ) || [".", "@", "[", "]", ")"].contains(&tokens[i].text(&ctx.source));
            if !is_name || is_one_of(i, COMPARES) {
                return false;
            }
        }
    }
    false
}
