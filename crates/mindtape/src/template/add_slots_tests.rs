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
fn priority_required_yields_int_slot() {
    let config =
        parse_config("[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n")
            .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "priority");
    assert!(slot.call.contains("kind: \"int\""), "{}", slot.call);
}

#[test]
fn priority_required_yields_real_slot_for_real_kind() {
    let config =
        parse_config("[tasks.priority]\nkind = \"real\"\nmin = 0\nmax = 9\nrequired = true\n")
            .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "priority");
    assert!(slot.call.contains("kind: \"real\""), "{}", slot.call);
}

#[test]
fn difficulty_required_yields_real_slot_for_real_kind() {
    let config =
        parse_config("[tasks.difficulty]\nkind = \"real\"\nmin = 0\nmax = 9\nrequired = true\n")
            .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "difficulty");
    assert!(slot.call.contains("kind: \"real\""), "{}", slot.call);
}

#[test]
fn non_terminal_requirement_counts_as_required() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = \"!terminal\"\n",
    )
    .unwrap();
    assert_eq!(fields(&config), vec!["priority"]);
}

#[test]
fn strict_framework_priority_splices_a_leaf_slot_per_input() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 16\nrequired = true\n\
         framework = \"ice\"\nallow-manual = false\n",
    )
    .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "priority");
    assert!(
        slot.call.starts_with("framework(\"ice\", "),
        "{}",
        slot.call
    );
    for leaf in ["impact", "confidence", "ease"] {
        assert!(
            slot.call
                .contains(&format!("{leaf}: slot(\"{leaf}\", kind: \"float\"")),
            "{}",
            slot.call
        );
    }
    // Number inputs carry their bounds in the prompt.
    assert!(slot.call.contains("ice impact (1..10)"), "{}", slot.call);
    assert!(slot.call.contains("ice confidence (0..1)"), "{}", slot.call);
}

#[test]
fn strict_framework_bool_inputs_become_bool_slots() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n\
         framework = \"eisenhower\"\nallow-manual = false\n",
    )
    .unwrap();
    let call = single(&config).call;
    assert!(call.starts_with("framework(\"eisenhower\", "), "{call}");
    assert!(
        call.contains("urgent: slot(\"urgent\", kind: \"bool\""),
        "{call}"
    );
    assert!(
        call.contains("important: slot(\"important\", kind: \"bool\""),
        "{call}"
    );
}

#[test]
fn strict_framework_enum_inputs_become_choice_slots() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n\
         framework = \"moscow\"\nallow-manual = false\n",
    )
    .unwrap();
    let call = single(&config).call;
    assert!(
        call.contains("level: slot(\"level\", kind: \"choice\""),
        "{call}"
    );
    for value in ["must", "should", "could", "wont"] {
        assert!(call.contains(&format!("\"{value}\"")), "{call}");
    }
}

#[test]
fn strict_custom_framework_uses_the_same_generic_spelling() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 10\nrequired = true\n\
         framework = \"impact-only\"\nallow-manual = false\n\
         [tasks.priority.frameworks.impact-only]\nscore = \"impact\"\n\
         [tasks.priority.frameworks.impact-only.inputs.impact]\n\
         type = \"number\"\nmin = 0\nmax = 10\n",
    )
    .unwrap();
    let call = single(&config).call;
    assert!(call.starts_with("framework(\"impact-only\", "), "{call}");
    assert!(
        call.contains("impact: slot(\"impact\", kind: \"float\""),
        "{call}"
    );
}

#[test]
fn framework_with_manual_priority_still_offers_int_slot() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 16\nrequired = true\n\
         framework = \"ice\"\nallow-manual = true\n",
    )
    .unwrap();
    let slot = single(&config);
    assert_eq!(slot.field, "priority");
    // `allow-manual = true` keeps the scalar route: the framework call is for
    // strict frameworks only, and a mutant that splices it here would demand
    // one leaf per framework input instead of the int the config asked for.
    assert!(
        slot.call.starts_with("slot(\"priority\", kind: \"int\""),
        "{}",
        slot.call
    );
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
fn order_is_priority_difficulty_estimate_x_assignee_x_kind() {
    let config = parse_config(
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n\
         [tasks.difficulty]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n\
         [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"a\"] }\nrequired = true\n\
         [tasks.fields.x-assignee]\ntype = \"string\"\nrequired = true\n\
         [tasks.estimate]\nrequired = true\n",
    )
    .unwrap();
    assert_eq!(
        fields(&config),
        vec!["priority", "difficulty", "estimate", "x-assignee", "x-kind"]
    );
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
        "[tasks.priority]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n\
         [tasks.difficulty]\nkind = \"int\"\nmin = 0\nmax = 9\nrequired = true\n\
         [tasks.fields.x-kind]\ntype = { type = \"string\", enum = [\"feature\"] }\nrequired = true\ndefault = \"feature\"\n\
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
    for field in ["priority", "difficulty", "estimate"] {
        assert_eq!(slot(field).env, None, "{field}");
        assert_eq!(slot(field).default, None, "{field}");
    }
    assert_eq!(slot("priority").config_path, "[tasks.priority]");
    assert_eq!(slot("difficulty").config_path, "[tasks.difficulty]");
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

/// A task filed at a terminal status owes nothing `required = "!terminal"`
/// asks, while a requirement reading another field stays, because the status
/// alone cannot settle it.
#[test]
fn a_terminal_status_drops_what_only_open_tasks_need() {
    let config = parse_config(
        "[tasks.difficulty]\nrequired = \"!terminal\"\n\
         [tasks.estimate]\nunits = [\"days\"]\nrequired = 'status == \"proposed\" && x-kind == \"bug\"'\n",
    )
    .unwrap();
    let at = |status| {
        required_core_slots(&config, Some(status))
            .into_iter()
            .map(|slot| slot.field)
            .collect::<Vec<_>>()
    };
    assert_eq!(at("done"), ["estimate"]);
    assert_eq!(at("proposed"), ["difficulty", "estimate"]);
}
