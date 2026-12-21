//! Keeps `docs/rules.md` in step with the rules.

use sqrust_rules::rules;
use std::collections::BTreeMap;

/// The catalog, or `None` in the published crate, which doesn't include it.
fn catalog() -> Option<String> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/rules.md");
    std::fs::read_to_string(path).ok()
}

#[test]
fn every_rule_is_documented_with_its_default() {
    let Some(catalog) = catalog() else { return };
    let mut problems = Vec::new();
    for rule in rules() {
        let start = format!("| `{}` |", rule.name());
        let rows: Vec<&str> = catalog.lines().filter(|l| l.starts_with(&start)).collect();
        match rows[..] {
            [row] if row.contains("*(off by default)*") == rule.enabled_by_default() => {
                problems.push(format!("{}: wrong default", rule.name()));
            }
            [_] => {}
            _ => problems.push(format!("{}: {} rows", rule.name(), rows.len())),
        }
    }
    assert!(problems.is_empty(), "fix docs/rules.md: {problems:#?}");
}

#[test]
fn the_counts_are_right() {
    let Some(catalog) = catalog() else { return };
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let rules = rules();
    for rule in &rules {
        let category = rule.name().split('/').next().unwrap();
        *counts.entry(category).or_default() += 1;
    }
    for (category, count) in counts {
        let heading = format!("## {category} ({count} rules)");
        assert!(
            catalog.contains(&heading),
            "docs/rules.md needs '{heading}'"
        );
    }
    let total = format!("{} rules across", rules.len());
    assert!(catalog.contains(&total), "docs/rules.md needs '{total}'");
}
