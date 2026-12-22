use sqrust_core::{apply_edits, Diagnostic, FileContext, Rule};
use std::ops::Range;

pub struct WhitespaceBeforeSemicolon;

impl Rule for WhitespaceBeforeSemicolon {
    fn name(&self) -> &'static str {
        "Layout/WhitespaceBeforeSemicolon"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_whitespace(ctx)
            .map(|range| {
                let (line, col) = ctx.line_col(range.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Unexpected whitespace before semicolon".to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_whitespace(ctx).map(|range| (range, "")).collect();
        apply_edits(&ctx.source, &edits)
    }
}

/// The spaces and tabs before each `;` in code.
fn find_whitespace(ctx: &FileContext) -> impl Iterator<Item = Range<usize>> + '_ {
    ctx.source
        .match_indices(';')
        .map(|(offset, _)| offset)
        .filter(|&offset| ctx.skip_map().is_code(offset))
        .filter_map(|offset| {
            let start = ctx.source[..offset].trim_end_matches([' ', '\t']).len();
            (start < offset).then_some(start..offset)
        })
        .filter(|range| !ends_with_delimiter_command(&ctx.source[..range.start]))
}

/// True for the start of `DELIMITER ;`. That line is for the MySQL client,
/// which does not know the command without the space.
fn ends_with_delimiter_command(before: &str) -> bool {
    let line = before.rsplit('\n').next().unwrap_or(before);
    line.trim().eq_ignore_ascii_case("DELIMITER")
}
