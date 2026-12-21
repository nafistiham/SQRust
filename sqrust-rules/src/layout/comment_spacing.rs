use sqrust_core::{apply_edits, line_col, Diagnostic, FileContext, Region, Rule};

pub struct CommentSpacing;

impl Rule for CommentSpacing {
    fn name(&self) -> &'static str {
        "Layout/CommentSpacing"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        find_unspaced(ctx)
            .into_iter()
            .map(|offset| {
                let (line, col) = line_col(&ctx.source, offset);
                Diagnostic {
                    rule: self.name(),
                    message: "Line comment should have a space after '--'; write '-- comment'"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = find_unspaced(ctx)
            .into_iter()
            .map(|offset| (offset + 2..offset + 2, " "))
            .collect();
        apply_edits(&ctx.source, &edits)
    }
}

/// The offset of every `--` comment with text right after the dashes.
///
/// `---` is a divider and `--+` opens an optimizer hint, which a space would
/// turn off.
fn find_unspaced(ctx: &FileContext) -> Vec<usize> {
    let bytes = ctx.source.as_bytes();
    let skip = ctx.skip_map();
    let is_comment = |i: usize| skip.region(i) == Some(Region::LineComment);
    ctx.source
        .match_indices("--")
        .map(|(offset, _)| offset)
        .filter(|&offset| is_comment(offset) && (offset == 0 || !is_comment(offset - 1)))
        .filter(|&offset| {
            bytes
                .get(offset + 2)
                .is_some_and(|&b| !b.is_ascii_whitespace() && b != b'-' && b != b'+')
        })
        .collect()
}
