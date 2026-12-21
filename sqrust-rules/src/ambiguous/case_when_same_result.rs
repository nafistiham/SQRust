use super::between_reversed_bounds::number_at;
use super::{diagnostics, is_keyword};
use sqrust_core::{Diagnostic, FileContext, Rule, TokenKind};
use std::ops::Range;

pub struct CaseWhenSameResult;

const MESSAGE: &str = "All CASE branches return the same value — the CASE expression is redundant";

impl Rule for CaseWhenSameResult {
    fn name(&self) -> &'static str {
        "Ambiguous/CaseWhenSameResult"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let tokens = ctx.tokens();
        let found = (0..tokens.len())
            .filter(|&i| is_keyword(ctx, i, &["CASE"]) && has_one_result(ctx, i))
            .map(|i| (tokens[i].start, MESSAGE.to_string()))
            .collect();
        diagnostics(ctx, self.name(), found)
    }
}

/// True if every branch of the CASE is the same literal, and there are several.
fn has_one_result(ctx: &FileContext, case: usize) -> bool {
    let results = results(ctx, case);
    let Some(first) = results
        .first()
        .and_then(|result| literal(ctx, result.clone()))
    else {
        return false;
    };
    let is_same = |result: &Range<usize>| {
        literal(ctx, result.clone()).is_some_and(|other| other.eq_ignore_ascii_case(first))
    };
    results.len() > 1 && results.iter().all(is_same)
}

/// The tokens after each THEN and ELSE of the CASE at token `case`.
fn results(ctx: &FileContext, case: usize) -> Vec<Range<usize>> {
    let mut results = Vec::new();
    let mut start = None;
    let mut nested = 0;
    for i in case + 1..ctx.tokens().len() {
        if nested == 0 && is_keyword(ctx, i, &["WHEN", "ELSE", "END"]) {
            results.extend(start.take().map(|start| start..i));
        }
        if is_keyword(ctx, i, &["CASE"]) {
            nested += 1;
        } else if is_keyword(ctx, i, &["END"]) {
            if nested == 0 {
                break;
            }
            nested -= 1;
        } else if nested == 0 && is_keyword(ctx, i, &["THEN", "ELSE"]) {
            start = Some(i + 1);
        }
    }
    results
}

/// The text of a result that is only a string, a number or NULL.
fn literal(ctx: &FileContext, result: Range<usize>) -> Option<&str> {
    let tokens = &ctx.tokens()[result.clone()];
    let first = tokens.first()?;
    let is_negative = first.is_symbol(&ctx.source, '-');
    let number = number_at(ctx, result.start + usize::from(is_negative));
    let is_word = first.kind == TokenKind::String || first.is_word(&ctx.source, "NULL");
    let is_literal = match number {
        Some((_, end)) => end == result.end,
        None => is_word && tokens.len() == 1,
    };
    is_literal.then(|| &ctx.source[first.start..tokens[tokens.len() - 1].end])
}
