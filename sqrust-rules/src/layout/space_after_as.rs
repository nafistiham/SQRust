use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct SpaceAfterAs;

impl Rule for SpaceAfterAs {
    fn name(&self) -> &'static str {
        "Layout/SpaceAfterAs"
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

    let kw = b"AS";
    let kw_len = kw.len();
    let mut diags = Vec::new();
    let mut line: usize = 1;
    let mut line_start: usize = 0;
    let mut i = 0;

    while i < len {
        if bytes[i] == b'\n' {
            line += 1;
            line_start = i + 1;
            i += 1;
            continue;
        }

        // Skip positions inside strings or comments.
        if skip[i] {
            i += 1;
            continue;
        }

        // Need at least kw_len bytes remaining to match AS.
        if i + kw_len > len {
            i += 1;
            continue;
        }

        // Word-boundary check before AS: char before A must NOT be alphanumeric or '_'.
        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if before_ok && bytes[i..i + kw_len].eq_ignore_ascii_case(kw) {
            // Word-boundary check after AS: char right after S must not be alphanumeric/underscore
            // for a standalone AS keyword (no word boundary after → part of longer word like CASE, CAST).
            let after = i + kw_len;
            // First ensure AS is a complete word: the character after S must be a non-word char
            // OR it must be a word char (in which case it's a violation — no space after AS).
            // But we also need to confirm AS is not part of a longer word at the end,
            // e.g. "ALIAS" — the 'A' at pos i: before char is 'L' (word char) → before_ok fails.
            // We only reach here when before_ok is true.
            if after < len && is_word_char(bytes[after]) && !skip[after] {
                // AS immediately followed by word char with no space — violation.
                let col = i - line_start + 1;
                diags.push(Diagnostic {
                    rule: rule_name,
                    message: "Missing space after AS — write 'AS alias' not 'ASalias'".to_string(),
                    line,
                    col,
                });
                i += kw_len;
                continue;
            }
        }

        i += 1;
    }

    diags
}

#[inline]
fn is_word_char(ch: u8) -> bool {
    ch.is_ascii_alphanumeric() || ch == b'_'
}
