#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Compile a Typst query once and call it per task",
  x-kind: "feat",
  x-priority: (
    impact: 5,
    confidence: 0.95,
    ease: 6,
  ),
  x-difficulty: 3,
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: done(2026, 12, 13),
)

== AS-IS

`evalexpr` parses every expression `mt` reads. A project's own Typst arrives only one fresh world per task.

+ Run `mt ls 'terminal'`. The expression goes to `Filter::parse` (`crates/mindtape/src/filter/mod.rs:164`), whose vocabulary Rust enumerates word by word.
+ Run `mt check` on a project with `[[tasks.rules]] check = { typst, function, field }`. Each task evaluates in its own world (`crates/mindtape/src/rules/typst.rs`), 164 µs per task measured on 1,269 tasks.
+ 🔴 No command evaluates one Typst expression against a whole set. The route needed a throwaway spike (`/tmp/query_spike.rs.bak`), which took 4.3 µs per task once compiled.

== TO-BE

- 🟢 `Compiled` holds one Typst world whose main source is the expression wrapped in a function, one engine, and the function's own value. `call(&[Value])` runs it as often as asked without parsing the source again.
- 🟢 A compile or runtime diagnostic becomes `ExprError` with the message, Typst's hint, and the line and column inside the string the author wrote, not inside the wrapper.
- 🟢 The wrapper binds the caller's parameter names as `let`, so an unknown name is a compile error at the character that spells it.

```rust
let mut query = Compiled::new("rate * 2", &["rate"])?;
assert_eq!(query.call(&[7.into()])?, 14.into());
assert_eq!(query.call(&[21.into()])?, 42.into());
```

== Changes

- `crates/mindtape/src/expr/compiled_tests.rs`: the red test first, two calls answered from one compile, then an unknown name on line 3 of a three-line body, then `1 / 0` answering an error rather than a panic.
- `crates/mindtape/src/expr/compiled.rs`: `Compiled::new`, `Compiled::call`, the wrapper, and the span offset that turns a wrapper span into a line and column of the author's string.
- `crates/mindtape/src/expr/error.rs`: `ExprError` carrying message, hint, line and column.
- `crates/mindtape/src/expr/mod.rs` and `crates/mindtape/src/lib.rs`: the module, private to the crate.
- `crates/mindtape/Cargo.toml`: `typst-eval = "0.15"`, already pinned in `Cargo.lock` under `typst-harvest`, so no second Typst crate arrives.

== Alternatives

- Keep `evalexpr` and grow its vocabulary: every new function is Rust, which is the thing this migration removes.
- Evaluate a fresh Typst world per task, as `[[tasks.rules]]` does: 164 µs per task, 207 ms over this repo's set, 38 times the route this task builds.
- Hand the query to Typst's `eval` without a wrapper: the source has no way to name its inputs, so every field would be a string lookup in a dict.

== Out of scope

- Only tests read `Compiled`. The task value and the field bindings are the next task.
- `evalexpr` stays until every surface speaks Typst.

== Dogfood

Every filter in this repo's config and backlog eventually compiles through `Compiled`. This task proves the route on numbers before a field arrives.

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a project's rule runs as the project's own Typst instead of a vocabulary Rust enumerates].
+ #Helps(adopter, to: beat-markdown)[because a misspelled name becomes a compile error pointing at the character].
+ #Helps(adopter, to: explain-itself)[because the error reports the line and column inside the string the author wrote].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, adopt-in-one-line, keep-plain-files, keep-changes-safe, match-docs-to-code, break-rather-than-hoard).
