pub mod config;
mod jinja;
pub mod scan;
pub use config::Config;
pub use scan::{
    apply_edits, is_word_byte, line_col, line_spans, next_char, LineSpan, Region, SkipMap, Token,
    TokenKind,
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
    skip_map: SkipMap,
    /// `source` with its Jinja tags replaced, if it has any.
    sql: Option<jinja::Parsed>,
    tokens: OnceLock<Vec<Token>>,
    line_starts: OnceLock<Vec<usize>>,
}

impl FileContext {
    pub fn from_source(source: &str, path: &str) -> Self {
        Self::from_source_with_dialect(source, path, None)
    }

    pub fn from_source_with_dialect(source: &str, path: &str, dialect: Option<&str>) -> Self {
        let skip_map = SkipMap::build(source, dialect);
        let sql = jinja::to_sql(source, &skip_map);
        let parsed = Parser::parse_sql(
            parser_dialect(dialect).as_ref(),
            sql.as_ref().map_or(source, |parsed| parsed.sql.as_str()),
        );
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
            skip_map,
            sql,
            tokens: OnceLock::new(),
            line_starts: OnceLock::new(),
        }
    }

    /// The text that `statements` was parsed from. It is `source`, except that
    /// each Jinja tag is replaced by a name or by spaces of the same length, so
    /// offsets are valid in both.
    ///
    /// A rule that looks up a name from the syntax tree has to search here. In
    /// `source` the name of a `{{ ref('orders') }}` doesn't occur.
    pub fn sql(&self) -> &str {
        self.sql.as_ref().map_or(&self.source, |parsed| &parsed.sql)
    }

    /// True if the user selected one of these dialects. `postgresql` counts as
    /// `postgres`.
    pub fn is_dialect(&self, names: &[&str]) -> bool {
        match self.dialect.as_deref() {
            Some("postgresql") => names.contains(&"postgres"),
            Some(dialect) => names.contains(&dialect),
            None => false,
        }
    }

    /// The 1-indexed line and column of an offset, counting characters. Unlike
    /// the function `line_col`, it doesn't read the file from the start again,
    /// which matters for a file with thousands of reports.
    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let starts = self.line_starts.get_or_init(|| {
            let newlines = self.source.match_indices('\n').map(|(i, _)| i + 1);
            std::iter::once(0).chain(newlines).collect()
        });
        let offset = offset.min(self.source.len());
        let line = starts.partition_point(|&start| start <= offset);
        let line_start = starts[line - 1];
        let (_, col) = line_col(&self.source[line_start..], offset - line_start);
        (line, col)
    }

    /// True if the position is inside a Jinja tag. What the syntax tree says
    /// there is about a stand-in, not about SQL the user wrote.
    pub fn is_in_tag(&self, line: usize, col: usize) -> bool {
        let start = match line.checked_sub(2) {
            None => 0,
            Some(n) => match self.source.match_indices('\n').nth(n) {
                Some((newline, _)) => newline + 1,
                None => return false,
            },
        };
        let column = self.source[start..].char_indices().nth(col.max(1) - 1);
        column.is_some_and(|(i, _)| self.skip_map.region(start + i) == Some(Region::Jinja))
    }

    /// A rule's message with any stand-in name turned back into its Jinja tag.
    pub fn restore_tags(&self, message: String) -> String {
        match &self.sql {
            Some(parsed) => parsed.restore_tags(&message),
            None => message,
        }
    }

    /// Which bytes of `source` are strings, comments or Jinja rather than SQL
    /// code. Scanned once per file and shared by every rule.
    pub fn skip_map(&self) -> &SkipMap {
        &self.skip_map
    }

    /// The words, symbols, strings and `{{ }}` tags of `source`, without
    /// whitespace or comments. Split once per file and shared by every rule.
    pub fn tokens(&self) -> &[Token] {
        self.tokens
            .get_or_init(|| scan::tokenize(&self.source, &self.skip_map))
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
            _ => format!("{token:?}")
                .contains("String")
                .then(|| token.to_string()),
        });
        Some(strings.collect())
    }

    /// Returns (1-indexed line number, line content) for each line.
    pub fn lines(&self) -> impl Iterator<Item = (usize, &str)> {
        self.source
            .lines()
            .enumerate()
            .map(|(i, line)| (i + 1, line))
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
    /// False for a rule that contradicts another one or asks for a style most
    /// projects don't follow. It runs only if `[rules] enable` lists it.
    fn enabled_by_default(&self) -> bool {
        true
    }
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
    fn a_dbt_model_is_parsed() {
        let source = "{{ config(materialized='table') }}\nSELECT a FROM {{ ref('t') }}\n";
        let ctx = FileContext::from_source(source, "t.sql");
        assert_eq!(ctx.parse_errors, Vec::<String>::new());
        assert_eq!(ctx.statements.len(), 1);
        assert_eq!(ctx.source, source);
        assert_eq!(ctx.sql().len(), source.len());
        assert!(ctx.is_in_tag(1, 4) && ctx.is_in_tag(2, 15));
        assert!(!ctx.is_in_tag(2, 8) && !ctx.is_in_tag(9, 1));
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
    fn line_col_agrees_with_the_function() {
        let source = "SELECT 'é'\n\r\n  x 数\n";
        let ctx = FileContext::from_source(source, "t.sql");
        for offset in 0..source.len() + 2 {
            assert_eq!(ctx.line_col(offset), line_col(source, offset), "{offset}");
        }
        assert_eq!(FileContext::from_source("", "t.sql").line_col(0), (1, 1));
    }

    #[test]
    fn postgresql_is_another_name_for_postgres() {
        let is_postgres = |dialect| {
            FileContext::from_source_with_dialect("", "t.sql", dialect).is_dialect(&["postgres"])
        };
        assert!(is_postgres(Some("postgres")) && is_postgres(Some("postgresql")));
        assert!(!is_postgres(Some("mysql")) && !is_postgres(None));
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
        assert!(same(
            None,
            "{# don't #}\nSELECT 'a' ,'b'",
            "{# don't #}\nSELECT 'a','b'"
        ));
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
