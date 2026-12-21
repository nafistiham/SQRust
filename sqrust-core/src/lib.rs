pub mod config;
pub mod scan;
pub use config::Config;
pub use scan::{
    apply_edits, is_word_byte, line_col, line_spans, next_char, LineSpan, Region, SkipMap, Token, TokenKind,
};

use sqlparser::ast::Statement;
use sqlparser::dialect::{
    AnsiDialect, BigQueryDialect, Dialect, DuckDbDialect, GenericDialect, MySqlDialect,
    PostgreSqlDialect, SnowflakeDialect,
};
use sqlparser::parser::Parser;
use sqlparser::tokenizer::{Token as ParserToken, Tokenizer};
use std::path::PathBuf;
use std::sync::OnceLock;

/// A single lint violation produced by a Rule.
pub struct Diagnostic {
    pub rule: &'static str,
    pub message: String,
    /// 1-indexed line number
    pub line: usize,
    /// 1-indexed column of the violation
    pub col: usize,
}

/// All information a Rule needs to check one file.
pub struct FileContext {
    pub path: PathBuf,
    pub source: String,
    /// Parsed SQL statements. Empty if the file could not be parsed.
    pub statements: Vec<Statement>,
    /// Parse error messages, if parsing failed.
    pub parse_errors: Vec<String>,
    /// The dialect the file was parsed with, or `None` for the generic one.
    pub dialect: Option<String>,
    skip_map: OnceLock<SkipMap>,
    tokens: OnceLock<Vec<Token>>,
}

impl FileContext {
    pub fn from_source(source: &str, path: &str) -> Self {
        Self::from_source_with_dialect(source, path, None)
    }

    pub fn from_source_with_dialect(source: &str, path: &str, dialect: Option<&str>) -> Self {
        let parsed = Parser::parse_sql(parser_dialect(dialect).as_ref(), source);
        let (statements, parse_errors) = match parsed {
            Ok(statements) => (statements, Vec::new()),
            Err(e) => (Vec::new(), vec![e.to_string()]),
        };
        FileContext {
            path: PathBuf::from(path),
            source: source.to_string(),
            statements,
            parse_errors,
            dialect: dialect.map(str::to_string),
            skip_map: OnceLock::new(),
            tokens: OnceLock::new(),
        }
    }

    /// Which bytes of `source` are strings, comments or Jinja rather than SQL
    /// code. Scanned once per file and shared by every rule.
    pub fn skip_map(&self) -> &SkipMap {
        self.skip_map
            .get_or_init(|| SkipMap::build(&self.source, self.dialect.as_deref()))
    }

    /// The words, symbols, strings and `{{ }}` tags of `source`, without
    /// whitespace or comments. Split once per file and shared by every rule.
    pub fn tokens(&self) -> &[Token] {
        self.tokens
            .get_or_init(|| scan::tokenize(&self.source, self.skip_map()))
    }

    /// True if `after` has the same strings, quoted names and Jinja tags as this
    /// file, in the same order. Formatting may move them but never edit them.
    ///
    /// The check runs on the parser's tokens as well as our own. A gap in our
    /// scan would otherwise hide the very mistake it led a fix to make.
    pub fn has_same_quoted_text(&self, after: &FileContext) -> bool {
        self.quoted_text() == after.quoted_text() && self.parser_strings() == after.parser_strings()
    }

    fn quoted_text(&self) -> Vec<String> {
        self.tokens()
            .iter()
            .filter_map(|token| match token.kind {
                TokenKind::String | TokenKind::QuotedIdentifier => {
                    Some(token.text(&self.source).to_string())
                }
                // A tag can span lines, whose trailing spaces may go.
                TokenKind::Jinja => Some(token.text(&self.source).split_whitespace().collect()),
                TokenKind::Word | TokenKind::Symbol => None,
            })
            .collect()
    }

    /// The string tokens the parser sees, or `None` if it can't split the file.
    /// It doesn't know Jinja, where `{# don't #}` opens no string, so files with
    /// tags have to do without this check.
    fn parser_strings(&self) -> Option<Vec<String>> {
        if self.skip_map().contains_region(Region::Jinja) {
            return None;
        }
        let dialect = parser_dialect(self.dialect.as_deref());
        let tokens = Tokenizer::new(dialect.as_ref(), &self.source)
            .with_unescape(false)
            .tokenize()
            .ok()?;
        let strings = tokens.into_iter().filter_map(|token| match token {
            ParserToken::Word(word) if word.quote_style.is_none() => None,
            ParserToken::Word(_) => Some(token.to_string()),
            ParserToken::Whitespace(_) | ParserToken::Number(..) | ParserToken::Char(_) => None,
            _ => format!("{token:?}").contains("String").then(|| token.to_string()),
        });
        Some(strings.collect())
    }

    /// Returns (1-indexed line number, line content) for each line.
    pub fn lines(&self) -> impl Iterator<Item = (usize, &str)> {
        self.source.lines().enumerate().map(|(i, line)| (i + 1, line))
    }
}

fn parser_dialect(name: Option<&str>) -> Box<dyn Dialect> {
    match name {
        Some("bigquery") => Box::new(BigQueryDialect {}),
        Some("snowflake") => Box::new(SnowflakeDialect {}),
        Some("duckdb") => Box::new(DuckDbDialect {}),
        Some("postgres") | Some("postgresql") => Box::new(PostgreSqlDialect {}),
        Some("mysql") => Box::new(MySqlDialect {}),
        Some("ansi") => Box::new(AnsiDialect {}),
        _ => Box::new(GenericDialect {}),
    }
}

/// Every lint rule implements this trait.
pub trait Rule: Send + Sync {
    fn name(&self) -> &'static str;
    fn check(&self, ctx: &FileContext) -> Vec<Diagnostic>;
    /// Returns the fixed source if this rule supports auto-fix, None otherwise.
    fn fix(&self, _ctx: &FileContext) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_sql_populates_statements() {
        let ctx = FileContext::from_source("SELECT 1; SELECT 2;", "t.sql");
        assert_eq!(ctx.statements.len(), 2);
        assert!(ctx.parse_errors.is_empty());
    }

    #[test]
    fn invalid_sql_stores_parse_error() {
        let ctx = FileContext::from_source("SELECT FROM FROM", "t.sql");
        assert!(ctx.statements.is_empty());
        assert!(!ctx.parse_errors.is_empty());
    }

    #[test]
    fn empty_sql_produces_no_statements_and_no_errors() {
        let ctx = FileContext::from_source("", "t.sql");
        assert!(ctx.statements.is_empty());
        assert!(ctx.parse_errors.is_empty());
    }

    #[test]
    fn quoted_text_may_move_but_not_change() {
        let same = |dialect, a: &str, b: &str| {
            let context = |sql| FileContext::from_source_with_dialect(sql, "t.sql", dialect);
            context(a).has_same_quoted_text(&context(b))
        };
        assert!(same(None, "SELECT 'a  b' ,x", "SELECT 'a  b', x"));
        assert!(same(None, "{{ f(  \n a) }}", "{{ f(\n a) }}"));
        assert!(!same(None, "SELECT 'a  b'", "SELECT 'a b'"));
        assert!(!same(None, "SELECT \"a  b\"", "SELECT \"a b\""));
        assert!(!same(Some("postgres"), "SELECT $$a  b$$", "SELECT $$a b$$"));
        assert!(!same(None, "{{ ref('a') }}", "{{ ref('b') }}"));
        assert!(same(None, "{# don't #}\nSELECT 'a' ,'b'", "{# don't #}\nSELECT 'a','b'"));
    }

    #[test]
    fn lines_still_works_after_ast_addition() {
        let ctx = FileContext::from_source("SELECT 1\nFROM t\n", "t.sql");
        let lines: Vec<_> = ctx.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0], (1, "SELECT 1"));
        assert_eq!(lines[1], (2, "FROM t"));
    }
}
