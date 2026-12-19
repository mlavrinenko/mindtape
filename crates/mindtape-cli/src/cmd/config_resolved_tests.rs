#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

//! Tests for `mt config show --resolved`, the view that prints every default.
//! `config_tests.rs` covers the collected view and the origin listing. This
//! file covers the resolved one, whose whole point is that its output reads
//! back as the same config.

use std::path::Path;

use mindtape::test_support::{tempdir_with_config, write_file};
use mindtape::{load_config, parse_config};

use super::render_effective;

/// A config exercising each shape whose TOML form is not the plain derived
/// one. That covers a `Requirement` as `true` and as a filter, `IdFormat`,
/// the flattened `PriorityConfig`, a heading path's string and table steps,
/// and every `ContentAssert` form.
///
/// It also declares the three collector queries with their three `returns`
/// forms, a fourth collector carrying `display` rules, a `DedupMode`, both
/// `ConfigCommand` shapes, and the untagged `RootSpec`, `DeriveTags`,
/// `SectionSpec` and `AddValue` enums. Each of those hand-writes its
/// `Deserialize`, so a derived `Serialize` cannot mirror it on its own. The
/// round trip below checks each one.
///
/// It extends `team/pack.toml`, whose `check.typst` is the one pack-relative
/// path here: the resolved view has to print it from the project root, or
/// writing that view back would re-point it.
const RICH_CONFIG: &str = r#"
extends = ["./team/pack.toml"]

[project]
code = "rich"

[add]
interactive = "never"
comments = false
verify-when = "not tty"

[format]
enabled = false

[tasks.id]
format = "uuid-v4"

[tasks.naming]
stem = "{date}-{slug}"
dedup = "skip"

[[tasks.roots]]
path = "backlog"
name = "backlog"
derive-tags = ["sub/**"]
exclude = ["archive/**"]

[tasks.derive-tags]
enabled = true
collect = ["breadcrumbs"]
separator = "/"
slugify = false
breadcrumb-root = true

[tasks.fields.x-priority]
type = { type = "object", properties = { impact = { type = "integer", minimum = 1, maximum = 10 }, confidence = { type = "number", minimum = 0, maximum = 1 }, ease = { type = "integer", minimum = 1, maximum = 10 } } }
required = "not terminal"
examples = [{ impact = 3, confidence = 0.9, ease = 6 }]

[tasks.fields.x-difficulty]
type = { type = "integer", minimum = 0, maximum = 9 }
required = "not terminal"
examples = [3]
display = [
  { when = "value < 3", value = "junior", color = "green" },
  { value = "senior", color = "red" },
]

[tasks.fields.x-kind]
type = { type = "string", enum = ["bug"] }
default = "bug"
required = true
examples = ["bug"]

[tasks.fields.x-assignee]
type = { type = "string", enum = ["@dicts.actors"] }

[tasks.fields.x-due]
type = "date"

[tasks.estimate]
units = ["hours"]
required = false
example = { hours = 2.0 }

[tasks.tags]
allowed = ["mt"]

[tasks.links]
kinds = [
  { name = "vendor", max = 2, note = "required", validate = "regex", regex = "^vendor:" },
]

[tasks.recur]
enabled = false

[tasks.comments]
policy = "warn"
allow-pattern = "^TODO"

[[tasks.waits]]
name = "locked"
run = ["bash", "-c", "exit 0"]

[[tasks.collectors]]
name = "word-count"
query = { section = "Changes", pattern = "(\\w+)", group = 1 }
returns = { type = "array", items = "string" }

[[tasks.collectors]]
name = "module"
query = { typst = "tools.typ", function = "module", field = "body" }
returns = { type = "object", properties = { module = "string", names = { type = "array", items = "string" } } }

[[tasks.collectors]]
name = "todo"
query = { ast_grep = { language = "rust", pattern = "todo!()", glob = "**/*.rs" } }
returns = { type = "array", items = "path" }

[[tasks.collectors]]
name = "priority"
query = { typst = "tools.typ", function = "priority" }
returns = { type = "integer", minimum = 0, maximum = 9 }
display = [
  { when = "value <= 2", value = "low", color = "green" },
  { when = "value <= 6", value = "normal", color = "yellow" },
  { value = "high", color = "red" },
]

[tasks.body.headers]
rules = [
  { action = "require", path = ["AS-IS"] },
  { name = "one-todo", action = "allowlist", scope = [{ match = "^Tasks$", recursive = true }], allowed = ["AS-IS", "TO-BE"], when = "true", message = "keep it short" },
]

[tasks.body.content]
rules = [
  { path = ["AS-IS"], assert = "non-empty" },
  { path = ["Changes"], assert = { words = { min = 3 } }, message = "write more" },
  { path = ["TO-BE"], assert = { words = { max = 900 } } },
  { path = ["Changes"], assert = { must-match = "^-" } },
  { path = ["AS-IS"], assert = { must-not-match = "TODO" } },
  { path = ["TO-BE"], assert = { density = { pattern = "!", max = 1, per = "paragraph" } } },
]

[[tasks.rules]]
name = "no-full-stop"
assert = 'not title.contains(regex("\\.$"))'
severity = "warn"

[[tasks.rules]]
name = "typed"
when = "status == \"wip\""
assert = "title != none"
message = "write a title"

[commits]
trailer = "Refs"
external-refs = ["Fixes"]
run = "bash scripts/check.sh"

[[commits.rules]]
name = "prose"
when = "in-range"
assert = 'not subject.contains(regex("^\\.$"))'
message = "drop the full stop"

[[on.flip]]
name = "review"
when = 'into("done")'
before = [
  { show = "done" },
  { run = "bash scripts/after.sh", gate = true, message = "fix it" },
]

[[on.add]]
name = "stamp"
when = "template == \"built-in\""
before = [
  { set = { x-kind = "bug", x-due = "2026-12-01" }, append = { tags = ["mt"] } },
  { dir = "backlog" },
]

[[on.rm]]
when = "true"
before = [{ run = ["bash", "-c", "exit 0"] }]

[[typst.local-packages]]
name = "extra"
path = "lib/extra"

[views.default]
filter = 'status == "wip"'
sort = ["derived.priority:desc"]
columns = ["title", "status"]
description = "work in progress"

[dicts.verbs]
values = ["add", "wire"]
include = ["mindtape-verbs"]
case = "exact"

[dicts.actors]
values = ["agent", "max"]

[ls]
default-view = "default"
default-sort = ["derived.priority:desc"]
date-format = "YYYY-MM-DD"
hyperlink-target = "file://{abs}"

[[ls.rules]]
name = "main"
condition = "on_branch(\"main\")"
import-views = ["default"]
"#;

#[test]
fn a_rule_with_no_severity_prints_the_level_it_reports_at() {
    let dir = tempdir_with_config(
        "[[tasks.rules]]\nname = \"no-full-stop\"\nassert = 'not title.contains(regex(\"\\\\.$\"))'\n",
    );
    // A top-level `severity` line belongs to a rule: the floor's
    // `[templates] fallback-severity` starts with `fallback-`.
    let levels = |text: &str| {
        text.lines()
            .filter(|line| line.starts_with("severity = "))
            .count()
    };

    let collected = render_effective(dir.path(), false, false).unwrap();
    assert_eq!(levels(&collected), 0, "{collected}");

    let resolved = render_effective(dir.path(), false, true).unwrap();
    assert_eq!(levels(&resolved), 1, "{resolved}");
}

/// The resolved view refuses `[[actors]]` and `[[roles]]` as unknown keys,
/// naming the file, the line and the dictionary to declare.
#[test]
fn the_resolved_view_refuses_the_actor_registry() {
    for (table, key) in [
        ("[[actors]]\nname = \"agent\"\nkind = \"llm\"\n", "actors"),
        ("[[roles]]\nname = \"maintainer\"\n", "roles"),
    ] {
        let dir = tempdir_with_config(table);
        let text = crate::diag::plain(&render_effective(dir.path(), false, true).unwrap_err());
        let expected = format!(
            "error: .mindtape/config.toml:1: unknown key: `{key}`\n\
             hint: the config schema has no `{key}`; declare a dictionary as `[dicts.{key}]`\n"
        );
        assert_eq!(text, expected);
    }
}

/// A clean dictionary-backed config still resolves, with its dictionary and no
/// registry in the output.
#[test]
fn a_dictionary_backed_config_resolves() {
    let dir = tempdir_with_config(
        "[dicts.actors]\nvalues = [\"agent\", \"max\"]\n\n\
         [tasks.fields.x-assignee]\ntype = { type = \"string\", enum = [\"@dicts.actors\"] }\n",
    );
    let text = render_effective(dir.path(), false, true).unwrap();
    assert!(
        text.contains("[dicts.actors]") && text.contains("enum = [\"@dicts.actors\"]"),
        "{text}"
    );
    assert!(
        !text.contains("[[actors]]") && !text.contains("[[roles]]"),
        "{text}"
    );
}

#[test]
fn the_resolved_output_prints_the_sections_a_layer_left_unset() {
    // `examples/minimal` sets none of these five, so the collected view drops
    // every one of them.
    let dir = tempdir_with_config("[project]\ncode = \"demo\"\n");
    let text = render_effective(dir.path(), false, true).unwrap();
    for section in [
        "[[tasks.links.kinds]]",
        "[tasks.estimate]",
        "[tasks.comments]",
        "[add]",
        "[format]",
    ] {
        assert!(text.contains(section), "{section} missing from {text}");
    }
}

/// A project holding [`RICH_CONFIG`], plus the two modules config load
/// requires to exist. One is the module its `typst` collector names, relative
/// to the root. The other is the one its pack's `check` rule names, relative
/// to the pack.
fn rich_project() -> tempfile::TempDir {
    let dir = tempdir_with_config(RICH_CONFIG);
    write_file(
        dir.path(),
        "tools.typ",
        "#let module(body) = (module: \"core\", names: (\"a\",))\n#let priority(task) = 3\n",
    );
    write_file(
        dir.path(),
        "team/pack.toml",
        "[[tasks.rules]]\nname = \"pack-check\"\ncheck = { typst = \"rules.typ\", function = \"check\" }\n",
    );
    write_file(dir.path(), "team/rules.typ", "#let check(task) = ()\n");
    dir
}

/// Each `check` rule's module as the resolved view prints it: the path a pack
/// declared, recorded at load, else the declared text, both read from `root`.
fn check_modules(config: &mindtape::Config, root: &Path) -> Vec<String> {
    config
        .tasks
        .rules
        .iter()
        .filter_map(|rule| rule.check.as_ref())
        .map(|check| {
            let path = check
                .resolved_typst()
                .map_or_else(|| root.join(&check.typst), Path::to_path_buf);
            mindtape::display_path(mindtape::relative_to(&path, root))
        })
        .collect()
}

#[test]
fn the_resolved_output_round_trips_as_a_config() {
    let dir = rich_project();
    let before = load_config(dir.path()).unwrap();

    let text = render_effective(dir.path(), false, true).unwrap();
    // Write the resolved view back as the project's own config, the way a
    // project copies it, and read it again.
    std::fs::write(mindtape::config_path(dir.path()), &text).unwrap();
    let after = load_config(dir.path()).unwrap();

    // The pack's `check.typst` still names the pack's file, now from the root.
    assert_eq!(
        check_modules(&after, dir.path()),
        check_modules(&before, dir.path()),
        "{text}"
    );
    // And the view of the re-read config is the same document.
    assert_eq!(render_effective(dir.path(), false, true).unwrap(), text);
}

#[test]
fn a_pack_declared_collector_and_dict_print_the_files_they_resolve_to() {
    let dir =
        tempdir_with_config("extends = [\"./team/pack.toml\"]\n\n[project]\ncode = \"demo\"\n");
    write_file(
        dir.path(),
        "team/pack.toml",
        "[[tasks.collectors]]\nname = \"module\"\nquery = { typst = \"collect.typ\", function = \"collect\" }\nreturns = { type = \"array\", items = \"string\" }\n\n[dicts.verbs]\npath = \"words.txt\"\n",
    );
    write_file(
        dir.path(),
        "team/collect.typ",
        "#let collect(task) = \"x\"\n",
    );
    write_file(dir.path(), "team/words.txt", "add\n");

    // The collected view keeps the layer text, which is what a config holds.
    let collected = render_effective(dir.path(), false, false).unwrap();
    assert!(collected.contains("typst = \"collect.typ\""), "{collected}");

    let text = render_effective(dir.path(), false, true).unwrap();
    for expected in ["typst = \"team/collect.typ\"", "path = \"team/words.txt\""] {
        assert!(text.contains(expected), "{expected} missing from {text}");
    }
}

/// The `values` a dictionary reference resolves to read back through both
/// views. `RICH_CONFIG` carries one such field.
#[test]
fn the_resolved_json_mirrors_the_resolved_toml() {
    let dir = rich_project();

    let toml_text = render_effective(dir.path(), false, true).unwrap();
    let json_text = render_effective(dir.path(), true, true).unwrap();

    let from_toml = parse_config(&toml_text).unwrap();
    let json_value: serde_json::Value = serde_json::from_str(&json_text).unwrap();
    assert_eq!(from_toml, super::tests::config_from_json(&json_value));
}

#[test]
fn the_resolved_output_omits_the_layer_only_keys() {
    let dir = tempdir_with_config(
        "extends = [\"mindtape:tasks\"]\ndisable = [\"start-title-with-verb\"]\n",
    );

    let text = render_effective(dir.path(), false, true).unwrap();
    assert!(!text.contains("extends"), "{text}");
    assert!(!text.contains("disable"), "{text}");

    let reparsed = parse_config(&text).unwrap();
    assert!(reparsed.extends.is_empty());
    assert!(reparsed.disable.is_empty());
    assert!(
        reparsed
            .tasks
            .rules
            .iter()
            .all(|rule| rule.name.as_deref() != Some("start-title-with-verb")),
        "a disabled rule stays out, rather than printing and re-enabling"
    );
}
