use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct UnsafeDivision;

const MESSAGE: &str =
    "Division without NULLIF guard may produce divide-by-zero errors; \
     consider using expr / NULLIF(denominator, 0)";

impl Rule for UnsafeDivision {
    fn name(&self) -> &'static str {
        "Ambiguous/UnsafeDivision"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    let bytes = source.as_bytes();
    let len = bytes.len();

    if len == 0 {
        return Vec::new();
    }

    let mut diags = Vec::new();

    let mut i = 0;
    while i < len {
        if skip[i] {
            i += 1;
            continue;
        }

        if bytes[i] == b'/' {
            // Skip `/*` (block comment start — already handled by skip_set, but
            // we guard here too to avoid false positives at boundary edges)
            if i + 1 < len && bytes[i + 1] == b'*' {
                i += 1;
                continue;
            }

            // Skip `//` (integer division in some dialects)
            if i + 1 < len && bytes[i + 1] == b'/' {
                i += 2;
                continue;
            }

            // The character after `/` must be a space or an identifier start
            // (not `*` which means block comment).
            let next = if i + 1 < len { bytes[i + 1] } else { 0 };
            if next == b'*' {
                i += 1;
                continue;
            }

            // Now determine whether this is an unguarded division.
            // Skip whitespace after `/` to find the denominator token.
            let mut j = i + 1;
            while j < len && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }

            if j >= len {
                i += 1;
                continue;
            }

            // If the denominator starts with a digit (numeric literal) — safe.
            if bytes[j].is_ascii_digit() {
                i += 1;
                continue;
            }

            // Check if the denominator starts with `NULLIF` (case-insensitive).
            let nullif = b"NULLIF";
            if j + nullif.len() <= len && bytes[j..j + nullif.len()].eq_ignore_ascii_case(nullif) {
                // Confirm word boundary after NULLIF
                let after_nullif = j + nullif.len();
                let boundary_ok = after_nullif >= len || !is_word_char(bytes[after_nullif]);
                if boundary_ok {
                    i += 1;
                    continue;
                }
            }

            // Unguarded division — flag the `/` position.
            let (line, col) = line_col(source, i);
            diags.push(Diagnostic {
                rule: rule_name,
                message: MESSAGE.to_string(),
                line,
                col,
            });
        }

        i += 1;
    }

    diags
}

#[inline]
fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset.min(source.len())];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}
