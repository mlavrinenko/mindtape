// Prose and captures for the CLI page, which `mt _cli --json` does not include.
// cli-ref.typ merges each entry into the command tree by dotted path
// (`command`, `command.arg-id`, `nested.command.arg-id`), and cli-gate()
// fails the build on a key that names no command or argument.
//
// Fields per key: `prose`; `examples`, the slug of a capture whose commands
// render as a block to copy; `outputs`, the slugs of captures that render as
// transcripts. www/generate-cli.sh makes every capture named here.

#import "config-ref.typ": config-keys-table
#import "shipped-board.typ": shipped-board
#import "site.typ": u

#let at-schema = json("../generated/at-schema.json")

#let cli-notes = (
  // ── Files ───────────────────────────────────────────────────────────────────
  "add": (
    prose: [`mt add` fills a template, names the file and checks the task,
      so you don't copy and edit a task file by hand. The title's words come
      first. Fill the template's other slots with `key=value`, `key+=value`
      and `key@path` tokens, after `--set` or bare after `--`. A YAML or JSON
      file given to `-f` fills them too, and so does the editor.
      #link(u("/templates/"))[Templates & slots] describes all three.
      `--dedup` decides what happens when a task with the same
      #link(u("/concepts/#identity"))[stem] exists. `fail` stops before
      writing, `skip` exits 0 without writing, and `add-suffix` adds `-2`,
      `-3` and so on. Your project sets the default in
      #link(u("/config/"))[`[tasks.naming] dedup`]. If it doesn't, the default
      is `add-suffix` when you set a `stem` template and `fail` otherwise.
      `--format` prints the result as `text`, `path`, `path0` or `json`, and
      `--json` is the shorthand for `--format json` and wins when you give both. The JSON says whether `mt` wrote, skipped or suffixed the task,
      and opens with the URL of its schema. A `text`
      report ends on `next: mt eval <slug>`, the command that reads the task it
      named. The other formats contain no prose. `mt`
      checks the task before it writes. A refused add doesn't write a file.
      `--no-verify` skips the check, and `--verify` demands it, whatever
      #link(u("/templates/filling/#when-mt-add-verifies"))[`[add] verify-when`] says.],
    outputs: ("add",),
  ),
  "import": (
    prose: [To bring tasks in from another tracker, see
      #link(u("/import-export/"))[Import & export]. It describes the JSON
      format, `jq` adapters for Taskwarrior and GitHub Issues, and what a round
      trip keeps.],
    examples: "import-examples",
  ),
  "mv": (
    prose: [`NEW_STEM` is a bare stem. `mt` drops a trailing `.typ` and
      refuses a path separator. `mt mv` renames a task in place, because
      moving it to another folder would change its
      #link(u("/derived-tags/"))[derived tags]. A flip's
      #link(u("/hooks/#moving-a-task"))[`dir` action] moves a task between
      folders instead. Before it renames anything, `mt mv`
      refuses a stem another task already has, or a file that already exists.
      Inside a git repository it renames with `git mv`. That stages the rename
      and git keeps the file's history. Outside git, or for an
      untracked file, it renames the file directly. `mt mv` rewrites the
      edges that point at the task in the same pass, and each edge keeps its
      relative prefix: `../sub/old.typ` becomes `../sub/new.typ`. An ambiguous
      or computed target it cannot rewrite refuses the move with a hint to
      edit the link by hand. `mt` checks every change before it writes.],
    outputs: ("mv",),
  ),
  // ── Fields ──────────────────────────────────────────────────────────────────
  "set": (
    prose: [`mt set` uses the same syntax as `mt add --set`. It writes the
      core fields and each `x-<ns>` field the config declares, with the literal
      that field's `type` spells. `mt` refuses a name that has its own command
      or add flag, and the error names it: `status`
      (`flip`), `links` (`link`), `reviewed` (`review`), `recur` (`recur`),
      `dir` (`--dir` when adding) and the id (`mv`). A
      #link(u("/priority/"))[record] such as `x-priority` and an
      #link(u("/estimates/"))[`estimate`] aren't single values, so `mt set`
      writes one leaf at a time and refuses the record root. Edit those in the
      file. Adding a value a list
      already holds doesn't write anything, so you can safely run it again. A write
      ends on `next: mt eval <task>`, the command that reads it back.],
    outputs: ("set",),
  ),
  "eval": (
    outputs: ("eval",),
    prose: [When an estimate uses `count(...)`, `mt eval` prints the manual
      count, then each query with the files it matched, then the total.
      `--json` puts the same data under `estimate_counts`, beside the
      resolved number in `estimate`. See #link(u("/estimates/"))[Estimates].],
  ),
  "go": (
    prose: [`mt go` finds the task's file and opens it with `[go] editor`, or
      `$VISUAL`, or `$EDITOR`. If you set none of them, it fails and asks you to set
      `[go] editor`. `mt` replaces a `{task}` token in the command with the
      path, or appends the path when there's no token. A project's
      `[go] editor` waits for #link(u("/cli/allow/"))[`mt allow`]; until then
      `mt go` tries `$VISUAL`, then `$EDITOR`, and fails with neither.],
  ),

  // ── Listing ─────────────────────────────────────────────────────────────────
  "ls": (
    outputs: ("ls",),
    examples: "ls-examples",
  ),
  "find": (
    prose: [`mt find login bug` runs a Typst filter over
      `[ls] contains-fields`: each term is a case-insensitive substring check
      against those fields, joined with `or`, and the terms join with `and`.
      So every `ls` flag works, and the `applied:` line shows the filter. The
      default fields are `title`, `id` and `body`. `[ls] contains-fields`
      changes them, as #link(u("/filters/"))[Filters] describes. To search one
      field, use a filter: `mt ls 'lower(title).contains("bug")'`.],
    examples: "find-examples",
  ),
  "ls.sort": (
    examples: "ls-sort-examples",
  ),
  "ls.columns": (
    examples: "ls-columns-examples",
  ),
  "board": (
    prose: [A column is a `[[board.columns]]` entry in `at.toml`. A `filter`
      column counts the tasks its Typst expression matches, and a `top`
      column shows the first match in the project's default order. Every
      filter runs under that project's own config. `hide` is Typst over the
      cells. Only a column name that is a single Typst identifier binds. A
      count holds how many tasks matched, a top holds its task's title, and
      an empty top holds empty text. A failed cell the expression reads
      leaves the row visible. A cell that
      fails prints `?` with a note under the table, and a project whose config
      won't load is a `⚠` row, after which `mt` exits 1. This is the board
      `mt` provides.

      #shipped-board

      `[board]` in `at.toml` changes the board for every entry, and
      `[at.<name>.board]` changes it for one, key by key over the default
      board:

      #config-keys-table(at-schema, "board")

      Each `[[board.columns]]` entry takes these keys:

      #config-keys-table(at-schema, "board.columns")],
    examples: "board-examples",
  ),

  // ── Graph ───────────────────────────────────────────────────────────────────
  "graph": (
    examples: "graph-examples",
  ),

  // ── Links ───────────────────────────────────────────────────────────────────
  "link": (
    prose: [`mt link <task> <kind> <target>...` adds one edge per target.
      `mt link --apply <file>`, or `-` for stdin, reads a YAML or JSON map of
      #link(u("/concepts/#identity"))[stem] to kind to targets, shown on
      #link(u("/links/#the-apply-map"))[Task links]. Both forms merge. An edge with the same
      kind and target isn't added twice, so running either again writes
      nothing new. With `--apply`, `--replace` uses the map as the edge set
      of each stem in the map. `mt` checks the kind and the target before it
      writes. `mt` refuses a kind that requires a note, such as the default
      `related`, when the edge has none. When one entry fails, `mt` reports it and writes
      the rest. `--dry-run` prints the plan instead.],
    outputs: ("link",),
  ),

  // ── Dictionaries ──────────────────────────────────────────────────────────
  "dicts": (
    prose: [`mt dicts` lists every dictionary the project can read: its
      `[dicts.<name>]` sections and the built-ins `mt` provides. Each line gives
      the name, the item count it resolved to, whether a lookup folds case,
      and where the items come from. `inline` covers `values`, a `path` file
      and a built-in. `include:` lists the dictionaries it merges. A
      dictionary built from both built-in word lists then shows their count
      together. `mt dicts <name>` prints one dictionary's items, one per line,
      after `mt` merges `include`, `values` and `path`. Each line holds the
      item's value and its properties as `name=value` columns, and a `fold`
      dictionary prints the value lowercase. A dictionary with no properties
      prints one value per line. That's the value list a rule reading the
      dictionary accepts.],
    outputs: ("dicts",),
  ),

  // ── Status ──────────────────────────────────────────────────────────────────
  "flip": (
    outputs: ("done", "flip-list"),
    examples: "flip-examples",
  ),
  "review": (
    prose: [A stamp ends on `next: mt eval <task>`, the command that reads the
      task back.],
    examples: "review-examples",
  ),

  // ── Recurring ───────────────────────────────────────────────────────────────
  "recur": (
    outputs: ("recur",),
  ),

  // ── Validate & inspect config ───────────────────────────────────────────────
  "check": (outputs: ("check",)),
  "templates": (
    outputs: ("templates",),
  ),
  "schema": (
    prose: [`mt schema` prints the JSON Schema of a machine output. Bare, it
      lists each output, its version and the URL its `$schema` names.
      `mt schema <name>` prints one, and `--write` records every schema under
      `schema/output/` in the current directory. `--check` fails, names every
      missing or changed copy, and doesn't write anything. It works outside a
      project.],
  ),
  "config": (
    outputs: ("config-origin",),
    examples: "config-examples",
  ),

  // ── Retire ──────────────────────────────────────────────────────────────────
  "rm": (
    prose: [`TARGET` takes any number of entries, each a task reference or a
      filter. `mt rm` retires every task any entry matches, in one pass, and
      asks you to confirm once.],
    outputs: ("rm",),
  ),

  // ── Setup ───────────────────────────────────────────────────────────────────
  "init": (
    examples: "init-examples",
  ),
  "fix": (:),
  "install": (
    prose: [`--no-lib`, `--no-defaults`, `--no-schema` and `--no-completions`
      each skip one part. `mt install` refreshes the generated JSON Schemas, so
      a newer binary's schema reaches the installed copy without a flag. `--force` overwrites an existing defaults file or hook. It also
      replaces a package directory that is a symlink,
      which `mt install` otherwise leaves alone, so it never writes into the
      checkout the link points at. `mt` writes one completion hook per shell under
      `~/.config/mindtape/completions/`. Source the one for your shell from
      its startup file. The hook asks `mt` for completions on each tab press,
      so it offers this project's #link(u("/concepts/#identity"))[stems],
      statuses, #link(u("/named-sets/#views"))[views], templates and link
      kinds, and the presets for `mt init --preset`. `mt install` copies the
      prelude into #link(u("/quickstart/#local-typst-packages"))[Typst's package
        directory], so run it again after you upgrade `mt`.
      That rewrites the prelude to match the binary. The completion hooks ask
      `mt` on each tab press, so they stay current without it.],
  ),
  "allow": (
    prose: [Until you allow them, each command that would run one warns once
      and lists them. A task that waits on a checker stays blocked, its `why`
      reading `unknown: not allowed`, and `mt wip --force` still starts it. A
      flip gate refuses the flip, and `--force` takes it past. `mt` skips a flip
      `run` without `gate`. It skips an editor that isn't allowed too.
      `mt go`, the `mt ls` picker and `mt add --edit` try `$VISUAL`, then
      `$EDITOR`. With neither, `mt go` fails and `mt add` opens `vi`.
      `mt allow --status` lists the same commands under one status line without
      recording anything, and `--json` prints that list. Bare `mt allow` records
      the approval and prints the list under an `allowed` line. The record holds
      a hash of them all in `allowed/` under `mt`'s data directory, outside
      the repo, so no clone can approve its own commands. The record belongs to
      the repo's git directory, so every worktree of it shares one approval.
      Change a command and `mt` asks again.],
    outputs: ("allow",),
  ),
  "at": (
    examples: "at-examples",
  ),
  "preset": (
    examples: "preset-examples",
  ),
  "packs": (
    prose: [`mt packs install` fetches each
      #link(u("/packs/sources/#packs-from-a-git-source"))[pack source] that
      `.mindtape/packs.lock` pins and your cache lacks. It refuses a lock
      that disagrees with `[pack-sources]`, so a clone or a CI job gets the
      packs you reviewed. It writes only the cache, never your project.
      `mt packs update` sets each source's lock entry to the commit its `ref`
      points to
      and rewrites the lock, the one file it writes.],
  ),
)
