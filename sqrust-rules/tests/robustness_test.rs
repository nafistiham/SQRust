//! Checks that hold for every rule, run over the whole rule list.
//!
//! One panic ends the run for every file, so a single odd character in one
//! model used to hide the results for a whole project.

use sqrust_core::FileContext;
use sqrust_rules::rules;
use std::collections::BTreeMap;
use std::panic::{catch_unwind, AssertUnwindSafe};

const DIALECTS: &[Option<&str>] = &[None, Some("bigquery"), Some("mysql"), Some("postgres")];

/// Words that trip byte arithmetic: they change length when uppercased (`ß`,
/// `ı`, `ŉ`), take two to four bytes, or hold a keyword next to a wide one.
const WORDS: &[&str] = &["café", "ßas", "ıfrom", "ŉ", "数量", "Μαΐου", "🙂and"];

/// `@` stands for one of the words above.
const TEMPLATES: &[&str] = &[
    "SELECT @ FROM t",
    "SELECT '@', \"@\", a.@ AS @ FROM @ AS a WHERE a.@ = '@' GROUP BY @ ORDER BY @ LIMIT 1;\n",
    "SELECT '@' AS x, CASE WHEN \"@\" THEN 1 WHEN @ IS NULL THEN NULL END FROM t -- @\n",
    "SELECT @, COUNT(*) FROM @ GROUP BY 1, 2 HAVING COUNT(@) > 1 AND @ LIKE '%@%'",
    "WITH @ AS (SELECT '@', o.* FROM @ o), b AS (SELECT \"@\" FROM @) SELECT * FROM b JOIN @ USING (@)",
    "SELECT '@' FROM t WHERE ROW_NUMBER() OVER (PARTITION BY @ ORDER BY @) = 1 AND NOT (@ IS NULL)",
    "SELECT a FROM t LEFT JOIN @ ON t.@ = @.id WHERE @ IN (1, NULL) OR @ BETWEEN 1 AND 2",
    "INSERT INTO @ (@, b) VALUES ('@', 1), (@, 2) ON CONFLICT DO NOTHING",
    "UPDATE @ SET @ = NULL, b = '@' WHERE @ <> 1; DELETE FROM @;",
    "CREATE TABLE @ (@ INT NOT NULL, b VARCHAR(10) DEFAULT '@', PRIMARY KEY (@))",
    "ALTER TABLE @ ADD COLUMN @ INT; DROP TABLE @; TRUNCATE TABLE @; GRANT ALL ON @ TO @",
    "SELECT 1 UNION SELECT @ UNION ALL SELECT '@' EXCEPT SELECT @ -- @",
    "/* @ */ SELECT {{ ref('@') }}.@ {# @ #} FROM @ {% if @ %} WHERE @ {% endif %}",
    "SELECT\n\t@ ,b\r\nFROM @  \r\n\r\n\r\nWHERE @=1\nAND @!=2\n",
    "SELECT @ + 1, @||'@', @ % 2, -@, @::int, CAST(@ AS CHAR), COALESCE(@, NULL) FROM @",
    "SELECT * FROM (SELECT * FROM @ ORDER BY @) x, LATERAL (SELECT @) y WHERE EXISTS (SELECT @)",
    "@",
    "@ SELECT",
    "'@",
    "/* @",
    "{{ @",
];

/// Each template with each word, plus every prefix of a few of them, which
/// gives unterminated strings, half-written clauses and lone operators.
fn samples() -> Vec<String> {
    let mut samples = Vec::new();
    for template in TEMPLATES {
        for word in WORDS {
            samples.push(template.replace('@', word));
        }
    }
    for template in &TEMPLATES[1..5] {
        let text = template.replace('@', "é");
        samples.extend(text.char_indices().map(|(i, _)| text[..i].to_string()));
    }
    samples
}

#[test]
fn no_rule_panics_on_unusual_text() {
    let rules = rules();
    let mut failures: BTreeMap<&str, String> = BTreeMap::new();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    for sql in samples() {
        for dialect in DIALECTS {
            let ctx = FileContext::from_source_with_dialect(&sql, "test.sql", *dialect);
            for rule in &rules {
                let run = AssertUnwindSafe(|| {
                    rule.check(&ctx);
                    rule.fix(&ctx);
                });
                if catch_unwind(run).is_err() {
                    failures.entry(rule.name()).or_insert_with(|| sql.clone());
                }
            }
        }
    }
    std::panic::set_hook(hook);
    assert!(
        failures.is_empty(),
        "{} rules panic: {failures:#?}",
        failures.len()
    );
}

#[test]
fn every_position_is_inside_the_file() {
    let rules = rules();
    let mut failures: BTreeMap<&str, String> = BTreeMap::new();
    for sql in samples() {
        let ctx = FileContext::from_source(&sql, "test.sql");
        let lines: Vec<&str> = sql.split('\n').collect();
        for rule in &rules {
            let Ok(found) = catch_unwind(AssertUnwindSafe(|| rule.check(&ctx))) else {
                continue; // Reported by the test above.
            };
            for d in found {
                let in_file = d.line >= 1
                    && d.line <= lines.len()
                    && d.col >= 1
                    && d.col <= lines[d.line - 1].chars().count() + 1;
                if !in_file {
                    failures
                        .entry(rule.name())
                        .or_insert_with(|| format!("{}:{} in {sql:?}", d.line, d.col));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} rules: {failures:#?}",
        failures.len()
    );
}
