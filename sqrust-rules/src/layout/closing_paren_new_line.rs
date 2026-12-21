use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct ClosingParenNewLine;

impl Rule for ClosingParenNewLine {
    fn name(&self) -> &'static str {
        "Layout/ClosingParenNewLine"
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

    // Stack of line numbers where each `(` was seen (1-indexed).
    // We push when we see `(` and pop when we see `)`.
    let mut open_paren_lines: Vec<usize> = Vec::new();

    let mut i = 0usize;
    let mut line: usize = 1;
    let mut line_start: usize = 0;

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

        if bytes[i] == b'(' {
            open_paren_lines.push(line);
            i += 1;
            continue;
        }

        if bytes[i] == b')' {
            let open_line = open_paren_lines.pop();

            if let Some(open_line) = open_line {
                // Only care about multi-line groups.
                if line != open_line {
                    // Check whether `)` is the first non-whitespace char on its line.
                    let only_ws_before = (line_start..i)
                        .all(|k| bytes[k] == b' ' || bytes[k] == b'\t');

                    if !only_ws_before {
                        let col = source[line_start..i].chars().count() + 1;
                        diags.push(Diagnostic {
                            rule: rule_name,
                            message: "Closing parenthesis of a multi-line expression should be on its own line".to_string(),
                            line,
                            col,
                        });
                    }
                }
            }

            i += 1;
            continue;
        }

        i += 1;
    }

    diags
}
