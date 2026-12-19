#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "milestone",
  title: "Align the Typst CLI with the compiler in mt",
  x-assignee: "agent",
  tags: ("substrate", "tooling"),
  links: (),
  status: done(2026, 12, 19),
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

=== Results

The 0.15.1 CLI returned exit 1 for a failed assertion. We queried one HTML marker nine times. Runs of `query` gave a median of 84 ms on 0.14.2 and 7 ms on 0.15.1. With `--ignore-system-fonts` the medians were 10 and 7 ms. The gain comes from skipping font discovery, not from renaming the command.

`typst eval --in` returned the same JSON as `query` for an example proposal, the README, a contributor page and a helper without metadata. We kept the count checks. No tool still calls `typst query`. Rendered markers need document context and use `eval --in`.

All 48 gates passed with the matching local tools. `nix flake check`, `just nix-build` and `just smoke-flake` passed on Linux x86-64. The adopter locked four nodes. The dev shell build timed out while compiling tola. We checked the site with the 0.8.3 release binary instead.

tola builds all 73 pages in one bundle. A plain `query` sees every command in it. `within` scoped the check to one page and rejected zero and two calls while accepting one. Move an old `www/public/mindtape/` aside before the first build if tola refuses to replace it.

A scratch `typst-kit` probe loaded one source and its bytes, recorded one dependency and cleared it on reset. `FileStore` could replace the private source cache in `typst-world`. Its dependency list covers the whole store, not one task in a shared snapshot. Keep the project provider and per-task tracking. `Time` handled a negative half-hour offset at the Unix epoch.

The package test returned `task` and `package`. The two paths compared unequal, but `typst-world` 0.5.8 falls back to `repr` in `src/value.rs`. Both extras read `path("/same.txt")` in `mt eval`. Do not derive links from that text.

== Out of scope

Keep the task format, link semantics and edit spans unchanged.

== Rollback

+ Revert the toolchain and site changes together. Move the generated site aside and enter the previous dev shell.
+ Run `just check` and `nix flake check` and verify the site rebuilds.
