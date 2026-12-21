use sqrust_core::{apply_edits, Diagnostic, FileContext, Region, Rule};
use std::ops::Range;

pub struct MixedLineEndings;

impl Rule for MixedLineEndings {
    fn name(&self) -> &'static str {
        "Layout/MixedLineEndings"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        // Skip files that failed to parse entirely.
        if !ctx.parse_errors.is_empty() || crlf_to_replace(ctx).is_empty() {
            return Vec::new();
        }
        vec![Diagnostic {
            rule: self.name(),
            message: "Mixed line endings detected (both CRLF and LF); normalize to one style"
                .to_string(),
            line: 1,
            col: 1,
        }]
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = crlf_to_replace(ctx)
            .into_iter()
            .map(|r| (r, "\n"))
            .collect();
        apply_edits(&ctx.source, &edits)
    }
}

/// Every CRLF in a file that also has a bare LF. Line endings inside a string
/// are part of its value, so they neither count nor change.
fn crlf_to_replace(ctx: &FileContext) -> Vec<Range<usize>> {
    let bytes = ctx.source.as_bytes();
    let newlines: Vec<usize> = ctx
        .source
        .match_indices('\n')
        .map(|(i, _)| i)
        .filter(|&i| !ctx.skip_map().region(i).is_some_and(Region::is_verbatim))
        .collect();
    let is_crlf = |i: &usize| *i > 0 && bytes[*i - 1] == b'\r';
    if newlines.iter().all(is_crlf) {
        return Vec::new();
    }
    newlines
        .into_iter()
        .filter(is_crlf)
        .map(|i| i - 1..i + 1)
        .collect()
}
