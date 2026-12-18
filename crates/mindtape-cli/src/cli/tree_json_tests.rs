#![allow(clippy::unwrap_used)]
use super::*;

fn tree() -> Value {
    dump(&Cli::command())
}

// `Value` indexing (`v["k"]`) trips clippy's `indexing_slicing`; go through
// `.get(...)` accessors instead.
fn arr<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).unwrap().as_array().unwrap()
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn command<'a>(tree: &'a Value, name: &str) -> &'a Value {
    arr(tree, "commands")
        .iter()
        .find(|c| field(c, "name") == name)
        .unwrap()
}

fn longs(args: &[Value]) -> Vec<&str> {
    args.iter().map(|a| field(a, "long")).collect()
}

/// The `name` of each entry under `key`.
fn names<'a>(value: &'a Value, key: &str) -> Vec<&'a str> {
    arr(value, key).iter().map(|e| field(e, "name")).collect()
}

/// Assert that `key` carries exactly `registry`, in registry order.
fn assert_registry(value: &Value, key: &str, registry: &[&str]) {
    assert_eq!(names(value, key), registry);
}

#[test]
fn date_tokens_carry_the_format_table() {
    let t = tree();
    let rows = arr(&t, "date_tokens");
    assert_eq!(rows.len(), mindtape::DATE_TOKENS.len());
    let first = rows.first().expect("a token");
    assert_eq!(field(first, "token"), "YYYY");
    assert!(!field(first, "expands_to").is_empty());
}

#[test]
fn slot_kinds_carry_every_registered_kind() {
    let t = tree();
    let registry: Vec<_> = mindtape::SlotKind::ALL.iter().map(|k| k.as_str()).collect();
    assert_registry(&t, "slot_kinds", &registry);
    assert!(names(&t, "slot_kinds").contains(&"multichoice"));
}

/// Every scalar field and every collection reads through `fields`, each saying
/// whether `is_sort_field` accepts it. A list of records has no order to take.
#[test]
fn fields_carry_every_registered_field_with_its_sortability() {
    let t = tree();
    let fields = names(&t, "fields");
    let registry: Vec<_> = mindtape::field_names()
        .chain(mindtape::collection_names())
        .collect();
    assert_eq!(fields, registry);
    assert!(fields.contains(&"status.index") && !fields.contains(&"role"));
    for entry in arr(&t, "fields") {
        let name = field(entry, "name");
        let sortable = mindtape::sort::is_sort_field(name);
        assert_eq!(
            entry.get("sortable"),
            Some(&Value::Bool(sortable)),
            "{entry}"
        );
    }
}

#[test]
fn link_kinds_carry_every_default_kind_with_its_rule() {
    let t = tree();
    let registry: Vec<&str> = mindtape::link::default_kinds()
        .iter()
        .map(|kind| kind.name.as_str())
        .collect();
    assert_eq!(names(&t, "link_kinds"), registry);
    let rule = |name: &str| {
        let kind = arr(&t, "link_kinds")
            .iter()
            .find(|k| field(k, "name") == name)
            .unwrap();
        (
            kind.get("max").cloned(),
            kind.get("blocking").cloned(),
            kind.get("acyclic").cloned(),
        )
    };
    let (max, blocking, acyclic) = rule("depends-on");
    assert_eq!(
        (max, blocking, acyclic),
        (Some(Value::Null), Some(true.into()), Some(true.into()))
    );
    let (max, blocking, _) = rule("parent");
    assert_eq!((max, blocking), (Some(json!(1)), Some(false.into())));
}

#[test]
fn filter_functions_carry_the_vocabulary() {
    let t = tree();
    let functions = names(&t, "filter_functions");
    assert!(functions.contains(&"exists") && functions.contains(&"ready"));
    assert!(functions.contains(&"changed") && functions.contains(&"touches"));
    assert!(functions.contains(&"stale") && functions.contains(&"status"));
    assert!(!functions.contains(&"has_tag"));
    assert_eq!(functions, mindtape::filter::vocabulary_names());
    let entries = arr(&t, "filter_functions");
    let kind = |name: &str| {
        entries
            .iter()
            .find(|entry| entry["name"] == name)
            .and_then(|entry| entry["kind"].as_str())
    };
    for (name, expected) in [
        ("status", "field"),
        ("ready", "value"),
        ("blocked", "value"),
        ("exists", "value"),
        ("changed", "function"),
    ] {
        assert_eq!(kind(name), Some(expected));
    }
    for name in ["status", "ready", "blocked", "exists"] {
        let entry = entries.iter().find(|entry| entry["name"] == name).unwrap();
        assert!(
            entry["min_args"].is_null() && entry["max_args"].is_null(),
            "{entry}"
        );
    }
}

#[test]
fn rule_arrays_carry_the_merge_list() {
    let t = tree();
    let arrays: Vec<_> = arr(&t, "rule_arrays")
        .iter()
        .map(|v| v.as_str().expect("a dotted path").to_owned())
        .collect();
    let registry: Vec<_> = mindtape::config::rule_array_paths()
        .iter()
        .map(|path| path.join("."))
        .collect();
    assert_eq!(arrays, registry);
}

#[test]
fn condition_functions_carry_the_registry() {
    let t = tree();
    let registry: Vec<_> = mindtape::filter::condition::functions()
        .iter()
        .map(|f| f.name)
        .collect();
    assert_registry(&t, "condition_functions", &registry);
    let tty = arr(&t, "condition_functions")
        .iter()
        .find(|f| field(f, "name") == "tty")
        .expect("tty");
    assert_eq!(field(tty, "kind"), "bool");
    assert_eq!(tty.get("min_args").and_then(Value::as_u64), Some(0));
}

#[test]
fn ls_column_whens_carry_every_builtin_column() {
    let t = tree();
    assert_registry(&t, "ls_column_whens", &mindtape::LS_COLUMNS);
    for column in arr(&t, "ls_column_whens") {
        assert!(
            !field(column, "when").is_empty(),
            "{} has no when in the embedded floor",
            field(column, "name")
        );
    }
}

#[test]
fn globals_captured_once_at_top() {
    let t = tree();
    let g = longs(arr(&t, "globals"));
    assert!(g.contains(&"worktree"));
    assert!(g.contains(&"color"));
    assert!(g.contains(&"verbose"));
}

#[test]
fn subcommands_exclude_globals_hidden_and_help() {
    let t = tree();
    let names: Vec<_> = arr(&t, "commands")
        .iter()
        .map(|c| field(c, "name"))
        .collect();
    // hidden (`_cli`) and clap's `help` pseudo-command absent
    assert!(!names.contains(&"_cli"));
    assert!(!names.contains(&"help"));
    // a real command is present
    assert!(names.contains(&"ls"));
    // globals are not repeated onto a subcommand
    assert!(!longs(arr(command(&t, "ls"), "args")).contains(&"worktree"));
}

#[test]
fn ls_filter_positional_and_format_enum() {
    let t = tree();
    let ls = command(&t, "ls");
    let args = arr(ls, "args");
    let filter = args.iter().find(|a| field(a, "id") == "filter").unwrap();
    assert_eq!(field(filter, "kind"), "positional");
    let format = args.iter().find(|a| field(a, "id") == "format").unwrap();
    assert_eq!(field(format, "kind"), "option");
    assert_eq!(field(format, "default"), "table");
    let values: Vec<_> = arr(format, "possible_values")
        .iter()
        .map(|p| field(p, "name"))
        .collect();
    assert_eq!(values, vec!["table", "json", "csv", "path", "path0"]);
}

#[test]
fn flags_drop_synthetic_value_and_possible_values() {
    let t = tree();
    let args = arr(command(&t, "ls"), "args");
    let json_flag = args.iter().find(|a| field(a, "id") == "json").unwrap();
    assert_eq!(field(json_flag, "kind"), "flag");
    // clap invents a value name + true/false values for a bool flag; nulled.
    assert!(json_flag.get("value_name").unwrap().is_null());
    assert!(json_flag.get("possible_values").unwrap().is_null());
}

#[test]
fn verbose_flag_is_repeatable() {
    let t = tree();
    let verbose = arr(&t, "globals")
        .iter()
        .find(|g| field(g, "long") == "verbose")
        .unwrap();
    assert_eq!(field(verbose, "kind"), "flag");
    assert_eq!(verbose.get("multiple").and_then(Value::as_bool), Some(true));
}

#[test]
fn config_show_nested() {
    let t = tree();
    let subs = arr(command(&t, "config"), "subcommands");
    assert!(subs.iter().any(|c| field(c, "name") == "show"));
}

#[test]
fn config_show_carries_its_own_class_not_the_parent() {
    let t = tree();
    // `config` itself has children, so it is not classified directly...
    assert!(command(&t, "config").get("class").unwrap().is_null());
    // ...only its leaves are.
    let show = arr(command(&t, "config"), "subcommands")
        .iter()
        .find(|c| field(c, "name") == "show")
        .unwrap();
    assert_eq!(field(show.get("class").unwrap(), "kind"), "read");
}

#[test]
fn a_leaf_carries_the_set_mark_and_a_parent_carries_none() {
    let t = tree();
    assert_eq!(
        command(&t, "ls").get("runs_on_set"),
        Some(&Value::Bool(true))
    );
    assert_eq!(
        command(&t, "eval").get("runs_on_set"),
        Some(&Value::Bool(false))
    );
    assert_eq!(
        command(&t, "add").get("runs_on_set"),
        Some(&Value::Bool(false))
    );
    assert!(command(&t, "config").get("runs_on_set").unwrap().is_null());
}

#[test]
fn go_carries_an_exempt_class_with_a_reason() {
    let t = tree();
    let go = command(&t, "go");
    let class = go.get("class").unwrap();
    assert_eq!(field(class, "kind"), "exempt");
    assert!(!field(class, "reason").is_empty());
}

/// Every visible command's `(flattened path, class, is_leaf)` under
/// `commands`, recursing into any node with subcommands (`config`, `preset`).
/// That is the same tree `www/generated/cli.json` carries, walked
/// back for the exhaustiveness tests below rather than re-derived from
/// `Cli::command()` a second, possibly-diverging way.
fn visible_paths(commands: &[Value], prefix: &str, out: &mut Vec<(String, Value, bool)>) {
    for cmd in commands {
        let name = field(cmd, "name");
        let path = if prefix.is_empty() {
            name.to_owned()
        } else {
            format!("{prefix} {name}")
        };
        let subs = arr(cmd, "subcommands");
        out.push((
            path.clone(),
            cmd.get("class").cloned().unwrap_or(Value::Null),
            subs.is_empty(),
        ));
        if !subs.is_empty() {
            visible_paths(subs, &path, out);
        }
    }
}

/// The exhaustiveness gate this module exists for: the union of
/// `cli::command_class::CLASSIFICATION` must equal the visible leaf commands
/// `mt _cli --json` reflects, in both directions. It mirrors
/// `docs::coverage`'s set-difference shape, and it fails naming the offender
/// rather than healing silently.
#[test]
fn every_visible_leaf_is_classified_and_no_entry_is_stale() {
    let t = tree();
    let mut visible = Vec::new();
    visible_paths(arr(&t, "commands"), "", &mut visible);

    let unclassified: Vec<&str> = visible
        .iter()
        .filter(|(_, class, is_leaf)| *is_leaf && class.is_null())
        .map(|(name, _, _)| name.as_str())
        .collect();
    assert!(
        unclassified.is_empty(),
        "command(s) visible in `mt _cli --json` with no entry in \
         command_class::CLASSIFICATION: {unclassified:?}"
    );

    let paths: Vec<&str> = visible.iter().map(|(name, _, _)| name.as_str()).collect();
    let stale: Vec<&str> = command_class::CLASSIFICATION
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| !paths.contains(name))
        .collect();
    assert!(
        stale.is_empty(),
        "command_class::CLASSIFICATION entry no longer visible in \
         `mt _cli --json`: {stale:?}"
    );
}

#[test]
fn value_name_returns_some_for_positional() {
    let cmd = Cli::command();
    let ls = cmd.find_subcommand("ls").unwrap();
    let filter = ls.get_arguments().find(|a| a.get_id() == "filter").unwrap();
    assert_eq!(value_name(filter), Some("FILTER".to_owned()));
}

#[test]
fn opt_str_maps_to_string() {
    let styled = clap::builder::StyledStr::from("hello");
    assert_eq!(opt_str(Some(&styled)), Some("hello".to_owned()));
}

#[test]
fn opt_str_none_when_input_none() {
    let none: Option<&clap::builder::StyledStr> = None;
    assert_eq!(opt_str(none), None);
}

#[test]
fn dump_json_is_valid() {
    let json = dump_json().unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed.get("schema").is_some());
}

#[test]
fn dump_json_contains_bin_name() {
    let json = dump_json().unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(parsed.get("bin").and_then(Value::as_str), Some("mt"));
}

/// `completion_json` reflects the `cli::completion::SOURCES` table: a sourced
/// argument carries its source, a deliberately-sourceless one carries its
/// reason, and an unnamed argument is `null`. A stub return of
/// `Default::default()` (always `null`) loses the first two.
#[test]
fn completion_json_reflects_the_source_table() {
    let sourced = completion_json("ls", "filter");
    assert_eq!(
        sourced.get("source").and_then(Value::as_str),
        Some("view-refs"),
        "{sourced}"
    );
    assert!(sourced.get("reason").unwrap().is_null(), "{sourced}");

    let reasonless = completion_json("ls", "limit");
    assert!(reasonless.get("source").unwrap().is_null(), "{reasonless}");
    assert!(
        reasonless.get("reason").and_then(Value::as_str).is_some(),
        "{reasonless}"
    );

    assert!(completion_json("nope", "nope").is_null());
}

/// Every visible read command prints JSON with `--json`. `config schema`
/// already prints JSON and is the one exemption.
#[test]
fn every_read_command_takes_json() {
    // A global `--json` on an ancestor reaches the subcommand too, so it
    // counts as this node taking it.
    fn walk(node: &Value, prefix: &str, inherited_json: bool, missing: &mut Vec<String>) {
        let name = field(node, "name");
        let path = flattened_name(prefix, name);
        let subs = arr(node, "subcommands");
        let takes_json = longs(arr(node, "args")).contains(&"json");
        let is_read = node
            .get("class")
            .and_then(|class| class.get("kind"))
            .and_then(Value::as_str)
            == Some("read");
        if subs.is_empty()
            && is_read
            && path != "config schema"
            && path != "schema"
            && !(takes_json || inherited_json)
        {
            missing.push(path.clone());
        }
        for sub in subs {
            walk(sub, &path, inherited_json || takes_json, missing);
        }
    }
    let mut missing = Vec::new();
    for top in arr(&tree(), "commands") {
        walk(top, "", false, &mut missing);
    }
    assert!(
        missing.is_empty(),
        "read commands without --json: {missing:?}"
    );
}

#[test]
fn root_after_help_names_the_at_name_prefix() {
    let t = tree();
    let after = field(&t, "after_help");
    assert!(after.contains("mt flip --list"));
    assert!(after.contains("`@name`"), "{after}");
}

#[test]
fn hook_env_carries_every_variable_a_run_command_sees() {
    let t = tree();
    let rows = arr(&t, "hook_env");
    assert_eq!(rows.len(), crate::cmd::hook_env::HOOK_ENV.len());
    let names: Vec<_> = rows.iter().map(|row| field(row, "name")).collect();
    assert!(names.contains(&"MINDTAPE_TASK_FILE") && names.contains(&"MINDTAPE_FLIP_CHAIN"));
    for row in rows {
        assert!(!field(row, "carries").is_empty(), "{row}");
    }
}

#[test]
fn pack_tags_carry_every_tag_a_builtin_pack_reads() {
    let t = tree();
    let dumped: Vec<(String, String)> = arr(&t, "pack_tags")
        .iter()
        .map(|row| (field(row, "tag").to_owned(), field(row, "pack").to_owned()))
        .collect();
    let registry: Vec<(String, String)> = mindtape::pack_tags()
        .into_iter()
        .map(|entry| (entry.tag, entry.pack))
        .collect();
    assert_eq!(dumped, registry);
    assert!(dumped.contains(&("stateful".to_owned(), "mindtape:tasks".to_owned())));
}

#[test]
fn reserved_components_carry_the_loader_rule() {
    let t = tree();
    let dumped: Vec<&str> = arr(&t, "reserved_components")
        .iter()
        .map(|name| name.as_str().expect("a component"))
        .collect();
    assert_eq!(dumped, mindtape::RESERVED_COMPONENTS);
}
