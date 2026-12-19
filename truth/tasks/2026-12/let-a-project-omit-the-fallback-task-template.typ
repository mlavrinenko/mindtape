#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "ux-change",
  title: "Offer the built-in template only when a project has none",
  x-assignee: "max",
  tags: ("found",),
  links: (
    (task: "rebuild-the-filing-templates.typ", kind: "surfaced-by", note: none),
  ),
  status: accepted(2026, 12, 19),
)

== AS-IS

Our project supplies three filing templates and names its own default. `mt templates` still offers a fourth form, `task`, and `mt check` warns that this extra form cannot meet our rules.

== TO-BE

List, use and check only the project and pack templates. If neither supplies a template, keep the one-slot starter as the default. Proposed name for the starter: `built-in` instead of `task`, so it is distinct from a project's `task.typ`.

When a project or pack supplies templates, `mt add` without `--template` requires `[templates] default` to name an available form. With no valid default, refuse and explain how to choose one. Never assume `task.typ` or pick the only available form. An explicit request for a missing template also fails without bringing back the starter.

The `minimal` project still files a task without setup:

```json
[["templates"], ["add", "Document the setup"], ["check"]]
```
#label("examples/minimal/cases/built-in-template/args.json")

```text
built-in  1 slot   default
wrote tasks/document-the-setup.typ (f3a)
next: mt eval f3a
ok: 6 tasks
```
#label("examples/minimal/cases/built-in-template/stdout.txt")

`derived-tags` names `incident` as its only form and its default. The template sits outside both task roots.

```toml
#:schema ../../../schema/config.schema.json
# A repo with one task root per service. mt tags each task with the name of
# its root and the folders between the root and the file, so a task filed
# under api/tasks/auth/ matches `"auth" in tags` with no tag written in it.
# /derived-tags/ shows the slice below and the tags mt derives from it.

# Resolve @local/mindtape from this checkout's lib/, so `just check-examples`
# checks the fixture against the prelude it ships with.
[[typst.local-packages]]
name = "mindtape"
path = "../../lib"

# docs:slice derived-tags/roots
[[tasks.roots]]
path = "api/tasks"
name = "api"

[[tasks.roots]]
path = "web/tasks"
name = "web"

[tasks.derive-tags]
enabled = true
collect = ["segments", "breadcrumbs"]
# docs:end

[[tasks.status]]
value = "todo"

[[tasks.status]]
value = "wip"

[[tasks.status]]
value = "done"
terminal = true

[templates]
dirs = ["tasks"]
default = "incident"
```
#label("examples/derived-tags/.mindtape/config.toml")

```typ
#import "@local/mindtape:0.5.0": *

#show: task.with(title: slot("title", example: "Track duplicate invoice retries"))

= Symptom

#slot("symptom", example: "A retry can charge the same invoice twice.")
```
#label("examples/derived-tags/tasks/incident.typ")

```json
[
  ["templates"],
  ["add", "Track duplicate invoice retries", "--set", "symptom=A retry can charge the same invoice twice."],
  ["check"]
]
```
#label("examples/derived-tags/cases/incident-template/args.json")

```text
incident  2 slots   default
wrote api/tasks/track-duplicate-invoice-retries.typ (0wt)
next: mt eval 0wt
ok: 5 tasks
```
#label("examples/derived-tags/cases/incident-template/stdout.txt")

`typed-choice` has a `task.typ` but lacks an explicit default. Even with every slot filled, `mt add` asks which form to use:

```json
[["templates"], ["add", "Document the choices", "--set", "x-points=3"]]
```
#label("examples/typed-choice/cases/no-template-default/args.json")

```text
own-slot  2 slots
task      1 slot
```
#label("examples/typed-choice/cases/no-template-default/stdout.txt")

```text
error: no default template configured
hint: run mt templates, then pass --template or set [templates] default
```
#label("examples/typed-choice/cases/no-template-default/stderr.txt")

```text
0
2
```
#label("examples/typed-choice/cases/no-template-default/status.txt")

== Goals

+ #Helps(adopter, to: keep-the-engine-agnostic)[because a project exposes only the forms it and its packs supply].
+ #Helps(adopter, to: explain-itself)[because a missing default tells the filer how to choose a form].
+ #Neutral(9).

