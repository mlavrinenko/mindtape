#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Gate a schema edit against its major version",
  x-kind: "feat",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 2),
)

== AS-IS

The check compares the generated schema to the committed file and says nothing about the change.

+ 🔴 `crates/mindtape-cli/src/cmd/schema/mod.rs` writes or checks the current version file, and the check passes at any version.
+ 🔴 `remove-kind-from-the-rust-core` overwrote `schema/output/eval/1.schema.json` and `set-ls/1.schema.json` in place, and only a reviewer caught the missing bump.
+ 🔴 A gate that compares the schema at `HEAD` with the schema in the tree doesn't exist.

```
$ git show --stat 1d1ed75a -- schema/output
 schema/output/eval/1.schema.json   | 7 -------
 schema/output/set-ls/1.schema.json | 7 -------
```

A breaking edit passes `mt schema --check`.

== TO-BE

- 🟢 A breaking schema edit fails unless the commit adds a new version and leaves the old version file untouched.
- 🟢 A compatible edit passes in place on the current version, and a version bump with a compatible edit fails.
- 🟢 The gate runs in `just check` and compares a resolved base ref with the tree. The local default is `HEAD`. CI passes the merge base.
- 🟢 The gate runs uncached. Its input is a git ref that `mmz` cannot hash, and `just check` calls it directly.
- 🟢 The gate states the output and the breaking key. The author then knows to bump or to narrow the change.
- 🟢 The policy and the compatibility rules live in `docs/contributing/gates.md` and `www/content/schema.typ`.

```
$ just check
==> just schema-compat failed
schema-compat: ls/1 lost property `kind`; bump the version and leave ls/1
```

== Changes

- `.just/scripts/schema-compat.sh` and `.just/scripts/schema-compat.jq`: the diff and the compatibility rules. Resolve `$ref` into `$defs` with a visited set, and compare a new version to the highest prior version at the base ref.
- `Justfile`, `.just/lint.just`, `.mmz/config.yaml`, `.config/outdatty.yaml` and `.github/workflows/ci.yml`: add a private `schema-compat` recipe and call it from `_check-build`. Run it uncached and pass the CI base ref. Because `_check-build` runs in parallel, run `./target/debug/mt schema --check` at the start of `schema-compat.sh`, or add a serial stage after `_check-build`.
- `docs/src/contributing/gates.typ`: the rule, the compatibility subset, and the escape hatch. Regenerate `docs/contributing/gates.md`.
- `www/content/schema.typ`: the version contract points at the gate.
- `crates/mindtape-cli/tests/` and fixtures: a breaking removal, an optional addition, a narrowed type, a new version with an untouched old file, and a compatible edit under a bumped version.

== Alternatives

- A Python checker: rejected. The repo keeps one tooling language and one shell language.
- A Rust check in `mindtape-cli`: the schema types are here, but the gate must read `HEAD`, and a cargo test in the pre-commit path costs more than jq.
- A review rule with no gate: `remove-kind-from-the-rust-core` shows the review can miss it.
- `mt schema --check --against <ref>`: a user-facing flag and the same logic in the binary. The repo gate keeps its logic out of the CLI.

== Out of scope

- A release that freezes the current version. The release task carries it.
- A schema change that is breaking but intentional. The author bumps the version, and the gate allows it.

== Dogfood

The product owner ruled that a schema version tracks a breaking change, and a compatible edit stays in place. `remove-kind-from-the-rust-core` bumped four outputs because `kind` left the record. The gate should have required that bump, rather than a reviewer.

== Goals

+ #Helps(maintainer, to: keep-changes-safe)[a schema break cannot land at the old version].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, match-docs-to-code).
