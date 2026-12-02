#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite `www/lsp-capture.py` in shell and jq",
  priority: ice(
    impact: 3,
    confidence: 0.8,
    ease: 5,
  ),
  difficulty: 4,
  x-kind: "dev",
  tags: ("www", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
)

== AS-IS

The docs build needs Python to record what tinymist reports on a task file.

+ Run `wc -l www/lsp-capture.py`.
+ 🔴 It prints `275 www/lsp-capture.py`, and `www/generate.sh:157` runs it with `python3`.

== TO-BE

- 🟢 `www/lsp-capture.sh` replaces the Python script, at most 137 lines, using bash, jq and the core utilities.
- 🟢 It reproduces the Python baseline's `lsp.json` field for field on `examples/lsp` and on a checkout path with a space. `diff -u` confirms both.
- 🟢 The four user-facing negative cases fail for the same reason and with the same exit status as Python.
- 🟢 They are no completion at the cursor, tinymist misses the timeout (silent or chatty), a diagnostic on another file, and no diagnostic on the task. Stderr names the reason.
- 🟢 Other failures: bad cursor count, early server exit, request error, missing package directory.
- 🟢 `www/generate.sh` runs the shell script and the language-server preview renders unchanged. The script passes `just lint::shellcheck`.

```
$ wc -l www/lsp-capture.sh
132 www/lsp-capture.sh
```

== Changes

- `www/lsp-capture.sh`, new: the LSP client, 132 lines (under the 137 cap), in bash, jq and the core utilities. It percent-encodes the `file://` URIs and times out each request on one deadline.
- `www/lsp-capture.py`: delete it after the parity diff and the four user-facing negative cases pass.
- `www/generate.sh`: call the shell script, without `python3`.
- `www/utils/ui.typ`: update the comment that references the Python file.
- `nix/dev/shell.nix`: point both comments at `www/lsp-capture.sh`, and note that `python3` stays for the crop until its rewrite lands.

== Out of scope

- LSP methods beyond completion and diagnostics.
- The shape of the captured `lsp.json` record, which the docs page reads.
- The tinymist version the dev shell pins.

== Dogfood

This repo's `www/generate.sh` records the language server without Python in this step. The crop keeps Python until its own task lands.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the generator keeps producing the record the docs page reads, in the shell and jq the rest of the tree uses].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
