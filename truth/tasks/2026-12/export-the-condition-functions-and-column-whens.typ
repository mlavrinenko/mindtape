#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Export the condition functions and the column `when`s",
  x-kind: "docs",
  priority: ice(
    impact: 4,
    confidence: 0.95,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("www", "docs", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 5),
)

== AS-IS

Two docs tables restate a Rust registry, and nothing fails when the two drift.

+ Add a predicate to `crates/mindtape/src/filter/condition.rs:166` and run `just docs::check`.
+ 🔴 It passes. `www/content/conditions.typ:36-63` still lists the twelve rows it listed before, and no gate reads either side.
+ 🔴 `www/content/columns.typ:81-85` spells out eleven built-in `when` expressions by hand. `crates/mindtape/src/config/defaults.toml:147-206` is the table they restate, and a change there reaches no page.

The condition language has no registry to read. `predicate()` and `value()` are two `match` arms over string literals, so the set of names exists only as code.

== TO-BE

- 🟢 `mt _cli --json` carries `condition_functions`: every name the condition grammar accepts, its arity, and whether it yields a bool or a value.
- 🟢 `mt _cli --json` carries `ls_column_whens`: each built-in column with the `when` expression `defaults.toml` gives it.
- 🟢 `/conditions/` renders its function table from the first, and `/columns/` renders the built-in expressions from the second.
- 🟢 `docs::facts` fails when a name in either registry has no row on its page, and when a row names something the registry doesn't carry.

```
$ jq -r '.condition_functions[] | "\(.name) \(.kind)"' www/generated/condition-functions.json
on_branch bool
tty bool
stdin_tty bool
env value
weekday value
now value
format value
nonempty bool
contested bool
named bool
blocked bool
```

== Source of truth

- `crates/mindtape/src/filter/condition.rs`: the `FUNCTIONS` table the two `match` arms read.
- `crates/mindtape/src/config/defaults.toml`: the embedded floor's `[ls.columns]` entries.
- `www/generated/condition-functions.json` and `www/generated/ls-column-whens.json`: the two slices the pages read.

== Changes

- `crates/mindtape/src/filter/condition.rs`: a `FUNCTIONS` table beside the two `match` arms, each entry a name, an `Arity` and a `ConditionKind` (`Bool` or `Value`), and a `functions()` accessor. The arms read the table's names, so a name cannot exist in one and not the other.
- `crates/mindtape/src/config/ls_columns.rs`: `builtin_whens()`, reading the embedded floor's `[ls.columns]` entries in `LS_COLUMNS` order.
- `crates/mindtape-cli/src/cli/tree_json.rs`: the two keys, beside `filter_functions` and `link_kinds`.
- `crates/mindtape-cli/src/cli/tree_json_tests.rs`: each key carries every registry entry.
- `www/generate-facts.sh`: `condition-functions.json` and `ls-column-whens.json`, sliced off `cli.json`.
- `www/utils/condition-function-notes.typ`: one note per function, the sentence the table's second column carries.
- `www/content/conditions.typ`: the table renders from the fact and the notes.
- `www/content/columns.typ`: the built-in expressions render from the fact.
- `.just/scripts/check-doc-facts.sh`: two arms, each a set difference in both directions.

== Out of scope

- The filter language's own registry. `filter_functions` already carries it, and `docs::facts` already reads it.
- A `when` a project writes. Only the embedded floor is a fact. A project's own expression is its own text.

== Dogfood

This repo's `/conditions/` and `/columns/` pages are the two the task fixes, and `just check` runs both arms on every commit.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[both tables render the registry the code dispatches, and a gate fails when either side gains a name].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
