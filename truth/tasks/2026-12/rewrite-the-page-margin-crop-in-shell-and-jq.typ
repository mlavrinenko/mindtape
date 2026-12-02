#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Rewrite `www/crop-page-margin.py` in shell and jq",
  priority: ice(
    impact: 3,
    confidence: 0.9,
    ease: 7,
  ),
  difficulty: 2,
  x-kind: "dev",
  tags: ("www", "tooling", "stateless"),
  assignee: "agent",
  status: proposed(2026, 12, 3),
)

== AS-IS

The docs build needs Python to crop the hero SVG's page margin.

+ Run `wc -l www/crop-page-margin.py`.
+ 🔴 It prints `65 www/crop-page-margin.py`, and `www/generate.sh:178` runs it with `python3`.

== TO-BE

- 🟢 `www/crop-page-margin.sh` replaces the Python script, at most 32 lines, in bash, jq and the core utilities.
- 🟢 It matches Python's `%.17g` output. A fresh `typst compile` of the hero passes `cmp` against the Python result.
- 🟢 It rewrites the same root `viewBox`, `width` and `height`, and leaves every other byte alone.
- 🟢 It writes `<file>.crop` and `mv`s it over the target. A failed write leaves the original intact.
- 🟢 It fails, with Python's message and exit status, on an already-cropped SVG, a missing root or page group, or a page margin too large to crop.
- 🟢 A zero page margin rewrites the same root values and exits 0.
- 🟢 `www/generate.sh` runs the shell script and the hero's gutter renders unchanged.

```
$ wc -l www/crop-page-margin.sh
32 www/crop-page-margin.sh
```

== Changes

- `www/crop-page-margin.sh`, new: the crop, 32 lines, in bash, jq and the core utilities. It keeps the too-large-margin guard, matches Python's stderr and exit status, handles a zero margin, and writes `<file>.crop` before `mv`. It reproduces Python's `%.17g` through jq's `significand` and `logb` and a hex-float `printf`.
- `www/crop-page-margin.py`: delete it after the `cmp` and the negative cases pass.
- `www/generate.sh`: call the shell script, without `python3`.
- `nix/dev/shell.nix`: drop `python3` and its comment. The yq wrapper still supplies Python while the LSP capture remains.

== Out of scope

- The crop share and the page margin the prelude sets.
- The SVG that `typst compile` produces.

== Dogfood

This repo's `www/generate.sh` crops the hero card without Python in this step. The LSP capture keeps Python until its own task lands.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the generator keeps producing the SVG the docs card reads, in the shell and jq the rest of the tree uses].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe).
