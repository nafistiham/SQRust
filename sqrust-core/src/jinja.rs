//! Turns a dbt model into plain SQL that the parser accepts.
//!
//! A model is a Jinja template, so the parser rejects it and every rule that
//! needs a syntax tree is silent. Rendering it would take dbt and a project.
//! Instead each tag is replaced by text of the same length: a name where the
//! tag stands for a value, and spaces where it only controls the template. All
//! offsets and line numbers stay valid for the original file.
//!
//! ```text
//! {% if x %}SELECT a FROM {{ ref('orders') }}{% else %}SELECT 1{% endif %}
//!           SELECT a FROM j__ref__orders____
//! ```

use crate::scan::{is_word_byte, SkipMap, Tag};

/// Words after which a tag is an operand. After any other word it is taken for
/// an extra clause, such as `FROM t {{ dbt_utils.group_by(2) }}`, and dropped.
const BEFORE_OPERAND: &[&str] = &[
    "ALL",
    "AND",
    "ANY",
    "AS",
    "BETWEEN",
    "BY",
    "CASE",
    "DATABASE",
    "DISTINCT",
    "ELSE",
    "EXISTS",
    "FROM",
    "HAVING",
    "ILIKE",
    "IN",
    "INTERVAL",
    "INTO",
    "IS",
    "JOIN",
    "LIKE",
    "LIMIT",
    "NOT",
    "OFFSET",
    "ON",
    "OR",
    "OVER",
    "QUALIFY",
    "RETURNING",
    "RLIKE",
    "ROLE",
    "SCHEMA",
    "SELECT",
    "SET",
    "TABLE",
    "THEN",
    "TO",
    "TOP",
    "UPDATE",
    "USE",
    "USING",
    "VALUES",
    "VIEW",
    "WAREHOUSE",
    "WHEN",
    "WHERE",
    "WITH",
];

/// Words that start a statement. A tag before one, like `{{ config(...) }}`,
/// isn't part of it.
const STATEMENT_START: &[&str] = &[
    "ALTER", "CREATE", "DELETE", "DROP", "GRANT", "INSERT", "MERGE", "SELECT", "SET", "TRUNCATE",
    "UPDATE", "USE", "WITH",
];

/// A query that says nothing about its columns, so no rule can object to it.
const QUERY: &str = "VALUES (1)";

/// SQL made from a template.
#[derive(Debug)]
pub(crate) struct Parsed {
    pub sql: String,
    /// Each name that stands for a tag, with the tag it replaced.
    names: Vec<(String, String)>,
}

impl Parsed {
    /// Put the tags back into a message that quotes names from the SQL.
    pub fn restore_tags(&self, message: &str) -> String {
        self.names
            .iter()
            .filter(|(name, _)| message.contains(name.as_str()))
            .fold(message.to_string(), |m, (name, tag)| m.replace(name, tag))
    }
}

/// Replace the Jinja tags of `source`, or return `None` if it has none.
pub(crate) fn to_sql(source: &str, skip: &SkipMap) -> Option<Parsed> {
    if skip.tags().is_empty() {
        return None;
    }
    let mut mask = Mask {
        source,
        out: source.as_bytes().to_vec(),
        names: Vec::new(),
    };
    mask.blank_inactive_branches(skip.tags());
    for (i, tag) in skip.tags().iter().enumerate() {
        if mask.is_blank(tag) {
            continue;
        }
        if tag.in_string {
            mask.write_name(tag);
        } else if tag.text(source).starts_with("{{") {
            mask.replace_expression(tag, &skip.tags()[i + 1..]);
        } else {
            mask.blank(tag.start, tag.end);
        }
    }
    let mut names = mask.names;
    // A name can start with another one, so the longest has to match first.
    names.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.cmp(b)));
    names.dedup();
    Some(Parsed {
        sql: String::from_utf8(mask.out).expect("tags are replaced whole, by ASCII"),
        names,
    })
}

struct Mask<'a> {
    source: &'a str,
    out: Vec<u8>,
    names: Vec<(String, String)>,
}

impl Mask<'_> {
    fn blank(&mut self, start: usize, end: usize) {
        for b in &mut self.out[start..end] {
            if !matches!(*b, b'\n' | b'\r') {
                *b = b' ';
            }
        }
    }

    fn is_blank(&self, tag: &Tag) -> bool {
        self.out[tag.start..tag.end]
            .iter()
            .all(u8::is_ascii_whitespace)
    }

    /// Keep one version of the SQL: the first branch of each `if`, the body of
    /// a `for` once. Text that never reaches the query goes: other branches, the
    /// value of `{% set x %}...{% endset %}`, and separators between loop items.
    fn blank_inactive_branches(&mut self, tags: &[Tag]) {
        // Each open block, and where its text to remove starts.
        let mut open: Vec<(&str, Option<usize>)> = Vec::new();
        for tag in tags.iter().filter(|t| !t.in_string) {
            let Some((name, rest)) = statement(tag.text(self.source)) else {
                continue;
            };
            match name {
                "if" => {
                    let is_separator = rest.contains("loop.last") || rest.contains("loop.first");
                    open.push((name, is_separator.then_some(tag.end)));
                }
                "elif" | "else" => {
                    if let Some((_, from @ None)) = open.last_mut() {
                        *from = Some(tag.start);
                    }
                }
                "set" if !rest.contains('=') => open.push((name, Some(tag.end))),
                "for" => open.push((name, None)),
                "endif" | "endfor" | "endset" => {
                    if open.last().is_some_and(|(n, _)| name[3..] == **n) {
                        if let Some((_, Some(from))) = open.pop() {
                            self.blank(from, tag.start);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `{{ ... }}` becomes a name, a stand-in query, or nothing, depending on
    /// what is around it.
    fn replace_expression(&mut self, tag: &Tag, later: &[Tag]) {
        let before = self.previous(tag.start);
        let after = self.next(tag.end, later);
        let is_after = |words: &[&str]| words.iter().any(|w| before.0.eq_ignore_ascii_case(w));

        // `prefix_{{ x }}`, `{{ x }}_suffix` and `{{ db }}.t` are parts of a name.
        let touches_name = |i: Option<usize>| {
            i.and_then(|i| self.out.get(i))
                .is_some_and(|&b| is_word_byte(b) || b == b'.')
        };
        if touches_name(tag.start.checked_sub(1)) || touches_name(Some(tag.end)) {
            return self.write_name(tag);
        }

        let starts_statement = matches!(before.0, "" | ";");
        let holds_query = before.0 == "(" && before.1.eq_ignore_ascii_case("AS");
        let ends_here = matches!(after, "" | ";" | ")");
        let follows_set_operator = is_after(&["UNION", "INTERSECT", "EXCEPT", "MINUS"])
            || (is_after(&["ALL", "DISTINCT"])
                && ["UNION", "INTERSECT", "EXCEPT"]
                    .iter()
                    .any(|w| before.1.eq_ignore_ascii_case(w)));
        // `{{ ctes(...) }}, last AS (SELECT ...)` opens a WITH list, and the
        // macro may write the comma as well.
        if starts_statement && after == "," {
            return self.write_text(tag, "WITH x AS (VALUES (1))");
        }
        if starts_statement && self.is_followed_by_as(tag.end) {
            return self.write_text(tag, "WITH x AS (VALUES (1)),");
        }
        if before.0.eq_ignore_ascii_case("WITH") {
            let has_comma = after == ",";
            let table = "x AS (VALUES (1)),";
            return self.write_text(tag, &table[..table.len() - usize::from(has_comma)]);
        }
        // `WITH a AS (...) {{ report(...) }}` has its main query in the macro.
        if ends_here && matches!(before.0, ")" | ",") && self.lacks_main_query(tag.start) {
            let last_table = "x AS (VALUES (1)) VALUES (1)";
            return self.write_text(tag, if before.0 == "," { last_table } else { QUERY });
        }

        let precedes_statement = STATEMENT_START
            .iter()
            .any(|w| after.eq_ignore_ascii_case(w));

        if follows_set_operator || ((starts_statement || holds_query) && ends_here) {
            self.write_text(tag, QUERY);
        } else if starts_statement || ((holds_query || before.0 == ")") && precedes_statement) {
            self.blank(tag.start, tag.end);
        } else {
            let ends_operand = before
                .0
                .ends_with(|c: char| is_word(c) || ")]'\"`".contains(c));
            if ends_operand && !is_after(BEFORE_OPERAND) {
                self.blank(tag.start, tag.end);
            } else {
                self.write_name(tag);
            }
        }
    }

    /// Write the tag as one name made of its own letters, so that equal tags
    /// get equal names and a message can still be understood. A name can't hold
    /// a line break, so a longer tag uses its longest line.
    fn write_name(&mut self, tag: &Tag) {
        let text = tag.text(self.source);
        let mut line_start = tag.start;
        let mut longest = (tag.start, tag.start);
        for line in text.split_inclusive('\n') {
            let line_end = line_start + line.trim_end_matches(['\n', '\r']).len();
            if line_end - line_start > longest.1 - longest.0 {
                longest = (line_start, line_end);
            }
            line_start += line.len();
        }
        let (start, end) = longest;
        let mut name: Vec<u8> = self.source.as_bytes()[start..end]
            .iter()
            .map(|&b| if is_word_byte(b) { b } else { b'_' })
            .collect();
        // Not every dialect lets a name start with an underscore or a digit.
        if let Some(first) = name.first_mut() {
            *first = b'j';
        }
        self.blank(tag.start, tag.end);
        self.out[start..end].copy_from_slice(&name);
        let words: Vec<&str> = text.split_whitespace().collect();
        self.names
            .push((String::from_utf8_lossy(&name).into_owned(), words.join(" ")));
    }

    /// Write fixed SQL over a tag, on its first line with room for it.
    fn write_text(&mut self, tag: &Tag, sql: &str) {
        self.blank(tag.start, tag.end);
        let mut line_start = tag.start;
        for line in tag.text(self.source).split_inclusive('\n') {
            if line.trim_end_matches(['\n', '\r']).len() >= sql.len() {
                self.out[line_start..line_start + sql.len()].copy_from_slice(sql.as_bytes());
                return;
            }
            line_start += line.len();
        }
    }

    /// True for `name AS (` after `offset`.
    fn is_followed_by_as(&self, offset: usize) -> bool {
        let rest = strip_comments(&self.source[offset..]);
        let name_end = rest.find(|c| !is_word(c)).unwrap_or(rest.len());
        let mut words = rest[name_end..].split_whitespace();
        name_end > 0 && words.next().is_some_and(|w| w.eq_ignore_ascii_case("AS"))
    }

    /// True if the statement before `offset` is a WITH list that still needs
    /// its query, so that a tag there has to be it.
    fn lacks_main_query(&self, offset: usize) -> bool {
        let text = std::str::from_utf8(&self.out[..offset]).unwrap_or("");
        let skip = SkipMap::build(text, None);
        let tokens = crate::scan::tokenize(text, &skip);
        let start = tokens
            .iter()
            .rposition(|t| t.depth == 0 && t.is_symbol(text, ';'))
            .map_or(0, |i| i + 1);
        let statement = &tokens[start..];
        let is_outermost = statement.last().is_some_and(|t| t.depth == 0);
        is_outermost
            && statement[0].is_word(text, "WITH")
            && !statement
                .iter()
                .any(|t| t.depth == 0 && (t.is_word(text, "SELECT") || t.is_word(text, "VALUES")))
    }

    /// The last token before `offset` and the one before that. Text replaced so
    /// far counts as what replaced it.
    fn previous(&self, offset: usize) -> (&str, &str) {
        let text = std::str::from_utf8(&self.out[..offset]).unwrap_or("");
        let (last, start) = last_token(text);
        (last, last_token(&text[..start]).0)
    }

    /// The next token after `offset`, looking through the tags that follow.
    fn next(&self, mut offset: usize, later: &[Tag]) -> &str {
        let mut later = later.iter();
        loop {
            let rest = &self.source[offset..];
            offset += rest.len() - rest.trim_start().len();
            match later.clone().next() {
                Some(tag) if tag.start == offset => {
                    if tag.text(self.source).starts_with("{{") {
                        return "{{";
                    }
                    offset = tag.end;
                    later.next();
                }
                _ => break,
            }
        }
        let rest = strip_comments(&self.source[offset..]);
        let end = rest
            .char_indices()
            .find(|(_, c)| !is_word(*c))
            .map_or(rest.len(), |(i, c)| if i == 0 { c.len_utf8() } else { i });
        &rest[..end]
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// The first word of a `{% ... %}` tag and what follows it.
fn statement(tag: &str) -> Option<(&str, &str)> {
    let inner = tag.strip_prefix("{%")?.strip_suffix("%}")?;
    let inner = inner.trim_start_matches(['-', '+']).trim_start();
    let end = inner.find(|c| !is_word(c)).unwrap_or(inner.len());
    Some(inner.split_at(end))
}

/// Skip whitespace and comments at the start of `text`.
fn strip_comments(mut text: &str) -> &str {
    loop {
        text = text.trim_start();
        let end = if text.starts_with("--") {
            text.find('\n')
        } else if text.starts_with("/*") {
            text.find("*/").map(|i| i + 2)
        } else {
            return text;
        };
        text = end.map_or("", |end| &text[end..]);
    }
}

/// The last token of `text` and where it starts, passing over comments.
fn last_token(text: &str) -> (&str, usize) {
    let mut end = text.trim_end().len();
    loop {
        let line_start = text[..end].rfind('\n').map_or(0, |i| i + 1);
        let line = &text[line_start..end];
        if let Some(comment) = line.find("--") {
            end = line_start + comment;
        } else if line.ends_with("*/") {
            end = text[..end].rfind("/*").unwrap_or(0);
        } else {
            break;
        }
        end = text[..end].trim_end().len();
    }
    let text = &text[..end];
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| is_word(*c))
        .last()
        .map(|(i, _)| i)
        .or_else(|| text.char_indices().next_back().map(|(i, _)| i))
        .unwrap_or(0);
    (&text[start..], start)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sql(source: &str) -> String {
        let masked = to_sql(source, &SkipMap::build(source, None))
            .expect("has tags")
            .sql;
        assert_eq!(masked.len(), source.len(), "offsets moved in {source:?}");
        assert_eq!(
            masked.match_indices('\n').collect::<Vec<_>>(),
            source.match_indices('\n').collect::<Vec<_>>(),
            "lines moved in {source:?}"
        );
        // Spaces only matter between words here.
        masked.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    #[test]
    fn plain_sql_has_nothing_to_replace() {
        assert!(to_sql("SELECT 1", &SkipMap::build("SELECT 1", None)).is_none());
    }

    #[test]
    fn a_reference_becomes_a_name() {
        assert_eq!(
            sql("SELECT a FROM {{ ref('orders') }} o"),
            "SELECT a FROM j__ref__orders_____ o"
        );
    }

    #[test]
    fn a_tag_can_be_part_of_a_name() {
        assert_eq!(
            sql("SELECT a_{{x}}_b FROM {{s}}.t"),
            "SELECT a_j_x___b FROM j_s__.t"
        );
        assert_eq!(sql("SELECT a FROM t_{{ y }}"), "SELECT a FROM t_j__y___");
    }

    #[test]
    fn config_before_the_query_is_dropped() {
        assert_eq!(
            sql("{{ config(a='b') }}\n\nWITH x AS (SELECT 1)"),
            "WITH x AS (SELECT 1)"
        );
        assert_eq!(
            sql("{{ config(a=1) }}\n-- note\nSELECT 1"),
            "-- note SELECT 1"
        );
    }

    #[test]
    fn a_tag_that_is_a_whole_query() {
        assert_eq!(sql("{{ dbt_utils.date_spine(1) }}"), "VALUES (1)");
        assert_eq!(
            sql("WITH d AS ({{ spine(1) }}) SELECT 1"),
            "WITH d AS (VALUES (1) ) SELECT 1"
        );
        assert_eq!(
            sql("SELECT 1 UNION ALL {{ other() }}"),
            "SELECT 1 UNION ALL VALUES (1)"
        );
        assert_eq!(
            sql("WITH d AS (\n{{\n  spine(1)\n}}\n) SELECT 1"),
            "WITH d AS ( VALUES (1) ) SELECT 1"
        );
    }

    #[test]
    fn a_macro_can_write_part_of_the_with_list() {
        assert_eq!(
            sql("{{ simple_cte([('a', 'b')]) }}, c AS (SELECT 1) SELECT 2"),
            "WITH x AS (VALUES (1)) , c AS (SELECT 1) SELECT 2"
        );
        assert_eq!(
            sql("{{ simple_cte([('a', 'b')]) }}\nc AS (SELECT 1) SELECT 2"),
            "WITH x AS (VALUES (1)), c AS (SELECT 1) SELECT 2"
        );
        assert_eq!(
            sql("WITH {{ simple_cte('a', 'b') }}, c AS (SELECT 1) SELECT 2"),
            "WITH x AS (VALUES (1)) , c AS (SELECT 1) SELECT 2"
        );
        assert_eq!(
            sql("WITH c AS (SELECT 1), {{ finish('some long argument') }}"),
            "WITH c AS (SELECT 1), x AS (VALUES (1)) VALUES (1)"
        );
        assert_eq!(
            sql("WITH c AS (SELECT 1)\n{{ dbt_audit(cte_ref='c') }}\n"),
            "WITH c AS (SELECT 1) VALUES (1)"
        );
    }

    #[test]
    fn an_extra_clause_is_dropped() {
        assert_eq!(sql("SELECT a FROM t {{ group_by(2) }}"), "SELECT a FROM t");
        assert_eq!(
            sql("SELECT a FROM f(1) {{ x }} ORDER BY 1"),
            "SELECT a FROM f(1) ORDER BY 1"
        );
        assert_eq!(
            sql("WITH c AS (SELECT a FROM f(1) {{ dbt_utils.group_by(2) }}) SELECT 1"),
            "WITH c AS (SELECT a FROM f(1) ) SELECT 1"
        );
    }

    #[test]
    fn a_tag_as_an_operand_stays() {
        assert_eq!(
            sql("SELECT a WHERE b > {{ x }} AND {{ y }}"),
            "SELECT a WHERE b > j__x___ AND j__y___"
        );
        assert_eq!(
            sql("SELECT f({{ x }}, {{ y }})"),
            "SELECT f(j__x___, j__y___)"
        );
    }

    #[test]
    fn only_the_first_branch_is_kept() {
        assert_eq!(
            sql("{% if a %}SELECT 1{% elif b %}SELECT 2{% else %}SELECT 3{% endif %}"),
            "SELECT 1"
        );
        assert_eq!(
            sql("SELECT 1 {% if a %}{% if b %}x{% else %}y{% endif %}{% else %}z{% endif %}"),
            "SELECT 1 x"
        );
        assert_eq!(
            sql("SELECT 1 {% if inc() %}WHERE a{% endif %}"),
            "SELECT 1 WHERE a"
        );
    }

    #[test]
    fn a_loop_runs_once_without_its_separator() {
        assert_eq!(
            sql("SELECT {% for c in cs %}{{ c }}{% if not loop.last %},{% endif %}{% endfor %} FROM t"),
            "SELECT j__c___ FROM t"
        );
    }

    #[test]
    fn a_block_set_is_not_sql() {
        assert_eq!(sql("{% set q %}SELECT 2{% endset %}SELECT 1"), "SELECT 1");
        assert_eq!(sql("{% set q = 1 %}SELECT 1"), "SELECT 1");
    }

    #[test]
    fn a_tag_inside_a_string_loses_its_quotes() {
        assert_eq!(
            sql("SELECT '{{ var('d') }}' AS x"),
            "SELECT 'j__var__d_____' AS x"
        );
    }

    #[test]
    fn a_tag_over_several_lines_uses_the_longest() {
        assert_eq!(
            sql("SELECT {{\n  pivot(a)\n}} FROM t"),
            "SELECT j_pivot_a_ FROM t"
        );
    }

    #[test]
    fn messages_show_the_tag() {
        let source = "SELECT a FROM {{ ref('orders') }}, x_{{\n b }}";
        let parsed = to_sql(source, &SkipMap::build(source, None)).unwrap();
        assert_eq!(
            parsed.restore_tags("Table 'j__ref__orders_____' is unused"),
            "Table '{{ ref('orders') }}' is unused"
        );
        assert_eq!(
            parsed.restore_tags("Column 'x_jb___'"),
            "Column 'x_{{ b }}'"
        );
        assert_eq!(parsed.restore_tags("no names"), "no names");
    }

    #[test]
    fn unbalanced_blocks_do_not_panic() {
        for source in [
            "{% endif %}SELECT 1",
            "{% if a %}SELECT 1",
            "{% else %}",
            "é{{ é }}é",
            "{{}}",
        ] {
            sql(source);
        }
    }
}
