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

Before changing the pins, try native paths across a package boundary and the new `typst-kit` World APIs. Show which code they can replace. Paths alone do not prove task membership or identify a source edit.

Compare `typst eval` with `query` in `contrib/golden.py` and `docs/generate-md.sh`. Measure lazy font loading and check HTML export changes.

Wait for a clear benefit. Then align the shell, CI and compiler dependencies on a compatible release. Use at least `0.15.1` for the exit code fix on a failed `eval`.

Verify failure exits, example proposals, generated Markdown and the site. Run `just check` and the flake checks. Record any tools that still need `query`.
