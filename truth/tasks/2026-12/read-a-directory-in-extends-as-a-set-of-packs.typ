#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Read a directory in `extends` as a set of packs",
  x-kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.9,
    ease: 8,
  ),
  difficulty: 3,
  tags: ("mt", "cli", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 2),
)

== AS-IS

A project that splits its config into focused files lists every one of them in `extends`.

+ Run `mt check` in a project whose `.mindtape/config.toml` is `extends = ["./.mindtape/config.d"]` and whose `config.d/` holds `statuses.toml`, `fields.toml` and `rules.toml`, and no `pack.toml`.
+ 🔴 It prints `error: .mindtape/config.toml:1: extends: pack not found: '<project>/.mindtape/config.d/pack.toml'`, so `extends` can't read a folder of chunks.

== TO-BE

- 🟢 `extends = ["./.mindtape/config.d"]` reads every `*.toml` file in the folder, sorted bytewise by file name and case-sensitive, each as a pack with its own origin.
- 🟢 A folder holding `pack.toml` keeps today's meaning: one pack, `pack.toml` only.
- 🟢 `mt` refuses a folder that holds neither `pack.toml` nor a `*.toml`, and names the folder.
- 🟢 Adding a chunk means dropping a file in the folder. `config.toml` stays as it is.
- 🟢 A chunk folder doesn't add `templates/`. A folder pack with templates still needs `pack.toml`.
- 🟢 `mt` refuses `with` on a chunk folder, even when the folder holds one `*.toml`. A chunk sets its parameter defaults in its own `[params]`.

```
$ cat .mindtape/config.toml
extends = ["./.mindtape/config.d"]
$ ls .mindtape/config.d
fields.toml  rules.toml  statuses.toml
```

== Changes

- `crates/mindtape/src/config/pack_resolve.rs`: `resolve_pack` returns `ResolvedEntry { packs, chunk_dir }`. A `pack.toml` folder yields one `PackOrigin::Dir` pack. A chunk folder yields one `PackOrigin::Path` pack per `*.toml` file, sorted bytewise by file name and case-sensitive. An empty chunk folder errors as `extends: pack directory holds no packs: <folder>`. `refuse_ambiguous` runs first.
- `crates/mindtape/src/config/packs.rs`: `fold_layer_packs` folds the entry's packs in order. `PackLayer::add` keeps its duplicate and conflict errors. It reads `chunk_dir`, not `packs.len()`: `with` applies to every other entry, and a chunk folder refuses it by name.
- `crates/mindtape/src/config/packs_tests_extends.rs`: tests: two chunks fold in sorted order, and a same-named rule resolves there. `A.toml` sorts before `a.toml`. A one-chunk folder refuses `with`. Without `with`, it loads. `pack.toml` hides other chunks. An empty folder errors by name. A chunk with a denied key errors by file. Two chunks that set one key differently conflict unless the layer settles it. A chunk folder's `templates/` doesn't join `templates.dirs`.
- `www/content/packs.typ`: the chunk-folder form beside the `pack.toml` form: bytewise order, the `pack.toml` takeover, templates only for `pack.toml` folders, and the refusal by name, with `#terminal("packs-dir-chunks")` and `#terminal("packs-dir-empty")`.
- `www/generate-packs.sh`: capture `packs-dir-chunks` from a scratch `config.d/` with two chunks: `find` lists them, and `mt config show --json` shows both rules in order. Capture `packs-dir-empty` from an empty `config.d/` with `capture --exit 1 --expect 'pack directory holds no packs'` on `mt check`.

== Alternatives

- A glob in `extends`, such as `"./config.d/*.toml"`. It names the same set, but a glob is a second path language beside the pack name, and the folder already says what it means.
- Reading `pack.toml` and every other `*.toml` together. A folder pack that grows a stray file would silently gain a chunk.

== Out of scope

- Nested folders. One level, `*.toml` files only.
- Templates in a chunk folder. A folder that provides `templates/` still names a `pack.toml`.

== Dogfood

Mindtape's own `.mindtape/config.toml` names eight packs and stays one file, so this repo gains nothing from the change. The adopter that splits its config does.

== Goals

+ #Helps(adopter, to: adopt-in-one-line)[a project's own policy sits in its own files, and the folder is the unit it names].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, match-docs-to-code).
