//! What `fmt` promises for any input, checked on generated SQL.
//!
//! The example tests in `fmt_test.rs` once covered "never edit a string" with a
//! single one-line literal, while multi-line, dollar-quoted and
//! backslash-escaped strings were being changed. These tests put awkward text
//! in every position instead. The generator has a fixed seed, so a failure
//! repeats.

use assert_cmd::Command;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const FILES_PER_DIALECT: usize = 400;

/// xorshift64, which is enough to vary the inputs without a dependency.
struct Random(u64);

impl Random {
    fn next(&mut self) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 as usize
    }

    fn pick<'a>(&mut self, options: &[&'a str]) -> &'a str {
        options[self.next() % options.len()]
    }
}

/// Text that some rule would rewrite if it took it for code.
const BAIT: &[&str] = &[
    "a",
    " ",
    "  ",
    " ,",
    ",  ",
    "!=",
    "= NULL",
    "NOT (x IS NULL)",
    "(",
    " )",
    " ;",
    "null",
    "--x",
    "/* ",
    "*/",
    "a=b",
    ":=",
    "\n",
    "  \n",
    "\n\n\n\n",
    "\r\n",
    "é",
    "数",
    "# ",
    "{",
    "}",
];

/// A string literal the way `dialect` writes it, holding a few pieces of bait.
fn literal(random: &mut Random, dialect: &str) -> String {
    let count = 1 + random.next() % 6;
    let body: String = (0..count).map(|_| random.pick(BAIT)).collect();
    match (dialect, random.next() % 3) {
        ("postgres" | "snowflake", 0) => format!("$${body}$$"),
        ("postgres", 1) => format!("E'it\\'s {body}'"),
        ("mysql" | "snowflake", 1) => format!("'it\\'s {body}'"),
        ("bigquery", 0) => format!("'''it's {body}'''"),
        ("bigquery", 1) | ("mysql", 0) => format!("\"it's {body}\""),
        ("bigquery", _) => format!("'{}'", body.replace(['\n', '\r'], " ")),
        (_, 2) => format!("'it''s {body}'"),
        _ => format!("'{body}'"),
    }
}

/// A statement with plenty to fix around its literals, and the literals.
fn statement(random: &mut Random, dialect: &str) -> (String, Vec<String>) {
    let literals: Vec<String> = (0..3).map(|_| literal(random, dialect)).collect();
    let header = random.pick(&[
        "",
        "",
        "-- don't stop\n",
        "/* it's fine */\n",
        "{# don't stop #}\n",
        "{{ config(a='x  y',  b=\"z\") }}\n",
    ]);
    let comma = random.pick(&[",", " ,", ",  ", ",\n  ", "  \n, "]);
    let compare = random.pick(&["=", "!=", " = ", "  <>  "]);
    let null = random.pick(&["= NULL", "= null", "IS NULL", "!= NULL"]);
    let end = random.pick(&["", ";", " ;", "\n", "  \n\n\n", " ;\r\n\r\n", " -- it's\n"]);
    let sql = format!(
        "{header}SELECT {}{comma}null AS café{comma}{}\nFROM t WHERE a{compare}{} AND b {null}{end}",
        literals[0], literals[1], literals[2],
    );
    (sql, literals)
}

/// Runs `sqrust fmt` on a folder and returns what it wrote to stderr.
fn fmt(dir: &Path, dialect: &str) -> String {
    let output = Command::cargo_bin("sqrust")
        .unwrap()
        .args(["fmt", "--dialect", dialect])
        .arg(dir)
        .output()
        .unwrap();
    assert_ne!(output.status.code(), Some(101), "fmt panicked");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn contains_in_order(text: &str, parts: &[String]) -> bool {
    let mut from = 0;
    parts
        .iter()
        .all(|part| match text[from..].find(part.as_str()) {
            Some(at) => {
                from += at + part.len();
                true
            }
            None => false,
        })
}

fn check_dialect(dialect: &str) {
    let mut random = Random(0x5EED_0001);
    let dir = TempDir::new().unwrap();
    let cases: Vec<_> = (0..FILES_PER_DIALECT)
        .map(|i| {
            let (sql, literals) = statement(&mut random, dialect);
            let path = dir.path().join(format!("{i}.sql"));
            fs::write(&path, &sql).unwrap();
            (path, sql, literals)
        })
        .collect();

    let stderr = fmt(dir.path(), dialect);
    let mut formatted = 0;
    for (path, sql, literals) in &cases {
        let after = fs::read_to_string(path).unwrap();
        formatted += usize::from(after != *sql);
        assert!(
            contains_in_order(&after, literals),
            "{dialect}: a string changed\nbefore: {sql:?}\nafter:  {after:?}"
        );
        assert_eq!(
            after.matches("café").count(),
            1,
            "{dialect}: a character was corrupted\nbefore: {sql:?}\nafter:  {after:?}"
        );
    }
    // The guard in `fmt` is a second line of defence. If it had to step in,
    // some fix is wrong.
    assert!(!stderr.contains("inside a string"), "{dialect}: {stderr}");
    assert!(
        formatted > FILES_PER_DIALECT / 2,
        "{dialect}: only {formatted} files were formatted, so this proves little"
    );

    let once: Vec<String> = cases
        .iter()
        .map(|(path, ..)| fs::read_to_string(path).unwrap())
        .collect();
    fmt(dir.path(), dialect);
    for ((path, sql, _), once) in cases.iter().zip(once) {
        let twice = fs::read_to_string(path).unwrap();
        assert_eq!(once, twice, "{dialect}: a second run changed {sql:?}");
    }
}

#[test]
fn ansi() {
    check_dialect("ansi");
}

#[test]
fn postgres() {
    check_dialect("postgres");
}

#[test]
fn mysql() {
    check_dialect("mysql");
}

#[test]
fn bigquery() {
    check_dialect("bigquery");
}

#[test]
fn snowflake() {
    check_dialect("snowflake");
}
