#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Check the resolved config against the schema",
  x-kind: "fix",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "stateful"),
  assignee: "agent",
  status: proposed(2026, 12, 4),
)

== AS-IS

The resolved view prints the merged table without validating it against the config schema.

+ 🔴 `crates/mindtape-cli/src/cmd/config.rs` prints the merged table, and `mt config show --resolved` exits 0 for an unknown key.
+ 🔴 `mt ls` refuses an unknown key through `deny_unknown_fields`, but `mt config show --resolved` doesn't build the typed config, so it doesn't.
+ 🔴 A project sees a key in `--resolved` that has no effect.

```
$ mt config show --resolved | grep -c '^\[\[actors\]\]'
1
```

== Environment

- `mt` built from `main` at `8bdc7c53`, on Linux.
- A project whose `.mindtape/config.toml` declares `[[actors]]`.

== TO-BE

- 🟢 `mt config show --resolved` validates the resolved table against the config schema before printing.
- 🟢 An unknown key fails with the file, line and key, and a hint to the nearest known key.
- 🟢 `[[actors]]` and `[[roles]]` fail once the registry cut removes them.
- 🟢 The check reads the same schema `mt schema` writes. A new key doesn't need a second list.

```
$ mt config show --resolved
error: .mindtape/config.toml:1: unknown key: `actors`
hint: the config schema has no `actors`; declare a dictionary as `[dicts.actors]`
```

== Changes

- `crates/mindtape-cli/src/cmd/config.rs`: deserialize the resolved table into `Config` before printing, and report the error.
- `crates/mindtape/src/config/layers.rs`: expose the typed build for the resolved view, or reuse `build_typed`.
- `crates/mindtape-cli/src/cmd/config_tests.rs`: cover an unknown key and a known one.
- `www/content/config.typ`: document the refusal.

== Rollback

Revert the commit. `mt config show --resolved` prints an unknown key again.

== Out of scope

- The registry cut. A separate task removes `[[actors]]` and `[[roles]]`.
- A schema check for `mt config show` without `--resolved`. The raw view keeps printing what the layers declare.

== Dogfood

The product owner ruled that a resolved view promises one thing. Every key it prints is a key the config reads. An unknown key is a refusal, not a line.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a resolved view prints only keys the config reads].
+ #Helps(maintainer, to: match-docs-to-code)[the schema and the resolved view agree].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).
