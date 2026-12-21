use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct NoRownum;

const MESSAGE: &str =
    "ROWNUM is Oracle-specific; use ROW_NUMBER() OVER() or FETCH FIRST N ROWS ONLY for portable pagination";

impl Rule for NoRownum {
    fn name(&self) -> &'static str {
        "Convention/NoRownum"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(&ctx.source, ctx.skip_map(), self.name())
    }
}

/// Converts a byte offset in `source` to a 1-indexed (line, col) pair.
fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}

#[inline]
fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}

fn find_violations(source: &str, skip: &SkipMap, rule_name: &'static str) -> Vec<Diagnostic> {
    let bytes = source.as_bytes();
    let len = bytes.len();

    if len == 0 {
        return Vec::new();
    }

    let mut diags = Vec::new();

    // "ROWNUM" is 6 characters
    let keyword = b"ROWNUM";
    let kw_len = keyword.len();

    let mut i = 0;
    while i + kw_len <= len {
        // Skip positions inside string literals or comments
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        // Check word boundary before
        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if !before_ok {
            i += 1;
            continue;
        }

        // Case-insensitive match of "ROWNUM"
        if !bytes[i..i + kw_len].eq_ignore_ascii_case(keyword) {
            i += 1;
            continue;
        }

        // Ensure none of the keyword bytes are in string/comment
        let all_code = (0..kw_len).all(|k| !skip.is_skipped(i + k));
        if !all_code {
            i += 1;
            continue;
        }

        let kw_end = i + kw_len;

        // Check word boundary after — must not be followed by a word character
        // This prevents matching "rownum_value" etc.
        if kw_end < len && is_word_char(bytes[kw_end]) {
            i += 1;
            continue;
        }

        let (line, col) = line_col(source, i);
        diags.push(Diagnostic {
            rule: rule_name,
            message: MESSAGE.to_string(),
            line,
            col,
        });

        i = kw_end;
    }

    diags
}
