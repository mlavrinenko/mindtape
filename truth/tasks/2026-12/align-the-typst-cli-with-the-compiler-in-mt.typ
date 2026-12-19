#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "milestone",
  title: "Align the Typst CLI with the compiler in mt",
  x-assignee: "agent",
  tags: ("substrate", "tooling"),
  links: (),
  status: proposed(2026, 12, 19),
)

== AS-IS

The dev shell runs Typst `0.14.2`.
`Cargo.lock` already pins `typst`, `typst-eval` and `typst-syntax` at `0.15.0`.
A file that `mt` reads can fail in the docs or the example verifier.

Read the #link("https://typst.app/docs/changelog/0.15.0/")[release notes] and the #link("https://typst.app/docs/changelog/0.15.1/")[patch notes].

== TO-BE

Try the `typst-kit` World APIs before changing the pins. Show which code they can replace.

The embedded compiler passed the package test: give a package helper `#let fetch(p) = read(p)` a task's `path("same.txt")` and it reads the task's copy. A bare string reads the package's copy. Use different contents to check both.

Do not infer a link from that result. Project and package paths to `/same.txt` compare unequal in Typst but reach `mt eval` as the same string. Check `typst-world` value conversion before relying on root identity. A path proves neither task membership nor which argument to edit.

Compare `typst eval` with `query` in `contrib/golden.py` and `docs/generate-md.sh`. Measure lazy font loading and check HTML export changes.

Wait for a clear benefit. Then align the shell, CI and compiler dependencies on a compatible release. Use at least `0.15.1` for the exit code fix on a failed `eval`.

Verify failure exits, example proposals, generated Markdown and the site. Run `just check` and the flake checks. Record any tools that still need `query`.
