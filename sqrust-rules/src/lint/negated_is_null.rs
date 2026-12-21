use sqrust_core::{apply_edits, is_word_byte, Diagnostic, FileContext, Rule, TokenKind};
use std::ops::Range;

pub struct NegatedIsNull;

impl Rule for NegatedIsNull {
    fn name(&self) -> &'static str {
        "Lint/NegatedIsNull"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_negated(ctx)
            .into_iter()
            .map(|(range, _)| {
                let (line, col) = ctx.line_col(range.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Use IS NOT NULL instead of NOT ... IS NULL".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        apply_edits(&ctx.source, &find_negated(ctx))
    }
}

/// Every `NOT col IS NULL` or `NOT (col IS NULL)`, with its replacement.
///
/// A parenthesis has to close right after `NULL`. In `NOT (a IS NULL OR b)`
/// the `NOT` applies to more than the null test, so there is nothing to
/// simplify.
fn find_negated(ctx: &FileContext) -> Vec<(Range<usize>, String)> {
    let bytes = ctx.source.as_bytes();
    let skip = ctx.skip_map();
    let is_space = |i: usize| skip.is_code(i) && bytes[i].is_ascii_whitespace();
    let skip_spaces = |mut i: usize| {
        while is_space(i) {
            i += 1;
        }
        i
    };
    let keyword = |i: usize, word: &[u8]| {
        skip.is_code(i)
            && is_word_boundary_before(bytes, i)
            && starts_with_ci(bytes, i, word)
            && !is_word_char_at(bytes, i + word.len())
    };

    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let not_start = i;
        i += 1;
        if !keyword(not_start, b"NOT") {
            continue;
        }
        // The NOT of `a IS NOT NULL IS NULL` belongs to the IS before it.
        let before = ctx.source[..not_start].trim_end();
        if keyword(before.len().saturating_sub(2), b"IS") {
            continue;
        }
        let mut j = skip_spaces(not_start + 3);
        let has_paren = skip.is_code(j) && bytes[j] == b'(';
        if has_paren {
            j = skip_spaces(j + 1);
        }

        let column_start = j;
        while skip.is_code(j) && (is_word_byte(bytes[j]) || bytes[j] == b'.') {
            j += 1;
        }
        let column = column_start..j;
        let is = skip_spaces(j);
        let null = skip_spaces(is + 2);
        if column.is_empty() || !keyword(is, b"IS") || !keyword(null, b"NULL") {
            continue;
        }

        let mut end = null + 4;
        if has_paren {
            let close = skip_spaces(end);
            if !skip.is_code(close) || bytes[close] != b')' {
                continue;
            }
            end = close + 1;
        }
        if !ends_operand(ctx, end) {
            continue;
        }
        found.push((
            not_start..end,
            format!("{} IS NOT NULL", &ctx.source[column]),
        ));
        i = end;
    }
    found
}

/// Returns `true` if `bytes[pos]` is a word character (returns false if out of bounds).
#[inline]
fn is_word_char_at(bytes: &[u8], pos: usize) -> bool {
    pos < bytes.len() && is_word_byte(bytes[pos])
}

/// Returns `true` if position `i` is a word boundary start — i.e. the byte
/// before `i` is NOT a word character (or `i` is 0).
#[inline]
fn is_word_boundary_before(bytes: &[u8], i: usize) -> bool {
    i == 0 || !is_word_byte(bytes[i - 1])
}

/// Returns `true` if `bytes[offset..]` starts with `pattern`, case-insensitively (ASCII).
fn starts_with_ci(bytes: &[u8], offset: usize, pattern: &[u8]) -> bool {
    let end = offset + pattern.len();
    if end > bytes.len() {
        return false;
    }
    bytes[offset..end]
        .iter()
        .zip(pattern.iter())
        .all(|(&a, &b)| a.eq_ignore_ascii_case(&b))
}

/// True if no operator follows at `offset`. `NOT` binds weaker than `IS` and
/// the comparisons, so in `NOT (a IS NULL) = b` it negates the whole of it.
fn ends_operand(ctx: &FileContext, offset: usize) -> bool {
    const OPERATORS: &[&str] = &[
        "IS", "IN", "LIKE", "ILIKE", "RLIKE", "BETWEEN", "NOT", "SIMILAR", "COLLATE", "AT",
        "REGEXP", "ISNULL", "NOTNULL", "OVERLAPS", "ESCAPE",
    ];
    let tokens = ctx.tokens();
    let Some(next) = tokens.get(tokens.partition_point(|token| token.start < offset)) else {
        return true;
    };
    match next.kind {
        TokenKind::Symbol => [")", ",", ";", "]"].contains(&next.text(&ctx.source)),
        _ => !OPERATORS.iter().any(|word| next.is_word(&ctx.source, word)),
    }
}
