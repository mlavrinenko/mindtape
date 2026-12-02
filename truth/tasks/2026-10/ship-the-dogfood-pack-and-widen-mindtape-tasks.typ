#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Ship the dogfood pack and widen mindtape:tasks",
  x-kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.7,
    ease: 6,
  ),
  difficulty: 4,
  tags: ("mt", "gating"),
  estimate: (src-files: 4),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: neutral,
      cheap-adoption: helps[`mindtape:tasks` brings the `kind` field its own rules read, and the Dogfood section adopts in one line],
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: neutral,
      docs-match-code: neutral,
    ),
  ),
  assignee: "agent",
  status: done(2026, 10, 26),
  links: parent("share-config-between-projects-through-packs.typ")
    + depends-on("ship-the-tweaks-and-commits-packs.typ"),
)

== AS-IS

+ Extend `mindtape:tasks` in a project with no `[tasks.fields.kind]`.
+ 🔴 The pack's `environment-for-fix` and its siblings read `kind`, which the pack doesn't declare. Each project then copies `[tasks.fields.kind]`, and fifteen copy `[tasks.comments]` as well.
+ 🔴 `one-dogfood-section`, `dogfood-after-out-of-scope`, `dogfood-non-empty`, `dogfood-word-cap` and the `section-allowlist` override that admits Dogfood sit by hand in this repo, and six projects copy them.


== TO-BE

```toml
extends = ["mindtape:tasks", "mindtape:dogfood"]
```

- 🟢 `mindtape:tasks` declares `[tasks.fields.kind]` with `feat`, `fix`, `refactor`, `docs`, `test`, `dev` and `milestone`, `required = "!terminal"` and `example = "test"`, the one kind whose open task needs no section of its own, so `mt check` can file a generic template with it, and `[tasks.comments]` with `policy = "forbid"`.
- 🟢 `mindtape:dogfood` holds the four Dogfood rules and a `section-allowlist` that admits Dogfood. Listed after `mindtape:tasks`, it replaces that pack's allowlist by name.
- 🟢 A test fails when the dogfood allowlist differs from the tasks pack's by anything but `Dogfood`, so the two can't drift.


== Changes

- `crates/mindtape/src/config/packs_tests_dogfood.rs` (new, since `packs_tests.rs` nears its cap), `crates/mindtape-cli/tests/it/tasks_pack_kind_e2e.rs` (new): the red tests first: `kind` resolves from the pack alone, the Dogfood allowlist replaces the tasks pack's, and the drift check.
- `crates/mindtape/src/packs/tasks.toml`: the two keys.
- `crates/mindtape/src/packs/dogfood.toml` (new): the pack.
- `crates/mindtape/src/config/pack_registry.rs`, `Justfile`: register it, and add it to `TOML_FMT_PATHS`.
- `examples/api-service/.mindtape/config.toml`, `crates/mindtape-cli/tests/it/open_questions_e2e.rs`: the fixtures that extend the pack allow their `docs:` comments and give an open task a `kind`.
- `.mindtape/config.toml`: extend `mindtape:dogfood` and drop the Dogfood rules, the allowlist override, `[tasks.fields.kind]` and `[tasks.comments]`.
- `www/content/packs.typ`, `www/generate-examples.sh`: both packs, with the allowlist example sliced from the pack file.
- `CHANGELOG.md`: an entry under `[Unreleased]`.


== Alternatives

- The Dogfood rules inside `mindtape:tasks`: Dogfood is this practice's own check on its tool, which a project using `mt` alone has no use for.
- Let one allowlist rule extend another: the `allowed` key of the allowlist is an array, which replaces whole. A second mechanism for one pair of packs costs more than a test.


== Out of scope

- The `goals` rule: its check file and goal lists belong to each project.


== Dogfood

This repo's Dogfood rules come from `mindtape:dogfood`, and every open task still passes `mt check`.

