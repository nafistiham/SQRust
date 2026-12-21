use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct NoSysdate;

const MESSAGE: &str =
    "SYSDATE is Oracle-specific; use CURRENT_DATE or CURRENT_TIMESTAMP instead for portable SQL";

impl Rule for NoSysdate {
    fn name(&self) -> &'static str {
        "Convention/NoSysdate"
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

    // "SYSDATE" is 7 characters
    let keyword = b"SYSDATE";
    let kw_len = keyword.len();

    let mut i = 0;
    while i + kw_len <= len {
        // Skip positions inside string literals or comments
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        // Check word boundary before
        if i > 0 && is_word_char(bytes[i - 1]) {
            i += 1;
            continue;
        }

        // Case-insensitive match of "SYSDATE"
        if !bytes[i..i + kw_len].eq_ignore_ascii_case(keyword) {
            i += 1;
            continue;
        }

        // Ensure none of the keyword bytes are in string/comment
        if !(0..kw_len).all(|k| !skip.is_skipped(i + k)) {
            i += 1;
            continue;
        }

        // Check word boundary after
        let kw_end = i + kw_len;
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
