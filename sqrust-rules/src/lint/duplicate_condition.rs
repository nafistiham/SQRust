use sqrust_core::scan::tokenize;
use sqrust_core::{line_col, Diagnostic, FileContext, Rule, SkipMap, Token, TokenKind};
use std::collections::HashSet;

pub struct DuplicateCondition;

/// Words that end a `WHERE` or `HAVING` clause.
const NEXT_CLAUSE: &[&str] = &[
    "WHERE",
    "GROUP",
    "HAVING",
    "QUALIFY",
    "WINDOW",
    "ORDER",
    "LIMIT",
    "OFFSET",
    "FETCH",
    "FOR",
    "UNION",
    "EXCEPT",
    "INTERSECT",
    "MINUS",
    "RETURNING",
    "ON",
];

impl Rule for DuplicateCondition {
    fn name(&self) -> &'static str {
        "Lint/DuplicateCondition"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // In `sql()` only one branch of a Jinja `if` is left. The same filter in
        // both branches is no repetition.
        let source = ctx.sql();
        let tokens = tokenize(source, &SkipMap::build(source, ctx.dialect.as_deref()));

        let mut duplicates = Vec::new();
        for (i, token) in tokens.iter().enumerate() {
            if token.is_word(source, "WHERE") || token.is_word(source, "HAVING") {
                let clause = clause_after(source, &tokens, i);
                find_duplicates(source, clause, &mut duplicates);
            }
        }

        duplicates
            .into_iter()
            .map(|offset| {
                let (line, col) = line_col(&ctx.source, offset);
                Diagnostic {
                    rule: self.name(),
                    message: "Duplicate condition in WHERE/HAVING clause".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

/// The tokens between the keyword at `start` and the next clause, or the
/// parenthesis or semicolon that ends the query.
fn clause_after<'a>(source: &str, tokens: &'a [Token], start: usize) -> &'a [Token] {
    let depth = tokens[start].depth;
    let rest = &tokens[start + 1..];
    let end = rest.iter().position(|token| {
        token.depth < depth
            || token.is_symbol(source, ';')
            || (token.depth == depth && NEXT_CLAUSE.iter().any(|w| token.is_word(source, w)))
    });
    &rest[..end.unwrap_or(rest.len())]
}

/// Adds the offset of each operand that repeats an earlier one of the same `AND`
/// or `OR`. In `(a AND b) OR (a AND c)` the two `a` belong to different ones.
fn find_duplicates(source: &str, condition: &[Token], duplicates: &mut Vec<usize>) {
    let condition = without_parentheses(source, condition);
    let mut operands = split_at(source, condition, "OR");
    if operands.len() == 1 {
        operands = split_at(source, condition, "AND");
    }
    if operands.len() == 1 {
        return;
    }

    let mut seen = HashSet::new();
    for operand in operands {
        let Some(first) = operand.first() else {
            continue;
        };
        if seen.insert(normalize(source, without_parentheses(source, operand))) {
            find_duplicates(source, operand, duplicates);
        } else {
            duplicates.push(first.start);
        }
    }
}

/// Splits at each `AND` or `OR` that joins two conditions. The `AND` of
/// `BETWEEN 1 AND 2` doesn't, and those between `CASE` and `END` belong to it.
fn split_at<'a>(source: &str, tokens: &'a [Token], operator: &str) -> Vec<&'a [Token]> {
    let depth = tokens.first().map_or(0, |token| token.depth);
    let mut parts = Vec::new();
    let mut start = 0;
    let mut open_cases = 0usize;
    let mut in_between = false;
    for (i, token) in tokens.iter().enumerate() {
        if token.depth != depth {
            continue;
        }
        if token.is_word(source, "CASE") {
            open_cases += 1;
        } else if token.is_word(source, "END") {
            open_cases = open_cases.saturating_sub(1);
        } else if open_cases > 0 {
            continue;
        } else if token.is_word(source, "BETWEEN") {
            in_between = true;
        } else if in_between && token.is_word(source, "AND") {
            in_between = false;
        } else if token.is_word(source, operator) {
            parts.push(&tokens[start..i]);
            start = i + 1;
        }
    }
    parts.push(&tokens[start..]);
    parts
}

fn without_parentheses<'a>(source: &str, mut tokens: &'a [Token]) -> &'a [Token] {
    while let [open, inner @ .., close] = tokens {
        let is_pair = open.is_symbol(source, '(')
            && close.is_symbol(source, ')')
            && inner.iter().all(|token| token.depth > open.depth);
        if !is_pair {
            break;
        }
        tokens = inner;
    }
    tokens
}

/// The text of each token. Keywords and names ignore case, unlike strings.
fn normalize(source: &str, tokens: &[Token]) -> Vec<String> {
    let text = |token: &Token| match token.kind {
        TokenKind::Word => token.text(source).to_ascii_lowercase(),
        _ => token.text(source).to_string(),
    };
    tokens.iter().map(text).collect()
}
