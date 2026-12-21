use sqrust_core::{line_col, Diagnostic, FileContext, Rule};

pub struct GrantAllPrivileges;

impl Rule for GrantAllPrivileges {
    fn name(&self) -> &'static str {
        "Lint/GrantAllPrivileges"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        let source = &ctx.source;
        let bytes = source.as_bytes();
        let len = bytes.len();
        let skip = ctx.skip_map();

        let mut diags = Vec::new();
        let upper = source.to_ascii_uppercase();
        let upper_bytes = upper.as_bytes();

        let mut i = 0;
        while i < len {
            // Skip positions inside strings or comments.
            if skip[i] {
                i += 1;
                continue;
            }

            // Look for "GRANT" keyword (word-boundary, case-insensitive via upper).
            if !upper.as_bytes()[i..].starts_with(b"GRANT") {
                i += 1;
                continue;
            }

            let grant_start = i;
            let grant_end = i + 5; // "GRANT".len()

            // Word-boundary check before GRANT.
            let before_ok = grant_start == 0 || {
                let b = upper_bytes[grant_start - 1];
                !b.is_ascii_alphanumeric() && b != b'_'
            };

            // Word-boundary check after GRANT.
            let after_ok = grant_end >= len || {
                let b = upper_bytes[grant_end];
                !b.is_ascii_alphanumeric() && b != b'_'
            };

            if !before_ok || !after_ok {
                i += 1;
                continue;
            }

            // Skip whitespace after GRANT (outside skip zones).
            let mut j = grant_end;
            while j < len && bytes[j].is_ascii_whitespace() && !skip[j] {
                j += 1;
            }

            // Check if next word is ALL (word-boundary).
            if j + 3 <= len && upper.as_bytes()[j..j + 3] == *b"ALL" {
                let all_end = j + 3;
                let all_after_ok = all_end >= len || {
                    let b = upper_bytes[all_end];
                    !b.is_ascii_alphanumeric() && b != b'_'
                };

                if all_after_ok && !skip[j] {
                    let (line, col) = line_col(source, grant_start);
                    diags.push(Diagnostic {
                        rule: self.name(),
                        message:
                            "GRANT ALL is overly permissive; specify only the required privileges"
                                .to_string(),
                        line,
                        col,
                    });
                    // Advance past this GRANT ALL to continue scanning.
                    i = all_end;
                    continue;
                }
            }

            i += 1;
        }

        diags
    }
}
