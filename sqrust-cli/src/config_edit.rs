//! `sqrust rules --enable` and `--disable`, which edit `sqrust.toml` in place.

use sqrust_core::{config::is_name_of, Rule};
use std::path::{Path, PathBuf};
use toml_edit::{Array, DocumentMut, Item, Table, Value};

/// Turn a rule on or off in the nearest `sqrust.toml`, creating one if there is
/// none. Returns what to tell the user.
///
/// A rule is listed only where it differs from its default: a rule that is on
/// by default goes into `disable`, one that is off goes into `enable`.
pub fn set_rule(rule: &dyn Rule, on: bool) -> Result<String, String> {
    let path = find_or_default_config_path();
    let raw = if path.exists() {
        std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {}", path.display(), e))?
    } else {
        String::new()
    };

    // toml_edit preserves comments, key order and formatting on round-trip.
    // Re-serialising a plain `toml::Value` would silently delete every comment
    // in the user's config and reorder their sections.
    let mut doc: DocumentMut = raw
        .parse()
        .map_err(|e| format!("cannot parse {}: {}", path.display(), e))?;

    let (listed_in, other) = if on {
        ("enable", "disable")
    } else {
        ("disable", "enable")
    };
    let needs_listing = on != rule.enabled_by_default();
    let mut changed = edit_list(&mut doc, &path, other, rule, false)?;
    if needs_listing {
        changed |= edit_list(&mut doc, &path, listed_in, rule, true)?;
    }

    let state = if on { "enabled" } else { "disabled" };
    // Don't rewrite the file — or claim we did — when nothing changed.
    if !changed {
        return Ok(format!("{} is already {}.", rule.name(), state));
    }
    std::fs::write(&path, doc.to_string())
        .map_err(|e| format!("cannot write {}: {}", path.display(), e))?;
    let action = if on { "Enabled" } else { "Disabled" };
    Ok(format!(
        "{action}: {}\nUpdated: {}",
        rule.name(),
        path.display()
    ))
}

/// Add `rule` to the array `[rules] key`, or remove it. Returns whether that
/// changed anything.
fn edit_list(
    doc: &mut DocumentMut,
    path: &Path,
    key: &str,
    rule: &dyn Rule,
    add: bool,
) -> Result<bool, String> {
    // Every step must handle a config whose keys hold the wrong TOML type —
    // unwrapping here would turn a typo in sqrust.toml into a panic.
    if doc.get("rules").is_none() {
        if !add {
            return Ok(false);
        }
        doc["rules"] = Item::Table(Table::new());
    }
    let type_name = doc["rules"].type_name();
    let table = doc["rules"].as_table_like_mut().ok_or_else(|| {
        format!(
            "`rules` in {} must be a table, found {type_name}",
            path.display()
        )
    })?;

    if table.get(key).is_none() {
        if !add {
            return Ok(false);
        }
        table.insert(key, Item::Value(Value::Array(Array::new())));
    }
    let item = table.get_mut(key).expect("just inserted");
    let type_name = item.type_name();
    let list = item.as_array_mut().ok_or_else(|| {
        format!(
            "`rules.{key}` in {} must be an array, found {type_name}",
            path.display()
        )
    })?;

    let is_rule = |v: &Value| v.as_str().is_some_and(|name| is_name_of(name, rule));
    let is_listed = list.iter().any(is_rule);
    if is_listed == add {
        return Ok(false);
    }
    if !add {
        list.retain(|v| !is_rule(v));
        return Ok(true);
    }
    // Keep an already-multi-line array multi-line instead of appending onto the
    // last entry's line.
    let is_multiline = list.to_string().contains('\n');
    list.push(rule.name());
    if is_multiline {
        if let Some(v) = list.iter_mut().last() {
            v.decor_mut().set_prefix("\n    ");
        }
        list.set_trailing_comma(true);
        list.set_trailing("\n");
    }
    Ok(true)
}

/// Locate sqrust.toml by walking up from cwd, or return a path in cwd to create.
fn find_or_default_config_path() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    cwd.ancestors()
        .map(|dir| dir.join("sqrust.toml"))
        .find(|candidate| candidate.exists())
        .unwrap_or_else(|| cwd.join("sqrust.toml"))
}
