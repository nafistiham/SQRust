use sqrust_core::{apply_edits, line_spans, Diagnostic, FileContext, LineSpan, Region, Rule};

pub struct MaxBlankLines {
    pub max_blank_lines: usize,
}

impl Default for MaxBlankLines {
    fn default() -> Self {
        Self { max_blank_lines: 1 }
    }
}

impl Rule for MaxBlankLines {
    fn name(&self) -> &'static str {
        "Layout/MaxBlankLines"
    }

    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic> {
        self.long_runs(ctx)
            .into_iter()
            .map(|run| Diagnostic {
                rule: self.name(),
                message: format!(
                    "Too many consecutive blank lines ({} found, maximum is {})",
                    run.lines.len(),
                    self.max_blank_lines
                ),
                // The first line beyond the maximum.
                line: run.first_line + self.max_blank_lines,
                col: 1,
            })
            .collect()
    }

    fn fix(&self, ctx: &FileContext) -> Option<String> {
        let edits: Vec<_> = self
            .long_runs(ctx)
            .into_iter()
            .map(|run| {
                let extra = &run.lines[self.max_blank_lines..];
                (extra[0].start..extra[extra.len() - 1].next, "")
            })
            .collect();
        apply_edits(&ctx.source, &edits)
    }
}

struct BlankRun {
    /// 1-indexed.
    first_line: usize,
    lines: Vec<LineSpan>,
}

impl MaxBlankLines {
    /// Runs of more than the allowed number of blank lines. Blank lines inside
    /// a string or a block comment are content, so they don't count.
    fn long_runs(&self, ctx: &FileContext) -> Vec<BlankRun> {
        let mut runs: Vec<BlankRun> = Vec::new();
        let mut previous_was_blank = false;
        for (i, line) in line_spans(&ctx.source).enumerate() {
            let is_content = ctx
                .skip_map()
                .region(line.start)
                .is_some_and(|region| region.is_verbatim() || region == Region::BlockComment);
            let is_blank = !is_content && ctx.source[line.start..line.end].trim().is_empty();
            if is_blank && previous_was_blank {
                if let Some(run) = runs.last_mut() {
                    run.lines.push(line);
                }
            } else if is_blank {
                runs.push(BlankRun {
                    first_line: i + 1,
                    lines: vec![line],
                });
            }
            previous_was_blank = is_blank;
        }
        runs.retain(|run| run.lines.len() > self.max_blank_lines);
        runs
    }
}
