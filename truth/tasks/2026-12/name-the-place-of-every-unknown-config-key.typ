#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Name the place of every unknown config key",
  x-kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  tags: ("mt", "cli", "stateless"),
  x-assignee: "agent",
  status: proposed(2026, 12, 4),
)

== AS-IS

The resolved view locates only the first unknown config key, and that key can sit later in the file.

+ Write a `.mindtape/config.toml` with `[x]` on line 4 and `[taskz]` on line 7.
+ Run `mt config show --resolved`.
+ 🔴 Only `taskz` carries a file and line, and it prints first, because the merged table sorts keys. `x` prints with no place:

```
$ mt config show --resolved
error: .mindtape/config.toml:7: unknown key: `taskz`
hint: did you mean tasks?
error: unknown key: `x`
hint: the config schema has no `x`; declare a dictionary as `[dicts.x]`
```


== Environment

- `mt` built from `main` at `2b6f9870`, on Linux.


== TO-BE

- 🟢 Every unknown key prints its own file and line, whatever its order in the merged table.

```
$ mt config show --resolved
error: .mindtape/config.toml:7: unknown key: `taskz`
hint: did you mean tasks?
error: .mindtape/config.toml:4: unknown key: `x`
hint: the config schema has no `x`; declare a dictionary as `[dicts.x]`
```

- 🟢 A nested key and an array-entry key keep their own place too.
- 🟢 A config with one unknown key prints the same text it prints today.


== Changes

- `crates/mindtape/src/config/resolved_tests.rs`: the red test first, two unknown keys at different lines both carrying their place.
- `crates/mindtape/src/config/error.rs`: carry a place per problem rather than one for the error.
- `crates/mindtape/src/config/resolved.rs`: attach each unknown key's place.
- `crates/mindtape-cli/src/diag/from_lib.rs`: render every problem's place.
- `crates/mindtape-cli/src/diag/from_lib_tests.rs`: the CLI rendering, first.
- `crates/mindtape-cli/tests/it/config_show_e2e.rs`: two unknown keys located end to end.
- `www/content/config.typ`: state that every unknown key carries its file and line.
- `CHANGELOG.md`: the announcement.


== Out of scope

- The schema walk, the nearest-match hints and the raw `mt config show` view. This task changes where a refusal points, not which keys it refuses.
- A source-order guarantee. The order may stay the merged table's.


== Dogfood

This repo's `mt config show --resolved` locates every stale key in the four config layers it merges.


== Goals

+ #Helps(adopter, to: explain-itself)[a refusal states the line to fix, even when more than one key is wrong].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).

