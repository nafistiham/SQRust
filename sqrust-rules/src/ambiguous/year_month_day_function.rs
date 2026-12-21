use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct YearMonthDayFunction;

/// Function specs: (uppercase name, message).
const FUNCTIONS: &[(&str, &str)] = &[
    (
        "YEAR",
        "YEAR() is not ANSI SQL; use EXTRACT(YEAR FROM col) for standard SQL",
    ),
    (
        "MONTH",
        "MONTH() is not ANSI SQL; use EXTRACT(MONTH FROM col) for standard SQL",
    ),
    (
        "DAY",
        "DAY() is not ANSI SQL; use EXTRACT(DAY FROM col) for standard SQL",
    ),
    (
        "HOUR",
        "HOUR() is not ANSI SQL; use EXTRACT(HOUR FROM col) for standard SQL",
    ),
    (
        "MINUTE",
        "MINUTE() is not ANSI SQL; use EXTRACT(MINUTE FROM col) for standard SQL",
    ),
    (
        "SECOND",
        "SECOND() is not ANSI SQL; use EXTRACT(SECOND FROM col) for standard SQL",
    ),
];

impl Rule for YearMonthDayFunction {
    fn name(&self) -> &'static str {
        "Ambiguous/YearMonthDayFunction"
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

    for (func_name, message) in FUNCTIONS {
        scan_for_function(source, bytes, len, skip, func_name, message, rule_name, &mut diags);
    }

    diags.sort_by(|a, b| a.line.cmp(&b.line).then(a.col.cmp(&b.col)));
    diags
}

/// Scan for `func_name(` (case-insensitive) with word boundaries on both sides.
fn scan_for_function(
    source: &str,
    bytes: &[u8],
    len: usize,
    skip: &[bool],
    func_name: &str,
    message: &str,
    rule_name: &'static str,
    diags: &mut Vec<Diagnostic>,
) {
    let kw = func_name.as_bytes();
    let kw_len = kw.len();
    let mut i = 0;

    while i + kw_len <= len {
        if skip[i] {
            i += 1;
            continue;
        }

        let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
        if before_ok && bytes[i..i + kw_len].eq_ignore_ascii_case(kw) {
            let after = i + kw_len;
            // Word boundary after: next char must not be a word char
            let after_ok = after >= len || !is_word_char(bytes[after]);
            if after_ok {
                // Skip optional whitespace then check for '('
                let mut j = after;
                while j < len && (bytes[j] == b' ' || bytes[j] == b'\t') {
                    j += 1;
                }
                if j < len && bytes[j] == b'(' {
                    let (line, col) = line_col(source, i);
                    diags.push(Diagnostic {
                        rule: rule_name,
                        message: message.to_string(),
                        line,
                        col,
                    });
                    i += kw_len;
                    continue;
                }
            }
        }

        i += 1;
    }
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
