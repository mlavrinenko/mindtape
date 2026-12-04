//! Tests for the slot a described field yields: its kind, its choices, its
//! default and its example. Split out of `add_slots_tests.rs` to keep that file
//! under its line budget.
#![allow(clippy::unwrap_used)]

use std::collections::BTreeMap;

use crate::config::parse_config;
use crate::config::value_type::Shape;

use super::{required_core_slots, takes_choice};

/// The parts of a slot these tests inspect, copied out so the config the slot
/// borrows can drop inside [`slot_for`].
struct SlotView {
    config_path: String,
    call: String,
    env: Option<String>,
}

/// The slot each `field` yields under `toml`, by field name.
fn slot_for(toml: &str, field: &str) -> SlotView {
    let config = parse_config(toml).unwrap();
    let slot = required_core_slots(&config, None)
        .into_iter()
        .find(|slot| slot.field == field)
        .unwrap();
    SlotView {
        config_path: slot.config_path.clone(),
        call: slot.call.clone(),
        env: slot.env.map(ToOwned::to_owned),
    }
}

fn example_of(slot: &SlotView) -> Option<String> {
    let call = format!("#f({})", slot.call);
    let specs = crate::template::discover_slots(&call);
    assert_eq!(specs.len(), 1, "{}", slot.call);
    specs.into_iter().next().unwrap().example
}

/// Every spliced slot shows the configured example and invents none. Rust cannot
/// supply a scale midpoint, first value, placeholder actor or unit.
#[test]
fn a_spliced_slot_shows_its_configured_example_and_invents_none() {
    let cases = [
        (
            "x-kind",
            "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feat\", \"fix\"] }\nrequired = true\n",
            "\"fix\"",
        ),
        (
            "x-team",
            "[tasks.fields.x-team]\nrequired = true\n",
            "\"core\"",
        ),
        (
            "x-assignee",
            "[tasks.fields.x-assignee]\ntype = \"string\"\nrequired = true\n",
            "\"ada\"",
        ),
        ("priority", "[tasks.priority]\nrequired = true\n", "4"),
        ("difficulty", "[tasks.difficulty]\nrequired = true\n", "1.5"),
        (
            "estimate",
            "[tasks.estimate]\nunits = [\"src-files\"]\nrequired = true\n",
            "\"(src-files: 2)\"",
        ),
    ];
    let examples = [
        ("x-kind", "examples = [\"fix\"]"),
        ("x-team", "examples = [\"core\"]"),
        ("x-assignee", "examples = [\"ada\"]"),
        ("priority", "example = 4"),
        ("difficulty", "example = 1.5"),
        ("estimate", "example = { src-files = 2 }"),
    ];
    for ((field, toml, shown), (_, configured)) in cases.into_iter().zip(examples) {
        let bare = slot_for(toml, field);
        assert_eq!(example_of(&bare), None, "{}", bare.call);
        let table = bare.config_path.trim_matches(['[', ']']).to_owned();
        let with = toml.replace(
            &format!("[{table}]\n"),
            &format!("[{table}]\n{configured}\n"),
        );
        let given = slot_for(&with, field);
        assert_eq!(example_of(&given).as_deref(), Some(shown), "{}", given.call);
    }
}

#[test]
fn a_list_field_s_example_is_a_list() {
    let slot = slot_for(
        "[tasks.fields.x-machine]\ntype = { type = \"array\", items = { type = \"string\", enum = [\"alpha\", \"beta\"] } }\n\
         required = true\nexamples = [\"alpha\"]\n",
        "x-machine",
    );
    assert!(slot.call.contains("kind: \"multichoice\""), "{}", slot.call);
    assert_eq!(example_of(&slot).as_deref(), Some("(\"alpha\",)"));
}

/// A `number` field takes a choice over its `enum`, and each entry renders as
/// the number the type reads, not as the string the config wrote.
#[test]
fn a_number_field_takes_a_choice_over_its_values() {
    let slot = slot_for(
        "[tasks.fields.x-points]\ntype = { type = \"number\", enum = [\"1\", \"2\"] }\n\
         required = true\nexamples = [\"1\"]\n",
        "x-points",
    );
    assert!(
        slot.call.contains("kind: \"choice\", choices: (1, 2)"),
        "{}",
        slot.call
    );
    assert!(!slot.call.contains("prompt:"), "{}", slot.call);
    assert_eq!(example_of(&slot).as_deref(), Some("1"));
}

/// A `bool` field's choice keeps each entry a bool, and a `date` field's keeps
/// each a `YYYY-MM-DD` string the type reads as a date.
#[test]
fn a_bool_or_date_field_takes_a_choice_over_its_values() {
    let slot = slot_for(
        "[tasks.fields.x-flag]\ntype = { type = \"boolean\", enum = [true, false] }\n\
         required = true\n",
        "x-flag",
    );
    assert!(
        slot.call
            .contains("kind: \"choice\", choices: (true, false)"),
        "{}",
        slot.call
    );
    let slot = slot_for(
        "[tasks.fields.x-day]\ntype = { type = \"string\", format = \"date\", \
         enum = [\"2026-1-1\", \"2026-02-01\"] }\nrequired = true\n",
        "x-day",
    );
    assert!(
        slot.call
            .contains("kind: \"choice\", choices: (\"2026-01-01\", \"2026-02-01\")"),
        "{}",
        slot.call
    );
}

/// A list of numbers keeps its own kind and its values in the prompt, because
/// `multichoice` does not carry literals yet.
#[test]
fn a_list_of_numbers_keeps_its_values_in_the_prompt() {
    let slot = slot_for(
        "[tasks.fields.x-scores]\ntype = { type = \"array\", items = { type = \"integer\", \
         enum = [1, 2] } }\nrequired = true\n",
        "x-scores",
    );
    assert!(slot.call.contains("kind: \"list\""), "{}", slot.call);
    assert!(!slot.call.contains("choices:"), "{}", slot.call);
    assert!(
        slot.call.contains("prompt: \"x-scores (1, 2)\""),
        "{}",
        slot.call
    );
}

/// Every scalar type takes a slot of its own kind, and its example renders by
/// that type.
#[test]
fn a_scalar_field_takes_a_slot_of_its_own_kind() {
    let cases: [(&str, &str, &str, &str, &str); 3] = [
        ("x-count", "integer", "int", "3", "3"),
        ("x-flag", "boolean", "bool", "true", "true"),
        ("x-day", "date", "date", "2026-1-1", "on(2026, 1, 1)"),
    ];
    for (name, ty, kind, example, shown) in cases {
        let slot = slot_for(
            &format!(
                "[tasks.fields.{name}]\ntype = \"{ty}\"\nrequired = true\nexamples = [\"{example}\"]\n"
            ),
            name,
        );
        assert!(
            slot.call.contains(&format!("kind: \"{kind}\"")),
            "{}",
            slot.call
        );
        assert_eq!(example_of(&slot).as_deref(), Some(shown), "{name}");
    }
}

/// A union takes its scalar branch's kind, so a union of an `integer` and a
/// record gets an `int` slot rather than a `string` one.
#[test]
fn a_union_takes_its_scalar_branch_s_kind() {
    let slot = slot_for(
        "[tasks.fields.x-goals]\ntype = { oneOf = [{ type = \"integer\" }, \
         { type = \"object\", properties = { reason = \"string\" } }] }\nrequired = true\n",
        "x-goals",
    );
    assert_eq!(
        slot.call,
        "slot(\"x-goals\", kind: \"int\", prompt: \"x-goals\")"
    );
}

/// A required declared field carries the environment variable its config
/// names into the slot, so `mt add` reads it and names it in the fill note.
#[test]
fn a_declared_field_carries_its_config_env_into_the_slot() {
    let slot = slot_for(
        "[tasks.fields.x-machine]\ntype = \"string\"\nrequired = true\nenv = \"MINDTAPE_PRINCIPAL\"\n",
        "x-machine",
    );
    assert_eq!(slot.env.as_deref(), Some("MINDTAPE_PRINCIPAL"));
    assert_eq!(slot.config_path, "[tasks.fields.x-machine]");
    assert!(
        slot.call.contains(r#"env: "MINDTAPE_PRINCIPAL""#),
        "{}",
        slot.call
    );
}

/// An optional declared field has no slot, so its `env` fills nothing.
#[test]
fn an_optional_declared_field_with_env_yields_no_slot() {
    let config =
        parse_config("[tasks.fields.x-machine]\ntype = \"string\"\nenv = \"MINDTAPE_PRINCIPAL\"\n")
            .unwrap();
    assert!(required_core_slots(&config, None).is_empty());
}

#[test]
fn an_assignee_slot_keeps_its_choices_and_environment() {
    let slot = slot_for(
        "[tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"max\", \"agent\"] }\nrequired = \"!terminal\"\nenv = \"MINDTAPE_PRINCIPAL\"\n",
        "x-assignee",
    );
    assert!(
        slot.call.contains("choices: (\"max\", \"agent\")"),
        "{}",
        slot.call
    );
    assert!(
        slot.call.contains("env: \"MINDTAPE_PRINCIPAL\""),
        "{}",
        slot.call
    );
}

#[test]
fn a_single_choice_keeps_its_singleton_comma() {
    let slot = slot_for(
        "[tasks.fields.x-stage]\ntype = { type = \"string\", enum = [\"alpha\"] }\nrequired = true\n",
        "x-stage",
    );
    assert!(slot.call.contains("choices: (\"alpha\",)"), "{}", slot.call);
}

#[test]
fn each_framework_leaf_s_example_sits_inside_its_range() {
    let slot = slot_for(
        "[tasks.priority]\nframework = \"ice\"\nallow-manual = false\nrequired = true\n",
        "priority",
    );
    let call = format!("#f({})", slot.call);
    let examples: Vec<(String, String)> = crate::template::discover_slots(&call)
        .into_iter()
        .map(|spec| (spec.name, spec.example.unwrap()))
        .collect();
    assert!(!examples.is_empty(), "{}", slot.call);
    let config = parse_config("").unwrap();
    let ice = config.tasks.priority.frameworks.get("ice").unwrap();
    for (name, example) in examples {
        let input = ice.inputs.get(&name).unwrap();
        let value: f64 = example.parse().unwrap();
        assert!(
            input.min.is_none_or(|lo| value >= lo) && input.max.is_none_or(|hi| value <= hi),
            "{name} = {example}"
        );
    }
}

/// A union field and a record field both fill a text slot. Neither declares an
/// `enum`, so neither offers a choice.
#[test]
fn a_union_or_record_field_yields_a_text_slot() {
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = [\"string\", \"null\"]\nrequired = true\n\n\
         [tasks.fields.x-goals]\ntype = { type = \"object\", properties = { a = \"string\" } }\n\
         required = true\n",
    )
    .unwrap();
    let slots = required_core_slots(&config, None);
    assert_eq!(slots.len(), 2);
    for slot in &slots {
        assert!(slot.call.contains("kind: \"string\""), "{}", slot.call);
    }
}
/// A choice slot cannot render a record.
#[test]
fn a_record_field_takes_no_choice() {
    assert!(!takes_choice(&Shape::record(BTreeMap::new())));
}

/// A required declared `x-kind` reaches the general declared-field loop: one
/// slot, never the two a leftover special case beside the loop would add.
#[test]
fn a_required_x_kind_yields_one_slot_through_the_declared_field_loop() {
    let config = parse_config(
        "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feature\", \"bug\"] }\nrequired = true\n",
    )
    .unwrap();
    let slots = required_core_slots(&config, None);
    let kind = slots.iter().find(|slot| slot.field == "x-kind").unwrap();
    assert_eq!(
        slots.iter().filter(|slot| slot.field == "x-kind").count(),
        1,
        "one `x-kind` slot, got: {slots:?}"
    );
    assert_eq!(kind.config_path, "[tasks.fields.x-kind]");
    assert!(kind.call.contains("kind: \"choice\""), "{}", kind.call);
}
