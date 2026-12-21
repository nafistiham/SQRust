use sqrust_core::{Diagnostic, FileContext, Rule, SkipMap};

pub struct JoinOnNewLine;

impl Rule for JoinOnNewLine {
    fn name(&self) -> &'static str {
        "Layout/JoinOnNewLine"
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

    for (line_idx, line) in source.split('\n').enumerate() {
        let line_num = line_idx + 1;
        let line_upper = line.to_uppercase();

        // Quick check: the line must contain JOIN somewhere (not in skip)
        // We do a line-level scan, then verify the relevant characters are not in
        // the skip set by computing the absolute byte offset.
        let line_offset = line_offset_in_source(source, line_idx);

        if !line_contains_join_keyword(&line_upper, line, line_offset, skip) {
            continue;
        }

        if !line_contains_on_keyword(&line_upper, line, line_offset, skip) {
            continue;
        }

        // Both JOIN and ON appear on the same line outside strings/comments.
        let col = line_upper.find("JOIN").unwrap_or(0) + 1;
        diags.push(Diagnostic {
            rule: rule_name,
            message: "ON clause is on the same line as JOIN; prefer placing ON on the next line for readability".to_string(),
            line: line_num,
            col,
        });
    }

    diags
}

/// Returns the byte offset where line `line_idx` starts in `source`.
fn line_offset_in_source(source: &str, line_idx: usize) -> usize {
    if line_idx == 0 {
        return 0;
    }
    let mut offset = 0;
    for (i, line) in source.split('\n').enumerate() {
        if i == line_idx {
            return offset;
        }
        offset += line.len() + 1; // +1 for the '\n'
    }
    offset
}

/// Returns true if the line contains a JOIN keyword outside strings/comments.
fn line_contains_join_keyword(
    line_upper: &str,
    _line: &str,
    line_offset: usize,
    skip: &[bool],
) -> bool {
    // Look for JOIN in the upper-cased version. Verify the position is not skipped.
    let bytes = line_upper.as_bytes();
    let len = bytes.len();
    let mut i = 0;

    while i + 4 <= len {
        if &bytes[i..i + 4] == b"JOIN" {
            let abs = line_offset + i;
            let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
            let after_ok = i + 4 >= len || !is_word_char(bytes[i + 4]);
            if before_ok && after_ok && (abs >= skip.len() || !skip[abs]) {
                return true;
            }
        }
        i += 1;
    }

    false
}

/// Returns true if the line contains an `ON` keyword outside strings/comments,
/// AND that `ON` appears after any JOIN on the same line.
fn line_contains_on_keyword(
    line_upper: &str,
    _line: &str,
    line_offset: usize,
    skip: &[bool],
) -> bool {
    let bytes = line_upper.as_bytes();
    let len = bytes.len();

    // Find the position of the JOIN keyword first so we only look for ON after it.
    let join_pos = find_join_pos(bytes, len, line_offset, skip);
    let mut i = join_pos.unwrap_or(0);

    while i + 2 <= len {
        if &bytes[i..i + 2] == b"ON" {
            let abs = line_offset + i;
            let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
            let after_ok = i + 2 >= len || !is_word_char(bytes[i + 2]);
            if before_ok && after_ok && (abs >= skip.len() || !skip[abs]) {
                return true;
            }
        }
        i += 1;
    }

    false
}

/// Finds the byte position within the line where JOIN starts.
fn find_join_pos(bytes: &[u8], len: usize, line_offset: usize, skip: &[bool]) -> Option<usize> {
    let mut i = 0;
    while i + 4 <= len {
        if &bytes[i..i + 4] == b"JOIN" {
            let abs = line_offset + i;
            let before_ok = i == 0 || !is_word_char(bytes[i - 1]);
            let after_ok = i + 4 >= len || !is_word_char(bytes[i + 4]);
            if before_ok && after_ok && (abs >= skip.len() || !skip[abs]) {
                return Some(i);
            }
        }
        i += 1;
    }
    None
}

#[inline]
fn is_word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
