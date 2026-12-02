#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Accept external refs in the commit trailer",
  x-kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.9,
    ease: 5,
  ),
  difficulty: 4,
  tags: ("mt", "gating", "stateless"),
  estimate: (src-files: 5),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: neutral,
      cheap-adoption: helps[a repo that tracks work elsewhere keeps `Refs:` as its one trailer and files no mirror task.],
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: neutral,
      docs-match-code: helps[the schema and commit-message docs state the external patterns and the accepted separators.],
    ),
  ),
  assignee: "agent",
  status: done(
    2026,
    11,
    3,
  )[external refs and split trailers accepted. Touches and task scope read task refs only],
)

== AS-IS

+ A repo tracks work outside mindtape, such as `Redmine` issue `r#45782`.
+ It sets `[commits] trailer = "Refs"` and writes `Refs: r#45782`.
+ 🔴 `mt check --commit-msg` refuses the message, and no config key says the value is an external ref.

```
$ mt check --commit-msg msg.txt
error: msg.txt:3: Refs: `r#45782` names no task
```


== TO-BE

- 🟢 `[commits] external-refs` takes regexes. A token that references a task is a task ref. A token matching one of the regexes is an external ref. The parser refuses any other token as today.
- 🟢 A commit may reference both kinds, and `has(refs)` is true when it references either.
- 🟢 One trailer line may hold more than one ref split on commas or whitespace. Repeated `Refs:` lines work too.
- 🟢 `touches()` indexes task refs only, and a `scope = "task"` rule skips external refs.

```toml
[commits]
trailer = "Refs"
external-refs = ["^r#[0-9]+$", "^[A-Z][A-Z0-9]+-[0-9]+$"]
```

```text
Refs: redesign r#45782
Refs: redesign, r#45782
Refs: redesign
Refs: r#45782
```


== Changes

- `crates/mindtape/src/commit/tests.rs`, `trailer_tests.rs`: red tests first for a stem, an external ref, both, comma, space, repeated lines and the quote escape.
- `crates/mindtape/src/config/commits.rs`: `external-refs`, its schema description and load-time regex validation.
- `crates/mindtape/src/commit/trailer.rs`: split a trailer value on commas and whitespace, with the quote and backslash escapes, and compile the external patterns.
- `crates/mindtape/src/commit/mod.rs`: classify every token, and keep external refs out of the task lookup.
- `crates/mindtape/src/commit/refs.rs`: `touches()` splits the same way and indexes task refs only.
- `crates/mindtape-cli/src/cmd/check/range.rs`: tip rules read task refs only.
- `crates/mindtape-cli/tests/it/commit_msg_e2e.rs`: the end-to-end check for all three forms.
- `www/content/config.typ`, `www/content/commit-rules.typ`, `docs/src/contributing/commit-messages.typ`, `schema/config.schema.json`, `CHANGELOG.md`: the key, the forms and the one-line escape for a ref containing a separator.


== Alternatives

- A separate `External-Refs:` trailer: it forces a second header and breaks the one-trailer habit.
- Split on `;`, `/`, `&` and `and` like Python Semantic Release: those characters occur in URLs and paths, so the split would corrupt refs.
- Accept any unknown value: a typo in a task stem would pass, and the rule that a commit references its work would stop meaning anything.


== Out of scope

- Closing keywords such as `Closes` or `Fixes` stay out. `mt` reads only its configured trailer.
- Resolving an external ref against its tracker stays out. The value stays opaque.
- Separator characters beyond comma and whitespace.


== Dogfood

This repo's `[commits] external-refs` stays empty, so every `Refs:` still names a task. The docs example shows a repo that adds `^r#[0-9]+$`.

