use sqrust_core::{is_word_byte, line_col, Diagnostic, FileContext, Rule};

pub struct UseCurrentDate;

impl Rule for UseCurrentDate {
    fn name(&self) -> &'static str {
        "Convention/UseCurrentDate"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_violations(ctx, self.name())
    }
}

/// Whether a function requires `(` immediately after to be flagged, or can appear without parens.
enum MatchMode {
    /// Must be followed by `(` — e.g. GETDATE(), NOW()
    RequiresParen,
    /// May appear without `(` — e.g. SYSDATE in Oracle
    WordBoundaryOnly,
}

struct FunctionPattern {
    keyword: &'static str,
    message: &'static str,
    mode: MatchMode,
}

const PATTERNS: &[FunctionPattern] = &[
    FunctionPattern {
        keyword: "SYSDATETIMEOFFSET",
        message: "SYSDATETIMEOFFSET() is SQL Server-specific; use CURRENT_TIMESTAMP for standard SQL",
        mode: MatchMode::RequiresParen,
    },
    FunctionPattern {
        keyword: "SYSDATETIME",
        message: "SYSDATETIME() is SQL Server-specific; use CURRENT_TIMESTAMP for standard SQL",
        mode: MatchMode::RequiresParen,
    },
    FunctionPattern {
        keyword: "GETUTCDATE",
        message: "GETUTCDATE() is SQL Server-specific; use CURRENT_TIMESTAMP AT TIME ZONE 'UTC' for standard SQL",
        mode: MatchMode::RequiresParen,
    },
    FunctionPattern {
        keyword: "GETDATE",
        message: "GETDATE() is SQL Server-specific; use CURRENT_TIMESTAMP for standard SQL",
        mode: MatchMode::RequiresParen,
    },
    FunctionPattern {
        keyword: "SYSDATE",
        message: "SYSDATE is Oracle-specific; use CURRENT_DATE or CURRENT_TIMESTAMP for standard SQL",
        mode: MatchMode::WordBoundaryOnly,
    },
    FunctionPattern {
        keyword: "NOW",
        message: "NOW() is MySQL/PostgreSQL-specific; use CURRENT_TIMESTAMP for standard SQL",
        mode: MatchMode::RequiresParen,
    },
];

fn find_violations(ctx: &FileContext, rule_name: &'static str) -> Vec<Diagnostic> {
    let source = &ctx.source;
    let skip = ctx.skip_map();
    let bytes = source.as_bytes();
    let len = bytes.len();

    if len == 0 {
        return Vec::new();
    }

    let mut diags = Vec::new();

    let mut i = 0;
    while i < len {
        if skip.is_skipped(i) {
            i += 1;
            continue;
        }

        // Word boundary check before
        let before_ok = i == 0 || !is_word_byte(bytes[i - 1]);
        if !before_ok {
            i += 1;
            continue;
        }

        // Try each pattern (ordered longest-first to avoid prefix collisions)
        let mut matched = false;
        for pattern in PATTERNS {
            let kw_len = pattern.keyword.len();
            if i + kw_len > len {
                continue;
            }

            if !bytes[i..i + kw_len].eq_ignore_ascii_case(pattern.keyword.as_bytes()) {
                continue;
            }

            // Ensure all keyword bytes are outside string/comment
            let all_code = (0..kw_len).all(|k| !skip.is_skipped(i + k));
            if !all_code {
                continue;
            }

            let kw_end = i + kw_len;

            match pattern.mode {
                MatchMode::RequiresParen => {
                    // Must be immediately followed by '('
                    if kw_end >= len || bytes[kw_end] != b'(' {
                        continue;
                    }
                }
                MatchMode::WordBoundaryOnly => {
                    // Word boundary after: next char must not be a word char
                    let after_ok = kw_end >= len || !is_word_byte(bytes[kw_end]);
                    if !after_ok {
                        continue;
                    }
                }
            }

            if super::is_native(ctx, pattern.keyword) {
                continue;
            }

            let (line, col) = line_col(source, i);
            diags.push(Diagnostic {
                rule: rule_name,
                message: pattern.message.to_string(),
                line,
                col,
            });

            i = kw_end + 1;
            matched = true;
            break;
        }

        if !matched {
            i += 1;
        }
    }

    diags
}
