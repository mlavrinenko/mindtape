#import "../utils/page.typ": page
#import "../utils/ui.typ": callout
#import "../utils/site.typ": REPO, mindtape, u
#import "../utils/crate-notes.typ": crate-notes
#import "../generated/just.typ" as just

#let meta = (
  route: "/internals/",
  label: "Internals",
  title: "Internals",
  summary: "How "
    + mindtape
    + " is built, from its crate layout and evaluation cache to what differs per platform.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

You don't need anything on this page to use #mindtape. It's for you if you
audit, package or build on the code.

= Workspace

// The crate list and versions come from www/generated/crate-map.json, and the
// one-line notes from www/utils/crate-notes.typ. `just docs::facts` fails
// when a crate has no note.
#let crate-map = json("../generated/crate-map.json")

A #crate-map.workspace.len()-crate `cargo` workspace (edition
#crate-map.workspace-package.edition, pinned to rustc
#crate-map.rust-toolchain.channel):

#for c in crate-map.workspace [
  - #raw(c.name) #raw(c.version): #crate-notes.at(c.name)
]

The workspace has #crate-map.substrate.len() general-purpose dependencies.
They're published separately, and none of them depends on the task model, so
a tool that reads Typst files as data can use them without it.

#for c in crate-map.substrate [
  - #raw(c.name) #raw(c.version): #crate-notes.at(c.name)
]

= The cache

`mt` evaluates task files with the Typst compiler, which takes time on a large
backlog. So each project keeps one cache in `.mindtape/cache/`, keyed by each
file's content hash. A change to a file or a module it imports makes `mt`
evaluate the file again. If either reads `datetime.today()`, `mt` skips the
cache for that file, even when the file did not produce a task. `mt` writes a
`.gitignore` into that directory, so git does not track the cache.

// The table and the sentence under it read www/generated/bench.json, which
// www/generate-facts.sh copies from the committed www/bench.json that
// `just bench::run` writes. A command the record lacks renders an empty cell,
// and the assert below fails the build rather than leaving one.
#let bench = json("../generated/bench.json")
// A median as the table shows it: one decimal past a second, two below, so a
// cold run reads `14.3 s` and a warm one `0.09 s`.
#let median(command, arm) = {
  let run = bench.runs.find(r => r.command == command and r.arm == arm)
  if run == none { [] } else {
    let places = if run.median_s >= 1 { 1 } else { 2 }
    raw(str(calc.round(run.median_s, digits: places)) + " s")
  }
}
#let commands = ("mt ls", "mt check")
#for command in commands {
  for arm in ("cold", "warm") {
    assert(
      bench.runs.any(r => r.command == command and r.arm == arm),
      message: "www/bench.json has no "
        + arm
        + " run of "
        + command
        + "; record one and commit it",
    )
  }
}
#table(
  columns: 3,
  table.header([Command], [Cold cache], [Warm cache]),
  ..commands.map(c => (raw(c), median(c, "cold"), median(c, "warm"))).flatten(),
)

On #bench.tasks tasks, #bench.date, #bench.machine. Run #just.bench-run() on
your machine to record your own. For the cold column, set `MINDTAPE_NO_CACHE=1`
to make `mt` skip the cache.

To see where the time goes rather than how much, #just.bench-profile()
attributes the warm path's CPU to functions with `callgrind`, and
#just.bench-syscalls() attributes a cold run to syscalls with `strace`. Both
run as a normal user.

#just.bench-instructions() is the gate rather than a tool: it counts the
CPU-bound cases under `callgrind` and fails a case that retires more
instructions than the ceiling beside it in
`crates/mindtape/benches/instructions.rs`. An instruction count is the same on
a shared runner as on a laptop, so CI gates every push on it. The cold path
stays out, because it spends its time blocked and an instruction count cannot
see that. A nightly job saves a criterion baseline for it instead.

A cache entry is a copy of what evaluation produced, so you lose nothing by
deleting the directory. The next run rebuilds it. A change to the config, the
prelude or the `mt` version starts a new cache and removes the old one. A read
command such as `mt ls` may write the cache, but it never changes a task
file.

A warm run reads and hashes each imported module once, however many tasks
import it. An entry also carries the spans of its file's `task.with(…)` call. A
hit slices the body from those spans and skips the Typst parse of the file. The
files are then served on one thread per core.

= Platform support

Every tagged release includes a prebuilt binary for each supported platform,
listed in the #link(u("/quickstart/"))[Quickstart]. CI runs the tests on Linux
and Windows. Two things differ by platform. #link(u("/hooks/"))[Hooks]
says which shell runs a flip hook's `run` command, and
#link(
  REPO + "/blob/main/docs/contributing/windows.md",
)[docs/contributing/windows.md]
lists the terminal tests that run on Unix only.

Everything else is the same code on every platform: the config and data
directories, the Typst local-package path, editor lookup, and the path
separators in derived tags and links. The Windows CI job tests it.

#callout("note")[
  #link(u("/agents/"))[For AI agents] covers the JSON output and the schemas a
  tool reads.
]
