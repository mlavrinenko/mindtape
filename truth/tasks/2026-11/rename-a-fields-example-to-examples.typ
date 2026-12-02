#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rename a field's example to examples",
  x-kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("stateless",),
  assignee: "agent",
  status: done(2026, 12, 1),
)

== AS-IS

A field's example value sits under a singular key, and JSON Schema spells it plural.

+ Declare `[tasks.fields.x-machine] example = "alpa"`.
+ 🔴 The key is `example`, and JSON Schema's annotation is `examples`, an array.
+ A project that knows JSON Schema writes `examples` and gets a refusal for a key the standard defines.

```
$ mt check
error: .mindtape/config.toml:5:1: can't parse config: unknown field `examples`, expected one of `type`, `noun`, `default`, `required`, `values-when`, `multiple`, `values`, `example`
```

== Environment

- `mt` built from `main` at `5460c871`, on Linux.
- A scratch project declaring `[tasks.fields.x-machine] examples = ["alpa"]`.

== TO-BE

- 🟢 `examples = ["alpa"]` is the one spelling.
- 🟢 `mt` refuses `example` with a hint naming `examples`.
- 🟢 `mt check` still files a spliced slot with the first example.

```
$ mt check
error: .mindtape/config.toml:5: tasks.fields.x-machine.example: `example` is gone
hint: write `examples`, a list of example values
```

== Changes

- `crates/mindtape/src/config/tasks.rs`: `example` becomes `examples`, a `Vec<FieldLiteral>`, and `FieldExample` goes.
- `crates/mindtape/src/config/tasks.rs`: a serde-only `example` field carries the refusal, as `multiple` does.
- `crates/mindtape/src/config/field_names.rs`: `literals()` reads `examples`, `example_problem` goes, and `retired_problems` carries the three retired keys.
- `crates/mindtape/src/model/field_descriptor.rs`: `example` reads the first entry.
- `schema/config.schema.json` and `schema/output/config-show/4.schema.json`: the key moves.
- `crates/mindtape-cli/src/cmd/schema/registry.rs`: `config-show` to v4, since `read-a-fields-allowed-values-from-enum` took v3.
- `crates/mindtape/src/packs/tasks.toml`: the `kind` field's `example`.
- `examples/typed-choice/.mindtape/config.toml`: the `x-points` field's `example`.
- `crates/mindtape/src/template/check.rs`: the unfillable-slot refusal names `examples`.
- `www/content/config.typ` and `www/content/templates.typ`: the `example` text.
- `CHANGELOG.md`: one `[Unreleased] / Changed` entry.
- `.config/crap-baseline.json`, `.config/jscpd-baseline.json`, `.config/jscpd-baseline-reasons.json` and `.config/jscpd-repeats-baseline.json`: re-minted.

== Out of scope

- `[tasks.priority]`, `[tasks.difficulty]`, `[tasks.estimate]` and `[tasks.assignee]`. Each `example` fills one value, so it stays singular. The sites are `.mindtape/config.toml:125,134,258` and `crates/mindtape/src/packs/ice.toml:20`.
- `default`. It stays a single value, because `mt add` fills one.

== Dogfood

The pack `mindtape:tasks` carries `[tasks.fields.kind] examples`, so `mt check` proves the rename on the config this repo extends.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project writes the standard annotation, not a `mt` one beside it].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
