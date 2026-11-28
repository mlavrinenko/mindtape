#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Hold the mt set page to the field list it restates",
  kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 1,
  links: (
    (
      task: "write-an-x-field-with-mt-set.typ",
      kind: "surfaced-by",
      note: none,
    ),
  ),
  tags: ("found", "www", "stateless"),
  assignee: "agent",
  status: proposed(2026, 11, 29),
)

== AS-IS

A finding records one fact about one path, with the evidence that shows it.

+ Adding the declared `x-` fields to `mt set`, and looking for the page that restates its field list
+ 🔴 #raw("www/content/cli/set.typ"): the page restates the nine core fields `mt set` writes, and no group in `.config/outdatty.yaml` holds it as a dependent

```
$ grep -n "cli/set.typ" .config/outdatty.yaml
$ sed -n "5,8p" www/content/cli/set.typ
`mt set` writes the core fields with an unambiguous literal: `title`,
`priority`, `difficulty`, `kind`, `assignee`, `waits-on`, `tags`, `due` and
`start`.
```

== TO-BE

- 🟢 `cli-set-docs` lists `www/content/cli/set.typ` as a dependent, so editing `cmd/set.rs` fails `just outdatty check` until someone reviews the page.
- 🟢 The page lists the `x-` fields a project declares beside the core ones.

```
$ just outdatty check
[ stale ]  cli-set-docs
    source changed:    crates/mindtape-cli/src/cmd/set.rs
    review dependent:  www/content/cli/set.typ
```

== Changes

- `.config/outdatty.yaml`: add `www/content/cli/set.typ` to `cli-set-docs`'s dependents.
- `www/content/cli/set.typ`: name the declared `x-` fields, and run `just outdatty update cli-set-docs`.

== Out of scope

- The other CLI pages. Each gets its own finding when its own source changes.
- `www/content/cli/add.typ`, which restates `mt add --set` and belongs to the add leaf.

== Dogfood

This repo declares only `x-goals`, a record. The page gains one sentence, and the gate then holds it.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the page cannot drift from the field list it restates].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
