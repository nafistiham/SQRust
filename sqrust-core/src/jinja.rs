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

use crate::scan::{is_word_byte, line_spans, tokenize, SkipMap, Tag, Token, TokenKind};
use std::collections::HashMap;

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

/// Stand-ins for a tag that is a whole query, which say nothing about columns.
/// The shorter one is for a tag with a very short name.
const QUERIES: &[&str] = &["VALUES (1)", "SELECT 1"];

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
        tokens: tokenize(source, skip),
        out: source.as_bytes().to_vec(),
        names: HashMap::new(),
    };
    mask.blank_inactive_branches(skip.tags());
    for tag in skip.tags() {
        if mask.is_blank(tag.start, tag.end) {
            continue;
        }
        if tag.in_string {
            mask.write_name(tag);
        } else if tag.text(source).starts_with("{{") {
            mask.replace_expression(tag);
        } else {
            mask.blank(tag.start, tag.end);
        }
    }

    let mut names: Vec<_> = mask.names.into_iter().collect();
    // A name can start with another one, so the longest has to match first.
    names.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.cmp(b)));
    Some(Parsed {
        sql: String::from_utf8(mask.out).expect("tags are replaced whole, by ASCII"),
        names,
    })
}

struct Mask<'a> {
    source: &'a str,
    /// The tokens of `source`. Those that are blank in `out` are gone.
    tokens: Vec<Token>,
    out: Vec<u8>,
    /// Which tag each name stands for.
    names: HashMap<String, String>,
}

/// An `if` or another block that is still open.
struct Block<'a> {
    name: &'a str,
    /// Where text to remove starts, if the current branch is not kept.
    hidden_from: Option<usize>,
    /// True once a branch has been kept.
    has_kept: bool,
}

impl Mask<'_> {
    fn blank(&mut self, start: usize, end: usize) {
        for b in &mut self.out[start..end] {
            if !matches!(*b, b'\n' | b'\r') {
                *b = b' ';
            }
        }
    }

    fn is_blank(&self, start: usize, end: usize) -> bool {
        self.out[start..end].iter().all(u8::is_ascii_whitespace)
    }

    /// Keep one version of the SQL: one branch of each `if`, and the body of a
    /// `for` once, so that `loop.first` and `loop.last` are both true. The value
    /// of `{% set x %}...{% endset %}` never reaches the query.
    fn blank_inactive_branches(&mut self, tags: &[Tag]) {
        let mut open: Vec<Block> = Vec::new();
        for tag in tags.iter().filter(|tag| !tag.in_string) {
            let Some((name, rest)) = statement(tag.text(self.source)) else {
                continue;
            };
            match name {
                "if" => {
                    let is_about_loop = rest.contains("loop.last") || rest.contains("loop.first");
                    let is_false = is_about_loop && rest.split_whitespace().any(|w| w == "not");
                    open.push(Block {
                        name,
                        hidden_from: is_false.then_some(tag.end),
                        has_kept: !is_false,
                    });
                }
                "elif" | "else" => {
                    let Some(block) = open.last_mut() else {
                        continue;
                    };
                    if block.has_kept {
                        block.hidden_from.get_or_insert(tag.start);
                    } else {
                        block.has_kept = true;
                        if let Some(from) = block.hidden_from.take() {
                            self.blank(from, tag.start);
                        }
                    }
                }
                "for" => open.push(Block {
                    name,
                    hidden_from: None,
                    has_kept: true,
                }),
                "set" if !rest.contains('=') => open.push(Block {
                    name,
                    hidden_from: Some(tag.end),
                    has_kept: true,
                }),
                "endif" | "endfor" | "endset" => {
                    if open.last().is_some_and(|block| name[3..] == *block.name) {
                        if let Some(from) = open.pop().and_then(|block| block.hidden_from) {
                            self.blank(from, tag.start);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    /// `{{ ... }}` becomes a name, a stand-in query, part of a WITH list, or
    /// nothing, depending on what is around it.
    fn replace_expression(&mut self, tag: &Tag) {
        // `prefix_{{ x }}`, `{{ x }}_suffix` and `{{ db }}.t` are parts of a name.
        let touches_name = |i: Option<usize>| {
            i.and_then(|i| self.out.get(i))
                .is_some_and(|&b| is_word_byte(b) || b == b'.')
        };
        if touches_name(tag.start.checked_sub(1)) || touches_name(Some(tag.end)) {
            return self.write_name(tag);
        }

        let index = self.tokens.partition_point(|t| t.start < tag.start);
        let before = self.previous(index);
        let after = self.next(index + 1);
        let is_before =
            |word: &str| before.is_some_and(|i| self.text(i).eq_ignore_ascii_case(word));
        let is_after = |word: &str| after.is_some_and(|i| self.text(i).eq_ignore_ascii_case(word));

        let starts_statement = before.is_none() || is_before(";");
        let ends_here = after.is_none() || is_after(";") || is_after(")");
        let precedes_statement = STATEMENT_START.iter().any(|word| is_after(word));
        let precedes_table = after
            .and_then(|name| self.next(name + 1))
            .is_some_and(|i| self.text(i).eq_ignore_ascii_case("AS"));
        let is_word_before = |words: &[&str]| words.iter().any(|word| is_before(word));

        // A macro can write tables of a WITH list: `{{ ctes(...) }}, last AS (`.
        // It may or may not write the comma after them as well.
        let is_whole_start = starts_statement && (is_after(",") || precedes_table);
        if is_whole_start || self.is_in_with_list(index, before) {
            let precedes_comma = is_after(",");
            let leaves_gap = is_word_before(&["WITH", "RECURSIVE", ","]);
            if is_whole_start {
                self.write_text(tag, &["WITH"]);
            } else {
                self.blank(tag.start, tag.end);
            }
            if precedes_comma {
                self.blank_token(after);
            } else if ends_here || precedes_statement {
                // What is left has no table after `WITH` or after a comma.
                if leaves_gap {
                    self.blank_token(before);
                }
                if ends_here {
                    self.write_text(tag, QUERIES);
                }
            }
            return;
        }

        let holds_query = is_before("(")
            && before
                .and_then(|bracket| self.previous(bracket))
                .is_some_and(|i| self.text(i).eq_ignore_ascii_case("AS"));
        let is_set_operator = |i: usize| {
            ["UNION", "INTERSECT", "EXCEPT", "MINUS"]
                .iter()
                .any(|word| self.text(i).eq_ignore_ascii_case(word))
        };
        let follows_set_operator = before.is_some_and(is_set_operator)
            || (is_word_before(&["ALL", "DISTINCT"])
                && before
                    .and_then(|i| self.previous(i))
                    .is_some_and(is_set_operator));

        if follows_set_operator || ((starts_statement || holds_query) && ends_here) {
            self.write_text(tag, QUERIES);
        } else if starts_statement || ((holds_query || is_before(")")) && precedes_statement) {
            self.blank(tag.start, tag.end);
        } else {
            let ends_operand = before.is_some_and(|i| {
                self.tokens[i].kind != TokenKind::Symbol || is_word_before(&[")", "]"])
            });
            if ends_operand && !is_word_before(BEFORE_OPERAND) {
                self.blank(tag.start, tag.end);
            } else {
                self.write_name(tag);
            }
        }
    }

    /// True if the tag at token `index` stands where the WITH list of the
    /// outermost query can go on, and the query itself has not come yet.
    fn is_in_with_list(&self, index: usize, before: Option<usize>) -> bool {
        let is_outermost = self.tokens.get(index).is_some_and(|t| t.depth == 0);
        let can_go_on = before.is_some_and(|i| {
            ["WITH", "RECURSIVE", ",", ")"]
                .iter()
                .any(|word| self.text(i).eq_ignore_ascii_case(word))
        });
        if !is_outermost || !can_go_on {
            return false;
        }
        let start = (0..index)
            .rev()
            .find(|&i| self.tokens[i].depth == 0 && self.text(i) == ";")
            .map_or(0, |i| i + 1);
        let is_word = |i: usize, word: &str| self.text(i).eq_ignore_ascii_case(word);
        self.next(start)
            .is_some_and(|i| i < index && is_word(i, "WITH"))
            && !(start..index).any(|i| {
                self.tokens[i].depth == 0
                    && ["SELECT", "VALUES", "INSERT", "UPDATE", "DELETE", "MERGE"]
                        .iter()
                        .any(|word| is_word(i, word))
            })
    }

    /// The last token before `index` that is still there.
    fn previous(&self, index: usize) -> Option<usize> {
        (0..index).rev().find(|&i| self.is_there(i))
    }

    /// The first token from `index` on that is still there.
    fn next(&self, index: usize) -> Option<usize> {
        (index..self.tokens.len()).find(|&i| self.is_there(i))
    }

    fn is_there(&self, i: usize) -> bool {
        !self.is_blank(self.tokens[i].start, self.tokens[i].end)
    }

    /// What a token has become, so a name for a tag that was replaced.
    fn text(&self, i: usize) -> &str {
        let token = &self.tokens[i];
        std::str::from_utf8(&self.out[token.start..token.end])
            .unwrap_or("")
            .trim()
    }

    fn blank_token(&mut self, index: Option<usize>) {
        if let Some(i) = index {
            self.blank(self.tokens[i].start, self.tokens[i].end);
        }
    }

    /// Write the tag as one name made of its own letters, so that equal tags
    /// get equal names and a message can still be understood. A name can't hold
    /// a line break, so a longer tag uses its longest line.
    fn write_name(&mut self, tag: &Tag) {
        let text = tag.text(self.source);
        let (offset, line) = lines(text)
            .max_by_key(|(offset, line)| (line.len(), std::cmp::Reverse(*offset)))
            .unwrap_or((0, text));
        let mut name: String = line
            .bytes()
            .map(|b| if is_word_byte(b) { char::from(b) } else { '_' })
            .collect();
        // Not every dialect lets a name start with an underscore or a digit.
        if !name.is_empty() {
            name.replace_range(..1, "j");
        }

        // `{{ a + b }}` and `{{ a - b }}` have the same letters. Number them.
        let tag_text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        let letters = name.clone();
        let mut number = 1;
        while self
            .names
            .get(&name)
            .is_some_and(|other| *other != tag_text)
        {
            number += 1;
            let digits = number.to_string();
            if digits.len() >= letters.len() {
                break;
            }
            name = format!("{}{digits}", &letters[..letters.len() - digits.len()]);
        }

        self.blank(tag.start, tag.end);
        let start = tag.start + offset;
        self.out[start..start + name.len()].copy_from_slice(name.as_bytes());
        self.names.insert(name, tag_text);
    }

    /// Write the first of `options` that fits on a line of the tag.
    fn write_text(&mut self, tag: &Tag, options: &[&str]) {
        self.blank(tag.start, tag.end);
        let place = options.iter().find_map(|sql| {
            lines(tag.text(self.source))
                .find(|(_, line)| line.len() >= sql.len())
                .map(|(offset, _)| (tag.start + offset, sql))
        });
        if let Some((start, sql)) = place {
            self.out[start..start + sql.len()].copy_from_slice(sql.as_bytes());
        }
    }
}

/// Each line of `text` without its line ending, and where it starts.
fn lines(text: &str) -> impl Iterator<Item = (usize, &str)> {
    line_spans(text).map(|line| (line.start, &text[line.start..line.end]))
}

/// The first word of a `{% ... %}` tag and what follows it.
fn statement(tag: &str) -> Option<(&str, &str)> {
    let inner = tag.strip_prefix("{%")?.strip_suffix("%}")?;
    let inner = inner.trim_start_matches(['-', '+']).trim_start();
    let end = inner
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(inner.len());
    Some(inner.split_at(end))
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
            "WITH c AS (SELECT 1) SELECT 2"
        );
        assert_eq!(
            sql("{{ simple_cte([('a', 'b')]) }}\nc AS (SELECT 1) SELECT 2"),
            "WITH c AS (SELECT 1) SELECT 2"
        );
        assert_eq!(
            sql("WITH {{ simple_cte('a', 'b') }}, c AS (SELECT 1) SELECT 2"),
            "WITH c AS (SELECT 1) SELECT 2"
        );
        assert_eq!(
            sql("WITH c AS (SELECT 1), {{ finish('some long argument') }}"),
            "WITH c AS (SELECT 1) VALUES (1)"
        );
        assert_eq!(
            sql("WITH c AS (SELECT 1)\n{{ dbt_audit(cte_ref='c') }}\n"),
            "WITH c AS (SELECT 1) VALUES (1)"
        );
    }

    #[test]
    fn a_macro_in_the_middle_of_the_with_list() {
        for (source, expected) in [
            (
                "WITH a AS (SELECT 1), {{ m() }}, b AS (SELECT 2) SELECT 3",
                "WITH a AS (SELECT 1), b AS (SELECT 2) SELECT 3",
            ),
            (
                "WITH a AS (SELECT 1), {{ m() }} SELECT 3",
                "WITH a AS (SELECT 1) SELECT 3",
            ),
            ("WITH {{ m() }} SELECT 3", "SELECT 3"),
            (
                "{{ m() }}, b AS (SELECT 1) SELECT 2",
                "WITH b AS (SELECT 1) SELECT 2",
            ),
            (
                "WITH a AS (SELECT 1), {{ m() }}",
                "WITH a AS (SELECT 1) SELECT 1",
            ),
        ] {
            assert_eq!(sql(source), expected, "{source}");
        }
    }

    #[test]
    fn a_short_tag_can_be_a_query() {
        assert_eq!(
            sql("WITH d AS ({{ q() }}) SELECT 1"),
            "WITH d AS (SELECT 1 ) SELECT 1"
        );
    }

    #[test]
    fn a_removed_branch_does_not_count_as_what_follows() {
        assert_eq!(
            sql("WITH d AS ({% if x %}{{ spine(1) }}{% else %}SELECT 1{% endif %}) SELECT 2"),
            "WITH d AS ( VALUES (1) ) SELECT 2"
        );
    }

    #[test]
    fn dashes_in_a_string_are_no_comment() {
        assert_eq!(
            sql("SELECT '--' || {{ x }} FROM t"),
            "SELECT '--' || j__x___ FROM t"
        );
        assert_eq!(
            sql("SELECT 'a--b', {{ x }} FROM t"),
            "SELECT 'a--b', j__x___ FROM t"
        );
    }

    #[test]
    fn different_tags_with_the_same_letters_get_different_names() {
        assert_eq!(
            sql("SELECT {{ a + b }}, {{ a - b }}, {{ a + b }}"),
            "SELECT j__a___b___, j__a___b__2, j__a___b___"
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
    fn a_loop_that_runs_once_is_at_its_first_and_last_item() {
        for (source, expected) in [
            (
                "{% if loop.first %}WHERE{% else %}AND{% endif %} a",
                "WHERE a",
            ),
            ("{% if not loop.last %}a,{% else %}b{% endif %} c", "b c"),
            (
                "{% if not loop.first %}a{% elif x %}b{% else %}c{% endif %} d",
                "b d",
            ),
        ] {
            assert_eq!(sql(source), expected, "{source}");
        }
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
