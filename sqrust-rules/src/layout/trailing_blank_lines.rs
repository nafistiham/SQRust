use sqrust_core::{line_spans, Diagnostic, FileContext, Region, Rule};

pub struct TrailingBlankLines;

impl Rule for TrailingBlankLines {
    fn name(&self) -> &'static str {
        "Layout/TrailingBlankLines"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        match content_end(ctx) {
            Some(end) if end.offset < ctx.source.len() => vec![Diagnostic {
                rule: self.name(),
                message: "File has trailing blank line(s)".to_string(),
                line: end.lines + 1,
                col: 1,
            }],
            _ => Vec::new(),
        }
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let end = content_end(ctx)?.offset;
        (end < ctx.source.len()).then(|| ctx.source[..end].to_string())
    }
}

struct ContentEnd {
    /// The offset after the last line with content, its line ending included.
    offset: usize,
    /// How many lines come before that offset.
    lines: usize,
}

/// Where the last line with content ends. `None` for a blank file, and for one
/// that ends inside an unterminated string.
fn content_end(ctx: &FileContext) -> Option<ContentEnd> {
    let last = ctx.source.len().checked_sub(1)?;
    if ctx.skip_map().region(last).is_some_and(Region::is_verbatim) {
        return None;
    }
    line_spans(&ctx.source)
        .enumerate()
        .filter(|(_, line)| !ctx.source[line.start..line.end].trim().is_empty())
        .last()
        .map(|(i, line)| ContentEnd {
            offset: line.next,
            lines: i + 1,
        })
}
