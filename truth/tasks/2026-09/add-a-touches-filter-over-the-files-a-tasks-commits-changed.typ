#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Add a touches filter over the files a task's commits changed",
  x-kind: "feat",
  priority: ice(
    impact: 6,
    confidence: 0.7,
    ease: 4,
  ),
  difficulty: 4,
  tags: ("mt", "cli"),
  estimate: (src-files: 3),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: helps[before editing a file, an agent reads which tasks shaped it],
      enforced-practice: neutral,
      cheap-adoption: neutral,
      typst-over-markdown: neutral,
      plain-files: helps[git derives the link from code to task, never hand-kept in the task],
    ),
    process: (
      sound-codebase: neutral,
      docs-match-code: neutral,
    ),
  ),
  assignee: "agent",
  status: done(2026, 9, 28),
  links: depends-on("check-commit-messages-against-commit-rules.typ"),
)

== AS-IS

+ An agent is about to edit `crates/mindtape/src/ready.rs`.
+ 🔴 Every command ignores which tasks shaped that file. The only route is `git log` on it and reading each `Refs:` trailer by hand.


== TO-BE

- 🟢 `touches("<path>")` matches tasks named by the `[commits] trailer` of any commit that changed the path:

```
$ mt ls 'touches("crates/mindtape/src/ready.rs")'
#  TITLE                                  STATUS
—  Derive ready from the links graph      ✅ done
```

- 🟢 A value resolves by its stem, written as a stem or a legacy path.
- 🟢 A stem renamed by `mt mv` resolves to the current task through git renames under the task roots (`git log -M --diff-filter=R`).
- 🟢 A stem retired by `mt rm` does not match anything. `--json` lists the retired stems met, for git archaeology.
- 🟢 Outside a git repository `touches()` fails and names the reason. Every other command keeps working.


== Changes

- `crates/mindtape/src/commit_refs.rs` (new, tests first): trailers and renames from `git log`, cached by `HEAD`. A stem a loaded task bears wins over a rename.
- `crates/mindtape/src/filter_predicates.rs`: `touches()`.
- `crates/mindtape-cli/src/output.rs`: the retired stems in `--json`, as the envelope's `retired` key. Deviation: planned in `canonical.rs`, but a retired stem belongs to no task record, so it is a document-level fact.
- `www/content/filters.typ`: document it.


== Alternatives

- A hand-kept `modifiedFiles` field as in Backlog.md: it drifts from what the commits changed.
- A `formerly:` field written by `mt mv`: `mt rm` deletes tasks, so resolution needs git history anyway.


== Out of scope

- Line-level attribution: file level first.


== Dogfood

Agents here run `touches()` on a file before editing it.

