#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "List a declared field on the filters page",
  kind: "fix",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 3,
  tags: ("mt", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 2),
)

== AS-IS

The `/filters/` page reads a declared field as one that doesn't sort.

+ 🔴 `www/generate-facts.sh:180` builds `filter-fields.json` from `FIELDS` in `crates/mindtape/src/model/fields.rs`, which lists the core fields alone.
+ 🔴 `www/utils/filter-field-notes.typ:22` carries a note for `kind`, and the page reads a note with no registry entry as a filter-only field.

```
$ mt ls --sort kind
SLUG#  STATUS    TITLE    FILE
0b0    proposed  A thing  tasks/a.typ
```

`--sort kind` works. `www/generated/filter-fields.json` doesn't hold a `kind` entry, and the page reads that absence as a field that doesn't sort.

== Environment

- `mt` built from `main` at `b3d4c0d9`, on Linux.
- A project declaring `[tasks.fields.kind]` with an enum.

== TO-BE

- 🟢 The registry lists every field a filter reads, the core ones and the declared ones.
- 🟢 The `/filters/` page reads `kind` as a field that sorts.
- 🟢 A project that declares `x-team` reads it on the page too.

```
$ jq -r '.fields[] | select(.name == "kind") | .sortable' www/generated/filter-fields.json
true
```

== Changes

- `www/generate-facts.sh`: add each declared field to the registry.
- `www/utils/filter-field-notes.typ`: `kind` reads as a declared field.

== Out of scope

- The `kind` retirement. `drop-the-kind-special-cases` carries the readers.

== Dogfood

The product owner ruled that docs match the code, and that a page generated from a source must not contradict the command it describes.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the page reads the same registry the command does].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
