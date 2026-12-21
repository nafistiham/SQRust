use sqrust_core::{line_col, Diagnostic, FileContext, Region, Rule};
use std::ops::Range;

pub struct CommentStyle;

impl Rule for CommentStyle {
    fn name(&self) -> &'static str {
        "Layout/CommentStyle"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        block_comments(ctx)
            .filter(|comment| can_be_line_comment(&ctx.source, comment))
            .map(|comment| {
                let (line, col) = line_col(&ctx.source, comment.start);
                Diagnostic {
                    rule: self.name(),
                    message: "Single-line /* */ comment; use -- for single-line comments"
                        .to_string(),
                    line,
                    col,
                }
            })
            .collect()
    }
}

fn block_comments(ctx: &FileContext) -> impl Iterator<Item = Range<usize>> + '_ {
    let skip = ctx.skip_map();
    let next_region = |&at: &usize| Some(skip.region_end(at)).filter(|&end| end < ctx.source.len());
    let first = Some(0).filter(|_| !ctx.source.is_empty());
    std::iter::successors(first, next_region)
        .filter(|&at| skip.region(at) == Some(Region::BlockComment))
        .map(|at| at..skip.region_end(at))
}

/// With code after it on the line, `--` would comment out that code. Databases
/// read hints only from `/*+ */` or `/*! */`.
fn can_be_line_comment(source: &str, comment: &Range<usize>) -> bool {
    let text = &source[comment.clone()];
    let rest_of_line = source[comment.end..].lines().next().unwrap_or("");
    let is_hint = text.starts_with("/*+") || text.starts_with("/*!");
    !text.contains('\n') && !is_hint && rest_of_line.trim().is_empty()
}
