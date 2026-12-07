//! Read and parse canonical task-JSON input from a file arg or stdin (`-`).
//! The input is the `{ "tasks": [...] }` envelope `mt ls --json` prints, or a
//! bare array an older export or a hand-written file may hold. The parser
//! ignores `applied` either way, and it ignores any other unknown top-level
//! key. An export from an older `mt` still imports: a schema-v1 record's
//! top-level `kind` moves under `extras.x-kind`, and its numeric `difficulty`
//! under `extras.x-difficulty`. The reader refuses a record that still carries
//! the removed core `assignee` or `priority`, and names the spelling that
//! replaces it.

use std::io::Read as _;

use std::path::Path;

use crate::diag::Result;
use mindtape::CanonicalTask;
use serde_json::Value;

use crate::diag::{Diag, Hint, Kind};

/// Read `source` to a string: `-` reads stdin, anything else is a file path.
///
/// # Errors
/// Returns an error if reading stdin or the file fails.
pub(super) fn read_source(source: &str) -> Result<String> {
    if source == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|err| Diag::failed("can't read stdin").io(&err))?;
        return Ok(buf);
    }
    std::fs::read_to_string(source).map_err(|err| Diag::cannot_read(Path::new(source), &err))
}

/// How `source` reads in a message: the file, or `stdin` for `-`.
fn place_of(source: &str) -> &Path {
    Path::new(if source == "-" { "stdin" } else { source })
}

/// Parse `raw`, the text read from `source`, into the canonical records it
/// holds. The input is the `{ "tasks": [...] }` envelope, or a bare JSON array
/// from an older export or a hand-written file.
///
/// # Errors
/// Returns an error if `raw` is not valid JSON, is neither an array nor an
/// object with a `tasks` array, or a record does not match the
/// [`CanonicalTask`] schema.
pub(super) fn parse_records(source: &str, raw: &str) -> Result<Vec<CanonicalTask>> {
    let place = place_of(source);
    let value: Value = serde_json::from_str(raw).map_err(|err| {
        let message = err.to_string();
        let reason = message
            .rsplit_once(" at line ")
            .map_or(message.as_str(), |(head, _)| head);
        Diag::verbatim(Kind::Failed, format!("not JSON: {reason}")).at(
            place,
            err.line(),
            Some(err.column()),
        )
    })?;
    extract_array(value)
        .map_err(|diag| diag.at_file(place))?
        .into_iter()
        .enumerate()
        .map(|(idx, item)| {
            refuse_removed_assignee(&item, idx).map_err(|diag| diag.at_file(place))?;
            refuse_removed_priority(&item, idx).map_err(|diag| diag.at_file(place))?;
            serde_json::from_value(migrate_legacy_difficulty(migrate_legacy_kind(item))).map_err(
                |err| {
                    Diag::verbatim(Kind::Failed, format!("record #{}: {err}", idx + 1))
                        .at_file(place)
                },
            )
        })
        .collect()
}

/// Refuse a canonical record that still carries the removed core `assignee`
/// key, naming the declared field that replaces it.
///
/// # Errors
/// A usage error for the first record that names `assignee`.
fn refuse_removed_assignee(item: &Value, idx: usize) -> Result<(), Diag> {
    if item.get("assignee").is_none() {
        return Ok(());
    }
    Err(Diag::usage("record names a removed field")
        .value(format!("assignee (record #{})", idx + 1))
        .hint(Hint::library("write it under extras.x-assignee")))
}

/// Refuse a canonical record that still carries the removed core `priority`
/// key, naming the record and the collector that replaces it. A `null` reads
/// as absent, the way an older export spells a field the task never set.
///
/// # Errors
/// A usage error for the first record that names `priority`.
fn refuse_removed_priority(item: &Value, idx: usize) -> Result<(), Diag> {
    if item.get("priority").is_none_or(Value::is_null) {
        return Ok(());
    }
    Err(Diag::usage("record names a removed field")
        .value(format!("priority (record #{})", idx + 1))
        .hint(Hint::library(
            "write the record under extras.x-priority; derived.priority carries the score",
        )))
}

/// Move a schema-v1 record's top-level `kind` under `extras.x-kind`. The core
/// leaves the field to `extras`, and an export from an older `mt` carries it
/// at the top level. An explicit `extras.x-kind` wins over the legacy key.
fn migrate_legacy_kind(mut item: Value) -> Value {
    let Value::Object(map) = &mut item else {
        return item;
    };
    let Some(Value::String(kind)) = map.remove("kind") else {
        return item;
    };
    let extras = map
        .entry("extras")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if let Value::Object(extras) = extras {
        extras.entry("x-kind").or_insert(Value::String(kind));
    }
    item
}

/// Move a schema-v1 record's top-level `difficulty` under
/// `extras.x-difficulty`. The core leaves the field to `extras`, and an export
/// from an older `mt` carries it at the top level. An explicit
/// `extras.x-difficulty` wins over the legacy key.
fn migrate_legacy_difficulty(mut item: Value) -> Value {
    let Value::Object(map) = &mut item else {
        return item;
    };
    let Some(difficulty @ Value::Number(_)) = map.remove("difficulty") else {
        return item;
    };
    let extras = map
        .entry("extras")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if let Value::Object(extras) = extras {
        extras.entry("x-difficulty").or_insert(difficulty);
    }
    item
}

/// Pull the record array out of either accepted top-level shape. The parser
/// ignores an unknown top-level key.
fn extract_array(value: Value) -> Result<Vec<Value>, Diag> {
    match value {
        Value::Array(items) => Ok(items),
        Value::Object(mut map) => match map.remove("tasks") {
            Some(Value::Array(items)) => Ok(items),
            Some(_) => Err(Diag::failed("`tasks` must be a JSON array")),
            None => Err(Diag::failed("expected a JSON array or a tasks envelope")
                .hint(Hint::example(r#"{"tasks": [...]}"#))),
        },
        other => Err(Diag::failed("expected a JSON array or object").value(json_kind(&other))),
    }
}

/// What kind of JSON `value` is, for a message about the wrong kind.
fn json_kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

#[cfg(test)]
mod tests {
    use super::{json_kind, parse_records};
    use serde_json::json;

    fn migrated(raw: &str) -> serde_json::Value {
        let records = parse_records("t.json", raw).expect("the record must parse");
        let record = records.first().expect("one record");
        serde_json::to_value(record).expect("a record serializes")
    }

    fn x_kind_of(value: &serde_json::Value) -> Option<&serde_json::Value> {
        value.get("extras").and_then(|extras| extras.get("x-kind"))
    }

    fn x_difficulty_of(value: &serde_json::Value) -> Option<&serde_json::Value> {
        value
            .get("extras")
            .and_then(|extras| extras.get("x-difficulty"))
    }

    #[test]
    fn an_older_records_top_level_kind_moves_under_x_kind() {
        let raw = r#"[{"title":"Solo","kind":"fix","extras":{}}]"#;
        let value = migrated(raw);
        assert_eq!(x_kind_of(&value), Some(&json!("fix")));
        assert!(value.get("kind").is_none());
    }

    #[test]
    fn an_explicit_x_kind_wins_over_the_legacy_key() {
        let raw = r#"[{"title":"Solo","kind":"bug","extras":{"x-kind":"fix"}}]"#;
        let value = migrated(raw);
        assert_eq!(x_kind_of(&value), Some(&json!("fix")));
    }

    #[test]
    fn a_record_without_kind_is_unchanged() {
        let value = migrated(r#"[{"title":"Solo","extras":{}}]"#);
        assert_eq!(x_kind_of(&value), None);
    }

    #[test]
    fn an_older_records_top_level_difficulty_moves_under_x_difficulty() {
        let raw = r#"[{"title":"Solo","difficulty":3,"extras":{}}]"#;
        let value = migrated(raw);
        assert_eq!(x_difficulty_of(&value), Some(&json!(3)));
        assert!(value.get("difficulty").is_none());
    }

    /// A schema-v1 export writes `difficulty: null` for a task that carries
    /// none. Moving that null under `x-difficulty` would make every such
    /// record name an undeclared extra. The migration drops the null instead.
    #[test]
    fn a_null_difficulty_is_dropped_rather_than_migrated() {
        let value = migrated(r#"[{"title":"Solo","difficulty":null,"extras":{}}]"#);
        assert_eq!(x_difficulty_of(&value), None);
        assert!(value.get("difficulty").is_none());
    }

    #[test]
    fn a_record_naming_assignee_is_refused_with_the_replacement() {
        let err = parse_records(
            "t.json",
            r#"[{"title":"Solo","assignee":"agent","extras":{}}]"#,
        )
        .expect_err("the removed field is refused");
        let text = crate::diag::plain(&err);
        assert!(text.contains("record names a removed field"), "{text}");
        assert!(text.contains("write it under extras.x-assignee"), "{text}");
    }

    #[test]
    fn a_record_naming_priority_is_refused_with_the_collector() {
        let err = parse_records("t.json", r#"[{"title":"Solo","priority":7,"extras":{}}]"#)
            .expect_err("the removed field is refused");
        let text = crate::diag::plain(&err);
        assert!(text.contains("record names a removed field"), "{text}");
        assert!(text.contains("priority (record #1)"), "{text}");
        let hint = "derived.priority carries the score";
        assert!(text.contains(hint), "{text}");
    }

    /// An older export spells a field the task never set as `null`. That reads
    /// as absent, and the record still imports.
    #[test]
    fn a_null_priority_is_dropped_rather_than_refused() {
        let records = parse_records(
            "t.json",
            r#"[{"title":"Solo","priority":null,"extras":{}}]"#,
        )
        .expect("a null reads as absent");
        assert_eq!(records.len(), 1);
    }

    #[test]
    fn a_non_object_record_is_refused() {
        let err = parse_records("t.json", "[null]").expect_err("a null record is not a task");
        assert!(crate::diag::plain(&err).contains("record #1"));
    }

    #[test]
    fn bare_array_with_no_schema_version_parses() {
        let records = parse_records("t.json", r#"[{"title": "Solo"}]"#)
            .expect("bare array must parse without it");
        assert_eq!(records.len(), 1);
        assert_eq!(records.first().map(|r| r.title.as_str()), Some("Solo"));
    }

    #[test]
    fn envelope_without_schema_version_parses() {
        let records = parse_records("t.json", r#"{"tasks": [{"title": "Solo"}]}"#)
            .expect("envelope without it must still parse");
        assert_eq!(records.len(), 1);
    }

    #[test]
    fn a_top_level_unknown_key_is_ignored() {
        let raw = r#"{"nonsense": 99, "tasks": [{"title": "Solo"}]}"#;
        let records = parse_records("t.json", raw).expect("the key is unknown, not checked");
        assert_eq!(records.len(), 1);
    }

    #[test]
    fn a_json_value_that_is_neither_array_nor_object_names_its_kind() {
        for (raw, kind) in [
            ("null", "null"),
            ("true", "boolean"),
            ("5", "number"),
            (r#""x""#, "string"),
        ] {
            let err = match parse_records("t.json", raw) {
                Ok(records) => panic!("expected rejection, got {} records", records.len()),
                Err(err) => crate::diag::plain(&err),
            };
            assert_eq!(
                err,
                format!("error: t.json: expected a JSON array or object: '{kind}'\n")
            );
        }
    }

    /// `extract_array` only asks `json_kind` about the kinds it rejects. This
    /// test pins the two it accepts, array and object, directly.
    #[test]
    fn json_kind_names_every_kind() {
        for (value, kind) in [
            (json!(null), "null"),
            (json!(true), "boolean"),
            (json!(5), "number"),
            (json!("x"), "string"),
            (json!([]), "array"),
            (json!({}), "object"),
        ] {
            assert_eq!(json_kind(&value), kind);
        }
    }
}
