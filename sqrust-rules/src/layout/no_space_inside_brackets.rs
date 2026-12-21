use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct NoSpaceInsideBrackets;

impl Rule for NoSpaceInsideBrackets {
    fn name(&self) -> &'static str {
        "Layout/NoSpaceInsideBrackets"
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

        // Pattern 1: `[` immediately followed by a space.
        if bytes[i] == b'[' && i + 1 < len && bytes[i + 1] == b' ' && !skip[i + 1] {
            let col = source[line_start..i].chars().count() + 1;
            diags.push(Diagnostic {
                rule: rule_name,
                message: "Space after '[' in bracket-quoted identifier \
                          — write '[col]' not '[ col ]'"
                    .to_string(),
                line,
                col,
            });
        }

        // Pattern 2: a space immediately followed by `]`.
        if bytes[i] == b' ' && i + 1 < len && bytes[i + 1] == b']' && !skip[i + 1] {
            let col = source[line_start..i].chars().count() + 1;
            diags.push(Diagnostic {
                rule: rule_name,
                message: "Space before ']' in bracket-quoted identifier \
                          — write '[col]' not '[ col ]'"
                    .to_string(),
                line,
                col,
            });
        }

        i += 1;
    }

    diags
}
