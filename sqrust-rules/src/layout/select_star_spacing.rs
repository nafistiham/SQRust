use sqrust_core::{is_word_byte, Diagnostic, FileContext, Rule, SkipMap};

pub struct SelectStarSpacing;

impl Rule for SelectStarSpacing {
    fn name(&self) -> &'static str {
        "Layout/SelectStarSpacing"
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

    let kw = b"SELECT";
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

        if skip[i] {
            i += 1;
            continue;
        }

        // Need at least kw_len bytes remaining.
        if i + kw_len > len {
            i += 1;
            continue;
        }

        // Word-boundary check before SELECT.
        let before_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        if before_ok && bytes[i..i + kw_len].eq_ignore_ascii_case(kw) {
            let after = i + kw_len;
            // Word-boundary check after SELECT.
            let after_ok = after >= len || !is_word_byte(bytes[after]);
            if after_ok && after < len {
                // Pattern 1: SELECT immediately followed by * (no space).
                if bytes[after] == b'*' && !skip[after] {
                    let col = source[line_start..i].chars().count() + 1;
                    diags.push(Diagnostic {
                        rule: rule_name,
                        message: "No space between SELECT and * — write 'SELECT *' with exactly one space".to_string(),
                        line,
                        col,
                    });
                    i += kw_len;
                    continue;
                }

                // Pattern 2: SELECT followed by 2+ spaces then *.
                if bytes[after] == b' ' {
                    // Count spaces.
                    let mut space_end = after;
                    while space_end < len && bytes[space_end] == b' ' {
                        space_end += 1;
                    }
                    let space_count = space_end - after;
                    if space_count >= 2
                        && space_end < len
                        && bytes[space_end] == b'*'
                        && !skip[space_end]
                    {
                        let col = source[line_start..i].chars().count() + 1;
                        diags.push(Diagnostic {
                            rule: rule_name,
                            message: "Multiple spaces between SELECT and * — write 'SELECT *' with exactly one space".to_string(),
                            line,
                            col,
                        });
                        i += kw_len;
                        continue;
                    }
                }
            }
        }

        i += 1;
    }

    diags
}
