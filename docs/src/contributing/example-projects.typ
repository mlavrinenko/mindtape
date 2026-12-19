// docs/src/contributing/example-projects.typ renders
// docs/contributing/example-projects.md through docs/generate-md.sh
// (typlite; docs/src/lib.typ lists the constraints).
//
// The settings this page explains are in .just/scripts/check-examples.sh and
// in each example's `.mindtape/config.toml`.
#import "../lib.typ": doc-title, just

#metadata((
  output: "docs/contributing/example-projects.md",
)) <mindtape-md>

#doc-title[The gated example projects]

How #just.check-examples() validates every example project against this
checkout's own prelude.

= Gating the examples

Other tools run `mt` against the example projects. `api-service` feeds the
docs generator and the skill's triage evals, and `minimal` feeds the skill's
trap evals. A config format change can break an example without any error,
so #just.check-examples() runs `mt check` on each one.

The gate also compares an overdue query and its date column across two
projects. One imports `mindtape:dates`. The other declares the field and the
color rule in a local pack. A third run renames the field to check that the
color follows the rule rather than the spelling `x-due`.

When you add an example, add it to the list in
`.just/scripts/check-examples.sh` and to the `examples`
scope in `.mmz/config.yaml`. mmz re-runs the gate only when a file in that
scope changes. mmz then stops checking an example outside the scope.

= Command cases

Each directory under `examples/own-kind/cases/` describes one session.
`args.json` holds the arguments after `mt` as a JSON array like `["ls"]`.
Use an array of arrays for a sequence of commands.
Each case starts with a fresh project copy. A later command in the same
case sees what an earlier command wrote. The runner calls `mt` directly.

`stdout.txt` holds the exact output. Add `stderr.txt` for diagnostics and
`status.txt` for exit codes, one per command. The defaults are empty
standard error and exit code zero. Use `stdin.txt` for piped input or `tty.txt` for replies to
line prompts on a Unix terminal. Each command receives the same input.
The runner checks each output stream across the session. It refuses commands
that fall outside the local command list in `contrib/sessions.py`.

= Validation against this checkout

The example check compares the Typst CLI version with the compiler in
`Cargo.lock`. It also runs a failing assertion through `typst eval`. The
proposal verifier needs a nonzero exit to tell a failed query from a result.

A task file imports `@local/mindtape`. Typst resolves that import from one
directory per machine, which `mt install` fills from whichever checkout ran
it last. A worktree's example would then validate against another checkout's
prelude. The check would pass even when a prelude change needs that
validation, because it never tests the changed prelude.

So each example's config points the import at this checkout's `lib/` with a
`[[typst.local-packages]]` entry. The recipe also sets `MINDTAPE_DATA_HOME`
to an empty value, which `mt` reads as no directory, so no machine-wide
package resolves at all. An example that lost its entry then reads the prelude
built into `mt`. A test keeps that prelude equal to `lib/`. The example then
never reads another checkout's. `XDG_DATA_HOME` wouldn't work, because `dirs`
reads it on Linux only.
