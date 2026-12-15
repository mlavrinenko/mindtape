//! Tests for config-required slot derivation.
#![allow(clippy::unwrap_used)]

use crate::config::parse_config;

use super::{RequiredSlot, required_core_slots};

fn fields(config: &crate::config::Config) -> Vec<String> {
    required_core_slots(config, None)
        .into_iter()
        .map(|s| s.field)
        .collect()
}

/// The single required slot a config yields, asserting there is exactly one.
fn single(config: &crate::config::Config) -> RequiredSlot<'_> {
    let mut slots = required_core_slots(config, None);
    assert_eq!(slots.len(), 1);
    slots.pop().unwrap()
}

#[test]
fn default_config_requires_nothing() {
    let config = parse_config("[tasks]\nroots = [\"tasks\"]\n").unwrap();
    assert!(required_core_slots(&config, None).is_empty());
}

#[test]
fn non_terminal_requirement_counts_as_required() {
    let config = parse_config("[tasks.estimate]\nrequired = \"not terminal\"\n").unwrap();
    assert_eq!(fields(&config), vec!["estimate"]);
}

#[test]
fn required_x_kind_yields_choice_slot_with_values() {
    let config = parse_config(
        "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feature\", \"bug\"] }\nrequired = true\ndefault = \"feature\"\n",
    )
    .unwrap();
    let call = single(&config).call;
    assert!(call.contains("kind: \"choice\""), "{call}");
    assert!(call.contains("\"feature\""), "{call}");
    assert!(call.contains("default: \"feature\""), "{call}");
}

#[test]
fn required_extra_yields_choice_slot_named_after_it() {
    let config = parse_config(
        "[tasks.fields.x-machine]\ntype = { type = \"string\", enum = [\"alpha\", \"desk\"] }\nrequired = true\ndefault = \"alpha\"\nexamples = [\"desk\"]\n",
    )
    .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "x-machine");
    assert_eq!(slot.config_path, "[tasks.fields.x-machine]");
    assert_eq!(
        slot.call,
        r#"slot("x-machine", kind: "choice", choices: ("alpha", "desk"), default: "alpha", example: "desk")"#
    );
    assert_eq!(slot.default.as_deref(), Some("\"alpha\""));
}

#[test]
fn optional_extra_yields_no_slot() {
    let config = parse_config("[tasks.fields.x-machine]\ntype = \"string\"\n").unwrap();
    assert!(required_core_slots(&config, None).is_empty());
}

#[test]
fn required_estimate_yields_text_slot_with_unit_hint() {
    let config = parse_config("[tasks.estimate]\nunits = [\"points\"]\nrequired = true\n").unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "estimate");
    assert!(slot.call.contains("(points: 1)"), "{}", slot.call);
}

#[test]
fn order_is_estimate_x_assignee_x_kind() {
    let config = parse_config(
        "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"a\"] }\nrequired = true\n\
         [tasks.fields.x-assignee]\ntype = \"string\"\nrequired = true\n\
         [tasks.estimate]\nrequired = true\n",
    )
    .unwrap();
    assert_eq!(fields(&config), vec!["estimate", "x-assignee", "x-kind"]);
}

#[test]
fn required_assignee_yields_env_backed_plain_slot() {
    let config = parse_config(
        "[tasks.fields.x-assignee]\ntype = \"string\"\nrequired = true\nenv = \"MINDTAPE_PRINCIPAL\"\n",
    )
    .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "x-assignee");
    assert_eq!(slot.config_path, "[tasks.fields.x-assignee]");
    assert_eq!(slot.env, Some("MINDTAPE_PRINCIPAL"));
    assert_eq!(slot.default, None);
    assert!(
        slot.call.contains(r#"env: "MINDTAPE_PRINCIPAL""#),
        "{}",
        slot.call
    );
    assert!(!slot.call.contains("kind: \"choice\""), "{}", slot.call);
}

/// The `x-kind` slot carries its config default out, so a CLI can tell a
/// default-filled value from a hand-supplied one. The env-backed `x-assignee`
/// slot reports its environment, and the rest expose neither.
#[test]
fn required_slots_carry_their_resolution() {
    let config = parse_config(
        "[tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feature\"] }\nrequired = true\ndefault = \"feature\"\n\
         [tasks.fields.x-assignee]\ntype = \"string\"\nrequired = true\nenv = \"MINDTAPE_PRINCIPAL\"\n\
         [tasks.estimate]\nrequired = true\n",
    )
    .unwrap();
    let slots = required_core_slots(&config, None);
    let slot = |field: &str| {
        slots
            .iter()
            .find(|slot| slot.field == field)
            .unwrap_or_else(|| panic!("{field} is required"))
    };
    assert_eq!(slot("x-kind").default.as_deref(), Some("\"feature\""));
    assert_eq!(slot("x-kind").config_path, "[tasks.fields.x-kind]");
    assert_eq!(slot("x-assignee").env, Some("MINDTAPE_PRINCIPAL"));
    assert_eq!(slot("estimate").env, None);
    assert_eq!(slot("estimate").default, None);
    assert_eq!(slot("estimate").config_path, "[tasks.estimate]");
}

#[test]
fn required_assignee_with_allowed_yields_choice_slot() {
    let config = parse_config(
        "[tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"ada\", \"lin\"] }\nrequired = true\nenv = \"MINDTAPE_PRINCIPAL\"\n",
    )
    .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "x-assignee");
    assert!(slot.call.contains("kind: \"choice\""), "{}", slot.call);
    for actor in ["ada", "lin"] {
        assert!(slot.call.contains(&format!("\"{actor}\"")), "{}", slot.call);
    }
    assert!(
        slot.call.contains(r#"env: "MINDTAPE_PRINCIPAL""#),
        "{}",
        slot.call
    );
}

/// A task filed at a terminal status owes nothing `required = "not terminal"`
/// asks, while a requirement reading another field stays, because the status
/// alone cannot settle it.
#[test]
fn a_terminal_status_drops_what_only_open_tasks_need() {
    let config = parse_config(
        "[tasks.fields.x-difficulty]\ntype = \"integer\"\nrequired = \"not terminal\"\n\
         [tasks.estimate]\nunits = [\"days\"]\nrequired = 'status == \"proposed\" and x-kind == \"bug\"'\n",
    )
    .unwrap();
    let at = |status| {
        required_core_slots(&config, Some(status))
            .into_iter()
            .map(|slot| slot.field)
            .collect::<Vec<_>>()
    };
    assert_eq!(at("done"), ["estimate"]);
    assert_eq!(at("proposed"), ["estimate", "x-difficulty"]);
}
