//! A single lexical scan that tells SQL code apart from text that only looks
//! like code: string literals, quoted identifiers, comments and Jinja tags.
//!
//! Text rules used to carry their own copy of this scan, and the copies
//! disagreed about block comments, dollar quotes and backslash escapes. A rule
//! that gets this wrong either reports SQL that is not there or, in `fix()`,
//! edits the inside of a string. There is now one implementation, and it knows
//! the dialect.

use std::ops::{Deref, Range};

/// What a byte of the source belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Code,
    /// A string literal, delimiters included.
    String,
    /// A quoted identifier, delimiters included.
    QuotedIdentifier,
    /// `-- ...`, and `# ...` or `// ...` where the dialect has them. The
    /// newline that ends it is `Code`.
    LineComment,
    BlockComment,
    /// `{{ ... }}`, `{% ... %}` or `{# ... #}`, delimiters included.
    Jinja,
}

impl Region {
    /// True where a fix must not touch even the spaces: in a string or a quoted
    /// name they are part of the value, and a Jinja tag can hold strings.
    pub fn is_verbatim(self) -> bool {
        matches!(
            self,
            Region::String | Region::QuotedIdentifier | Region::Jinja
        )
    }
}

/// The parts of a dialect that change where strings and comments end.
#[derive(Clone, Copy, Debug, Default)]
struct Lexis {
    backslash_escapes: bool,
    triple_quotes: bool,
    double_quote_is_string: bool,
    hash_comments: bool,
    slash_comments: bool,
    nested_comments: bool,
    /// `--` starts a comment only before whitespace, so `5--1` is arithmetic.
    dash_comment_needs_space: bool,
    /// A backslash escapes the backtick that would end a name.
    backtick_escapes: bool,
    dollar_quotes: DollarQuotes,
}

/// Which `$...$` start a string.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum DollarQuotes {
    /// `$$` and `$tag$`.
    #[default]
    Tagged,
    /// Only `$$`. In Snowflake `$a` is a variable.
    Untagged,
    None,
}

impl Lexis {
    fn of(dialect: Option<&str>) -> Self {
        match dialect {
            Some("bigquery") => Lexis {
                backslash_escapes: true,
                backtick_escapes: true,
                dollar_quotes: DollarQuotes::None,
                triple_quotes: true,
                double_quote_is_string: true,
                hash_comments: true,
                ..Lexis::default()
            },
            Some("mysql") => Lexis {
                backslash_escapes: true,
                dollar_quotes: DollarQuotes::None,
                double_quote_is_string: true,
                hash_comments: true,
                dash_comment_needs_space: true,
                ..Lexis::default()
            },
            Some("snowflake") => Lexis {
                backslash_escapes: true,
                dollar_quotes: DollarQuotes::Untagged,
                hash_comments: true,
                slash_comments: true,
                ..Lexis::default()
            },
            Some("postgres") | Some("postgresql") | Some("duckdb") => Lexis {
                nested_comments: true,
                ..Lexis::default()
            },
            _ => Lexis::default(),
        }
    }
}

/// Marks every byte of a source text that is not SQL code.
///
/// Dereferences to `[bool]`, where `true` means "skip this byte".
#[derive(Clone, Debug)]
pub struct SkipMap {
    regions: Vec<Region>,
    skip: Vec<bool>,
    /// Where each region that isn't code ends, in ascending order.
    ends: Vec<usize>,
    tags: Vec<Tag>,
}

/// A Jinja tag, wherever it occurs except in a SQL comment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tag {
    pub start: usize,
    pub end: usize,
    pub in_string: bool,
}

impl Tag {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end]
    }
}

impl Deref for SkipMap {
    type Target = [bool];

    fn deref(&self) -> &[bool] {
        &self.skip
    }
}

impl SkipMap {
    pub fn build(source: &str, dialect: Option<&str>) -> Self {
        let mut scanner = Scanner {
            bytes: source.as_bytes(),
            regions: vec![Region::Code; source.len()],
            ends: Vec::new(),
            tags: Vec::new(),
            lexis: Lexis::of(dialect),
        };
        scanner.run();
        let skip = scanner.regions.iter().map(|r| *r != Region::Code).collect();
        SkipMap {
            regions: scanner.regions,
            skip,
            ends: scanner.ends,
            tags: scanner.tags,
        }
    }

    /// True if the byte at `offset` is SQL code. False past the end.
    #[inline]
    pub fn is_code(&self, offset: usize) -> bool {
        self.region(offset) == Some(Region::Code)
    }

    /// True if the byte at `offset` is inside a string, a quoted identifier, a
    /// comment or a Jinja tag. False past the end.
    #[inline]
    pub fn is_skipped(&self, offset: usize) -> bool {
        self.skip.get(offset).copied().unwrap_or(false)
    }

    /// What the byte at `offset` belongs to, or `None` past the end.
    #[inline]
    pub fn region(&self, offset: usize) -> Option<Region> {
        self.regions.get(offset).copied()
    }

    pub(crate) fn tags(&self) -> &[Tag] {
        &self.tags
    }

    pub fn contains_region(&self, region: Region) -> bool {
        self.regions.contains(&region)
    }

    /// The offset after the string, comment or tag that `offset` is in, or
    /// `offset + 1` for code.
    pub fn region_end(&self, offset: usize) -> usize {
        if !self.is_skipped(offset) {
            return offset + 1;
        }
        self.ends[self.ends.partition_point(|&end| end <= offset)]
    }
}

struct Scanner<'a> {
    bytes: &'a [u8],
    regions: Vec<Region>,
    ends: Vec<usize>,
    tags: Vec<Tag>,
    lexis: Lexis,
}

impl Scanner<'_> {
    fn run(&mut self) {
        let mut i = 0;
        while i < self.bytes.len() {
            i = self.step(i);
        }
    }

    fn at(&self, i: usize, text: &[u8]) -> bool {
        self.bytes[i.min(self.bytes.len())..].starts_with(text)
    }

    fn mark(&mut self, from: usize, to: usize, region: Region) -> usize {
        self.regions[from..to].fill(region);
        self.ends.push(to);
        to
    }

    /// Classify whatever starts at `i` and return the offset after it.
    fn step(&mut self, i: usize) -> usize {
        match self.bytes[i] {
            b'-' if self.at(i, b"--") && self.dashes_open_comment(i) => self.line_comment(i),
            b'#' if self.lexis.hash_comments => self.line_comment(i),
            b'/' if self.at(i, b"/*") => self.block_comment(i),
            b'/' if self.lexis.slash_comments && self.at(i, b"//") => self.line_comment(i),
            b'\'' => {
                let backslash = self.lexis.backslash_escapes || self.has_escape_prefix(i);
                self.quoted(i, Region::String, backslash)
            }
            b'"' if self.lexis.double_quote_is_string => {
                self.quoted(i, Region::String, self.lexis.backslash_escapes)
            }
            b'"' => self.quoted(i, Region::QuotedIdentifier, false),
            b'`' => self.quoted(i, Region::QuotedIdentifier, self.lexis.backtick_escapes),
            b'$' if self.lexis.dollar_quotes != DollarQuotes::None => self.dollar_quoted(i),
            b'{' => match self.jinja_end(i) {
                Some(end) => {
                    self.tags.push(Tag {
                        start: i,
                        end,
                        in_string: false,
                    });
                    self.mark(i, end, Region::Jinja)
                }
                None => i + 1,
            },
            _ => i + 1,
        }
    }

    fn dashes_open_comment(&self, start: usize) -> bool {
        !self.lexis.dash_comment_needs_space
            || match self.bytes.get(start + 2) {
                Some(b) => b.is_ascii_whitespace() || b.is_ascii_control(),
                None => true,
            }
    }

    fn line_comment(&mut self, start: usize) -> usize {
        let end = find(self.bytes, start, b"\n").unwrap_or(self.bytes.len());
        self.mark(start, end, Region::LineComment)
    }

    fn block_comment(&mut self, start: usize) -> usize {
        let mut depth = 1;
        let mut i = start + 2;
        while i < self.bytes.len() {
            if self.at(i, b"*/") {
                i += 2;
                depth -= 1;
                if depth == 0 {
                    break;
                }
            } else if self.lexis.nested_comments && self.at(i, b"/*") {
                i += 2;
                depth += 1;
            } else {
                i += 1;
            }
        }
        self.mark(start, i, Region::BlockComment)
    }

    /// `E'...'` turns on backslash escapes in dialects that lack them.
    fn has_escape_prefix(&self, quote: usize) -> bool {
        quote > 0
            && matches!(self.bytes[quote - 1], b'e' | b'E')
            && !(quote > 1 && is_word_byte(self.bytes[quote - 2]))
    }

    /// A string or identifier that starts with the quote at `start`. The quote
    /// is escaped by doubling it, or by a backslash where `backslash` is set.
    fn quoted(&mut self, start: usize, region: Region, backslash: bool) -> usize {
        let quote = self.bytes[start];
        let triple = [quote; 3];
        let is_triple =
            self.lexis.triple_quotes && region == Region::String && self.at(start, &triple);
        let mut i = start + if is_triple { 3 } else { 1 };

        while i < self.bytes.len() {
            let b = self.bytes[i];
            if b == b'\\' && backslash {
                i += 2;
            } else if b == b'{' {
                // dbt writes '{{ var('start_date') }}'. The inner quotes belong
                // to the template, so they don't end the SQL string.
                // But `'{{'` is a whole string of its own.
                let is_string = self.at(i + 2, &[quote]);
                let end = self.jinja_end(i).filter(|_| !is_string);
                if let Some(end) = end {
                    self.tags.push(Tag {
                        start: i,
                        end,
                        in_string: true,
                    });
                }
                i = end.unwrap_or(i + 1);
            } else if b != quote {
                i += 1;
            } else if is_triple {
                if self.at(i, &triple) {
                    i += 3;
                    break;
                }
                i += 1;
            } else if self.at(i + 1, &[quote]) {
                i += 2;
            } else {
                i += 1;
                break;
            }
        }
        let end = i.min(self.bytes.len());
        self.mark(start, end, region)
    }

    /// `$$...$$` or `$tag$...$tag$`. A `$` that opens neither is code, such as
    /// the placeholder `$1` or the name `v$session`.
    fn dollar_quoted(&mut self, start: usize) -> usize {
        if start > 0 && is_word_byte(self.bytes[start - 1]) {
            return start + 1;
        }
        let mut i = start + 1;
        while i < self.bytes.len() && is_word_byte(self.bytes[i]) {
            i += 1;
        }
        let tag_is_name = i == start + 1 || !self.bytes[start + 1].is_ascii_digit();
        let has_tag = i > start + 1;
        let is_allowed = !has_tag || self.lexis.dollar_quotes == DollarQuotes::Tagged;
        if !tag_is_name || !is_allowed || !self.at(i, b"$") {
            return start + 1;
        }
        let delimiter = &self.bytes[start..=i];
        match find(self.bytes, i + 1, delimiter) {
            Some(close) => self.mark(start, close + delimiter.len(), Region::String),
            None => start + 1,
        }
    }

    /// The offset after the closing quote of a string inside a Jinja tag.
    fn jinja_string_end(&self, mut i: usize, quote: u8) -> Option<usize> {
        while i < self.bytes.len() {
            match self.bytes[i] {
                b'\\' => i += 2,
                b if b == quote => return Some(i + 1),
                _ => i += 1,
            }
        }
        None
    }

    /// The offset after the Jinja tag that starts at `start`, if one does and
    /// it is closed.
    fn jinja_end(&self, start: usize) -> Option<usize> {
        let close: &[u8] = match self.bytes.get(start + 1)? {
            b'{' => b"}}",
            b'%' => b"%}",
            b'#' => return find(self.bytes, start + 2, b"#}").map(|p| p + 2),
            _ => return None,
        };
        // Skip quoted text first, since it may hold the closing delimiter. An
        // unbalanced quote falls back to the first delimiter.
        let mut i = start + 2;
        while i < self.bytes.len() {
            match self.bytes[i] {
                q @ (b'\'' | b'"') => match self.jinja_string_end(i + 1, q) {
                    Some(end) => i = end,
                    None => break,
                },
                _ if self.at(i, close) => return Some(i + 2),
                _ => i += 1,
            }
        }
        find(self.bytes, start + 2, close).map(|p| p + 2)
    }
}

/// What a [`Token`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    /// A keyword, name or number. Letters outside ASCII count, so `café` is one
    /// word.
    Word,
    /// One character of punctuation. `<=` is two of these.
    Symbol,
    String,
    QuotedIdentifier,
    /// A Jinja tag that stands for something, `{{ ... }}`.
    Jinja,
}

/// One piece of SQL. Whitespace, comments and the Jinja tags `{% %}` and
/// `{# #}` are left out, so the token before `JOIN` in `LEFT /* x */ JOIN` is
/// `LEFT`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub start: usize,
    pub end: usize,
    /// How many `(`, `[` and `{` are open around it. A bracket has the depth of
    /// the text outside it, so a pair shares one depth.
    pub depth: usize,
}

impl Token {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.start..self.end]
    }

    /// True if this is the given keyword in any case. Quoted text never is.
    pub fn is_word(&self, source: &str, word: &str) -> bool {
        self.kind == TokenKind::Word && self.text(source).eq_ignore_ascii_case(word)
    }

    pub fn is_symbol(&self, source: &str, symbol: char) -> bool {
        self.kind == TokenKind::Symbol && self.text(source).starts_with(symbol)
    }
}

/// Split `source` into tokens, given its skip map.
pub fn tokenize(source: &str, skip: &SkipMap) -> Vec<Token> {
    let bytes = source.as_bytes();
    let is_word = |i: usize| {
        i < bytes.len()
            && skip.is_code(i)
            && (is_word_byte(bytes[i]) || !bytes[i].is_ascii() || bytes[i] == b'$')
    };
    let mut tokens = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        let start = i;
        let region = skip.regions[i];
        let kind = match region {
            Region::Code if bytes[i].is_ascii_whitespace() => {
                i += 1;
                continue;
            }
            Region::Code if is_word(i) => {
                while is_word(i) {
                    i += 1;
                }
                TokenKind::Word
            }
            Region::Code => {
                i += 1;
                TokenKind::Symbol
            }
            _ => {
                i = skip.region_end(i);
                match region {
                    Region::String => TokenKind::String,
                    Region::QuotedIdentifier => TokenKind::QuotedIdentifier,
                    Region::Jinja if source[start..].starts_with("{{") => TokenKind::Jinja,
                    _ => continue,
                }
            }
        };
        if kind == TokenKind::Symbol && matches!(bytes[start], b')' | b']' | b'}') {
            depth = depth.saturating_sub(1);
        }
        tokens.push(Token {
            kind,
            start,
            end: i,
            depth,
        });
        if kind == TokenKind::Symbol && matches!(bytes[start], b'(' | b'[' | b'{') {
            depth += 1;
        }
    }
    tokens
}

fn find(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    haystack
        .get(from..)?
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

/// True for `[a-zA-Z0-9_]`.
#[inline]
pub fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// The offset of the character after the one at `offset`. Searching on from
/// `offset + 1` instead panics when that character takes more than one byte.
pub fn next_char(text: &str, offset: usize) -> usize {
    (offset + 1..text.len())
        .find(|&i| text.is_char_boundary(i))
        .unwrap_or(text.len())
}

/// The 1-indexed line and column of a byte offset. The column counts
/// characters, so it matches what an editor shows on a line with accents.
pub fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let mut offset = offset.min(source.len());
    while !source.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &source[..offset];
    let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
    let line_start = before.rfind('\n').map_or(0, |p| p + 1);
    (line, before[line_start..].chars().count() + 1)
}

/// One line of a source text, as byte offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineSpan {
    pub start: usize,
    /// End of the text, before `\n` or `\r\n`.
    pub end: usize,
    /// Start of the next line, after the line ending.
    pub next: usize,
}

/// The lines of `source`, each with its own line ending kept apart. Like
/// `str::lines`, there is no empty line after a final newline.
pub fn line_spans(source: &str) -> impl Iterator<Item = LineSpan> + '_ {
    let mut start = 0;
    std::iter::from_fn(move || {
        if start >= source.len() {
            return None;
        }
        let (text_end, next) = match source[start..].find('\n') {
            Some(p) => (start + p, start + p + 1),
            None => (source.len(), source.len()),
        };
        let has_cr = next > text_end && source[start..text_end].ends_with('\r');
        let line = LineSpan {
            start,
            end: text_end - usize::from(has_cr),
            next,
        };
        start = next;
        Some(line)
    })
}

/// Replace byte ranges of `source`, given in ascending order without overlap.
/// Returns `None` when that changes nothing, which is what `Rule::fix` expects.
///
/// Fixes should go through here. Building the output by hand is how earlier
/// ones came to split multi-byte characters and rewrite line endings.
pub fn apply_edits<S: AsRef<str>>(source: &str, edits: &[(Range<usize>, S)]) -> Option<String> {
    let mut out = String::with_capacity(source.len() + edits.len());
    let mut from = 0;
    for (range, text) in edits {
        out.push_str(&source[from..range.start]);
        out.push_str(text.as_ref());
        from = range.end;
    }
    out.push_str(&source[from..]);
    (out != source).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The source with every skipped byte replaced by `~`.
    fn masked(source: &str, dialect: Option<&str>) -> String {
        let map = SkipMap::build(source, dialect);
        assert_eq!(map.len(), source.len());
        source
            .bytes()
            .enumerate()
            .map(|(i, b)| if map.is_code(i) { b as char } else { '~' })
            .collect()
    }

    #[test]
    fn single_quoted_string_with_doubled_quote() {
        assert_eq!(masked("a 'it''s' b", None), "a ~~~~~~~ b");
    }

    #[test]
    fn string_spans_lines() {
        assert_eq!(masked("'a  \nb' c", None), "~~~~~~~ c");
    }

    #[test]
    fn backslash_escapes_only_where_the_dialect_has_them() {
        let sql = r"'it\'s' x";
        for d in ["mysql", "bigquery", "snowflake"] {
            assert_eq!(masked(sql, Some(d)), "~~~~~~~ x", "{d}");
        }
        // Elsewhere the backslash is an ordinary character, so `\'` ends it.
        assert_eq!(masked(r"'c:\' x", Some("postgres")), "~~~~~ x");
    }

    #[test]
    fn escape_string_prefix_enables_backslashes() {
        assert_eq!(masked(r"E'it\'s' x", Some("postgres")), "E~~~~~~~ x");
        // `date'...'` ends in `e` but isn't the prefix.
        assert_eq!(masked(r"date'\' x", Some("postgres")), "date~~~ x");
    }

    #[test]
    fn dollar_quotes_with_and_without_a_tag() {
        assert_eq!(masked("$$a 'b$$ c", Some("postgres")), "~~~~~~~~ c");
        assert_eq!(masked("$t$a $$ b$t$ c", Some("postgres")), "~~~~~~~~~~~~ c");
    }

    #[test]
    fn dollar_that_opens_no_string_is_code() {
        for sql in ["$1 + $2", "v$session x$y", "a $$ b", "$1$ x $1$"] {
            assert_eq!(masked(sql, None), sql);
        }
    }

    #[test]
    fn bigquery_triple_quotes() {
        assert_eq!(masked("'''it's a''' x", Some("bigquery")), "~~~~~~~~~~~~ x");
        assert_eq!(
            masked("\"\"\"a \"b\" c\"\"\" x", Some("bigquery")),
            "~~~~~~~~~~~~~ x"
        );
    }

    #[test]
    fn double_quotes_are_strings_or_identifiers_by_dialect() {
        let region = |d| SkipMap::build("\"a\"", Some(d)).region(1);
        assert_eq!(region("postgres"), Some(Region::QuotedIdentifier));
        assert_eq!(region("bigquery"), Some(Region::String));
    }

    #[test]
    fn comments() {
        assert_eq!(masked("a -- b\nc", None), "a ~~~~\nc");
        assert_eq!(masked("a /* b\n */ c", None), "a ~~~~~~~~ c");
        assert_eq!(masked("a # b\nc", Some("mysql")), "a ~~~\nc");
        assert_eq!(masked("a # b", Some("postgres")), "a # b");
        assert_eq!(masked("a // b\nc", Some("snowflake")), "a ~~~~\nc");
    }

    #[test]
    fn mysql_dashes_need_a_space_to_open_a_comment() {
        assert_eq!(masked("5--1 -- b", Some("mysql")), "5--1 ~~~~");
        assert_eq!(masked("5--1", None), "5~~~");
        assert_eq!(masked("a --", Some("mysql")), "a ~~");
    }

    #[test]
    fn line_spans_keep_each_line_ending_apart() {
        let spans: Vec<_> = line_spans("a\r\n\nbc")
            .map(|l| (l.start, l.end, l.next))
            .collect();
        assert_eq!(spans, [(0, 1, 3), (3, 3, 4), (4, 6, 6)]);
        assert_eq!(line_spans("a\n").count(), 1);
        assert_eq!(line_spans("").count(), 0);
    }

    #[test]
    fn apply_edits_replaces_ranges_and_reports_no_change() {
        assert_eq!(
            apply_edits("é != b", &[(3..5, "<>")]),
            Some("é <> b".to_string())
        );
        assert_eq!(apply_edits("ab", &[(0..1, "a")]), None);
        assert_eq!(apply_edits::<&str>("ab", &[]), None);
    }

    #[test]
    fn block_comments_nest_only_where_the_dialect_nests_them() {
        let sql = "/* a /* b */ c */ d";
        assert_eq!(masked(sql, Some("postgres")), "~~~~~~~~~~~~~~~~~ d");
        assert_eq!(masked(sql, Some("mysql")), "~~~~~~~~~~~~ c */ d");
    }

    #[test]
    fn jinja_tags() {
        assert_eq!(masked("{{ ref('a') }} b", None), "~~~~~~~~~~~~~~ b");
        assert_eq!(masked("{%- if x -%} b", None), "~~~~~~~~~~~~ b");
        assert_eq!(masked("{# don't #} b", None), "~~~~~~~~~~~ b");
        assert_eq!(masked("{{ '}}' }} b", None), "~~~~~~~~~~ b");
    }

    #[test]
    fn braces_in_quotes_are_a_plain_string() {
        assert_eq!(masked("'{{' a, '}}' b", None), "~~~~ a, ~~~~ b");
        assert_eq!(masked("'{%' a '%}'", None), "~~~~ a ~~~~");
    }

    #[test]
    fn a_backslash_escapes_a_quote_in_a_jinja_string() {
        assert_eq!(masked("{{ 'it\\'s }}' }} a", None), "~~~~~~~~~~~~~~~~ a");
        assert_eq!(
            masked("{% set a = 'it\\'s' %} b {% set c = 'can\\'t' %}", None),
            "~~~~~~~~~~~~~~~~~~~~~ b ~~~~~~~~~~~~~~~~~~~~~~"
        );
    }

    #[test]
    fn dollar_quotes_and_backticks_by_dialect() {
        assert_eq!(masked("$a$ x $a$", Some("mysql")), "$a$ x $a$");
        assert_eq!(masked("$$ x $$", Some("mysql")), "$$ x $$");
        assert_eq!(masked("$a$, $a$", Some("snowflake")), "$a$, $a$");
        assert_eq!(masked("$$ x $$ b", Some("snowflake")), "~~~~~~~ b");
        assert_eq!(masked("`a\\`b`, c", Some("bigquery")), "~~~~~~, c");
        assert_eq!(masked("`a\\`, c", Some("mysql")), "~~~~, c");
    }

    #[test]
    fn jinja_inside_a_string_does_not_end_it() {
        assert_eq!(masked("'{{ var('d') }}' b", None), "~~~~~~~~~~~~~~~~ b");
    }

    #[test]
    fn unterminated_text() {
        assert_eq!(masked("a 'b", None), "a ~~");
        assert_eq!(masked("a /* b", None), "a ~~~~");
        assert_eq!(masked("{{ a", None), "{{ a");
        assert_eq!(masked(r"'a\", Some("mysql")), "~~~");
    }

    #[test]
    fn regions_that_touch_keep_their_own_ends() {
        let map = SkipMap::build("{{ a }}{{ b }}'x'c", None);
        assert_eq!(map.region_end(0), 7);
        assert_eq!(map.region_end(7), 14);
        assert_eq!(map.region_end(15), 17);
        assert_eq!(map.region_end(17), 18);
    }

    #[test]
    fn tokens_skip_comments_and_track_depth() {
        let sql = "SELECT f(café, '(' )[1] -- (\nFROM {{ ref('t') }} {% if x %}";
        let tokens = tokenize(sql, &SkipMap::build(sql, None));
        let found: Vec<_> = tokens.iter().map(|t| (t.text(sql), t.depth)).collect();
        assert_eq!(
            found,
            [
                ("SELECT", 0),
                ("f", 0),
                ("(", 0),
                ("café", 1),
                (",", 1),
                ("'('", 1),
                (")", 0),
                ("[", 0),
                ("1", 1),
                ("]", 0),
                ("FROM", 0),
                ("{{ ref('t') }}", 0),
            ]
        );
        assert!(tokens[0].is_word(sql, "select"));
        assert!(!tokens[5].is_word(sql, "("));
        assert!(tokens[2].is_symbol(sql, '('));
    }

    #[test]
    fn past_the_end_is_neither_code_nor_skipped() {
        let map = SkipMap::build("a", None);
        assert!(!map.is_code(1));
        assert!(!map.is_skipped(1));
    }

    #[test]
    fn next_char_steps_over_wide_characters() {
        assert_eq!(next_char("aé", 0), 1);
        assert_eq!(next_char("éa", 0), 2);
        assert_eq!(next_char("a", 0), 1);
    }

    #[test]
    fn line_col_counts_characters() {
        let sql = "SELECT 1\nFROM café x";
        assert_eq!(line_col(sql, 0), (1, 1));
        assert_eq!(line_col(sql, sql.find('x').unwrap()), (2, 11));
        // Inside the two bytes of `é`, and past the end.
        assert_eq!(line_col(sql, sql.find('é').unwrap() + 1), (2, 9));
        assert_eq!(line_col(sql, 999), (2, 12));
    }
}
