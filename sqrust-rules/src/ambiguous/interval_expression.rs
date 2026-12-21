use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct IntervalExpression;

const INTERVAL_KEYWORD: &[u8] = b"INTERVAL";
const INTERVAL_KEYWORD_LEN: usize = INTERVAL_KEYWORD.len();

impl Rule for IntervalExpression {
    fn name(&self) -> &'static str {
        "Ambiguous/IntervalExpression"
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

    while i + INTERVAL_KEYWORD_LEN <= len {
        if skip[i] {
            i += 1;
            continue;
        }

        // Word boundary before INTERVAL
        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if before_ok && bytes[i..i + INTERVAL_KEYWORD_LEN].eq_ignore_ascii_case(INTERVAL_KEYWORD) {
            let after = i + INTERVAL_KEYWORD_LEN;
            // Word boundary after: the character immediately after must not be a word char
            // This ensures `INTERVAL_DAYS` (identifier containing INTERVAL) is not flagged.
            let after_ok = after >= len || !is_word_char(bytes[after]);
            if after_ok {
                let (line, col) = line_col(source, i);
                diags.push(Diagnostic {
                    rule: rule_name,
                    message: "INTERVAL expression syntax varies across databases — \
                               SQL Server uses DATEADD(), MySQL/BigQuery use INTERVAL N UNIT, \
                               PostgreSQL uses INTERVAL 'N unit'; consider using a date \
                               arithmetic function abstraction"
                        .to_string(),
                    line,
                    col,
                });
                i += INTERVAL_KEYWORD_LEN;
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

fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let before = &source[..offset.min(source.len())];
    let line = before.chars().filter(|&c| c == '\n').count() + 1;
    let col = before.rfind('\n').map(|p| offset - p - 1).unwrap_or(offset) + 1;
    (line, col)
}
