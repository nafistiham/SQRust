use super::arithmetic_operator_padding::has_spaces_around;
use sqrust_core::{Diagnostic, FileContext, Rule};

pub struct ComparisonOperatorSpacing;

const COMPARISONS: &[&str] = &["<", ">", "<=", ">=", "<>", "!=", "<=>"];

/// Characters that form one operator when they are next to each other, so that
/// `->`, `@>` and `<<` are not taken for a comparison.
const OPERATOR_CHARS: &str = "<>=!~@#%^&|+-*/";

/// Types with parameters in angle brackets, `ARRAY<STRING>`.
const TYPES: &[&str] = &["ARRAY", "STRUCT", "MAP", "TABLE", "RANGE"];

impl Rule for ComparisonOperatorSpacing {
    fn name(&self) -> &'static str {
        "Layout/ComparisonOperatorSpacing"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let mut diags = Vec::new();
        let mut i = 0;

        while i < tokens.len() {
            if let Some(end) = type_parameters_end(ctx, i) {
                i = end;
                continue;
            }
            let Some(end) = operator_end(ctx, i) else {
                i += 1;
                continue;
            };
            let start = tokens[i].start;
            // In `a >=-1` the sign belongs to the number.
            let operator = ctx.source[start..tokens[end - 1].end].trim_end_matches(['+', '-']);
            i = end;
            if !COMPARISONS.contains(&operator)
                || has_spaces_around(&ctx.source, start, start + operator.len())
            {
                continue;
            }
            let (line, col) = ctx.line_col(start);
            diags.push(Diagnostic {
                rule: self.name(),
                message: format!("Missing spaces around comparison operator '{operator}'"),
                line,
                col,
            });
        }

        diags
    }
}

/// The token after the operator that starts at token `i`, if one does.
fn operator_end(ctx: &FileContext, i: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let is_operator = |i: usize| {
        OPERATOR_CHARS
            .chars()
            .any(|c| tokens[i].is_symbol(&ctx.source, c))
    };
    if !is_operator(i) {
        return None;
    }
    let mut end = i + 1;
    while end < tokens.len() && is_operator(end) && tokens[end - 1].end == tokens[end].start {
        end += 1;
    }
    Some(end)
}

/// The token after the `>` that closes the type parameters opened at token `i`.
fn type_parameters_end(ctx: &FileContext, i: usize) -> Option<usize> {
    let tokens = ctx.tokens();
    let before = tokens[i.checked_sub(1)?];
    let opens = tokens[i].is_symbol(&ctx.source, '<')
        && before.end == tokens[i].start
        && TYPES.iter().any(|word| before.is_word(&ctx.source, word));
    if !opens {
        return None;
    }
    let mut depth = 0;
    for (j, token) in tokens.iter().enumerate().skip(i) {
        if token.is_symbol(&ctx.source, '<') {
            depth += 1;
        } else if token.is_symbol(&ctx.source, '>') {
            depth -= 1;
        } else if token.is_symbol(&ctx.source, ';') {
            return None;
        }
        if depth == 0 {
            return Some(j + 1);
        }
    }
    None
}
