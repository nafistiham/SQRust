use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct SpaceBeforeIn;

impl Rule for SpaceBeforeIn {
    fn name(&self) -> &'static str {
        "Layout/SpaceBeforeIn"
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

    let kw = b"IN";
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

        // Need at least kw_len bytes remaining to match IN.
        if i + kw_len > len {
            i += 1;
            continue;
        }

        // Word-boundary check before IN.
        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if before_ok && bytes[i..i + kw_len].eq_ignore_ascii_case(kw) {
            let after = i + kw_len;
            // Word-boundary check: char right after IN must not be alphanumeric/underscore.
            let after_ok = after >= len || !is_word_char(bytes[after]);
            if after_ok && after < len && bytes[after] == b'(' && !skip[after] {
                // IN immediately followed by '(' with no space — flag it.
                let col = i - line_start + 1;
                diags.push(Diagnostic {
                    rule: rule_name,
                    message:
                        "IN( should be IN ( — add a space between IN and the opening parenthesis"
                            .to_string(),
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
