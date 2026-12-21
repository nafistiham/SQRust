use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct CastWithoutLength;

impl Rule for CastWithoutLength {
    fn name(&self) -> &'static str {
        "Ambiguous/CastWithoutLength"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

// ── source-level scan ─────────────────────────────────────────────────────────

/// Type names to detect (paired with their display name for the message).
const TYPES: &[&str] = &["NVARCHAR", "NCHAR", "VARCHAR", "CHAR"];

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    let bytes = source.as_bytes();
    let len = bytes.len();

    if len == 0 {
        return Vec::new();
    }

    let mut diags = Vec::new();

    // Pattern: `AS <TYPE>)` where <TYPE> is not followed by `(`.
    // We look for `AS ` (with optional spaces), then the type keyword, then `)`.
    let as_kw = b"AS";
    let as_len = as_kw.len();

    let mut i = 0;
    while i + as_len <= len {
        // Skip positions inside string literals or comments.
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        // Check word boundary before `AS`.
        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if !before_ok {
            i += 1;
            continue;
        }

        // Case-insensitive match of `AS`.
        if !bytes[i..i + as_len].eq_ignore_ascii_case(as_kw) {
            i += 1;
            continue;
        }

        // Ensure none of `AS` bytes are in string/comment.
        let all_code = (0..as_len).all(|k| !skip.is_skipped(i + k));
        if !all_code {
            i += 1;
            continue;
        }

        let as_end = i + as_len;

        // Word boundary after `AS`.
        let after_as_ok = as_end >= len || !is_word_char(bytes[as_end]);
        if !after_as_ok {
            i += 1;
            continue;
        }

        // Skip whitespace after `AS`.
        let mut j = as_end;
        while j < len && (bytes[j] == b' ' || bytes[j] == b'\t') {
            j += 1;
        }

        // Try to match one of our type keywords.
        if let Some(type_name) = match_type_keyword(bytes, len, j, skip) {
            let type_end = j + type_name.len();

            // Skip any whitespace between the type name and the next non-space char.
            let mut k = type_end;
            while k < len && (bytes[k] == b' ' || bytes[k] == b'\t') {
                k += 1;
            }

            // If the next real character is `(`, the type has a length — not a violation.
            if k < len && bytes[k] == b'(' {
                i += 1;
                continue;
            }

            // If the next real character is `)`, it is `CAST(... AS TYPE)` — violation.
            if k < len && bytes[k] == b')' {
                let (line, col) = line_col(source, i);
                diags.push(Diagnostic {
                    rule: rule_name,
                    message: format!(
                        "CAST to {type_name} without length is implementation-defined; \
                         use {type_name}(N) with an explicit length",
                        type_name = type_name,
                    ),
                    line,
                    col,
                });
                i = k + 1;
                continue;
            }
        }

        i += 1;
    }

    diags
}

/// Attempts to match one of the tracked type keywords at position `pos`.
/// Returns `Some(&str)` with the canonical (uppercase) type name on success,
/// `None` otherwise.
fn match_type_keyword(
    bytes: &[u8],
    len: usize,
    pos: usize,
    skip: &SkipMap,
) -> Option<&'static str> {
    for &type_name in TYPES {
        let kw = type_name.as_bytes();
        let kw_len = kw.len();
        if pos + kw_len > len {
            continue;
        }
        // Case-insensitive match.
        if !bytes[pos..pos + kw_len].eq_ignore_ascii_case(kw) {
            continue;
        }
        // Ensure none of these bytes are inside string/comment.
        let all_code = (0..kw_len).all(|k| !skip.is_skipped(pos + k));
        if !all_code {
            continue;
        }
        // Word boundary after the type keyword.
        let after = pos + kw_len;
        let after_ok = after >= len || !is_word_char(bytes[after]);
        if !after_ok {
            continue;
        }
        return Some(type_name);
    }
    None
}

// ── skip set (string literals and line comments) ──────────────────────────────

// ── helpers ───────────────────────────────────────────────────────────────────

#[inline]
fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

/// Converts a byte offset in `source` to a 1-indexed (line, col) pair.
fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}
