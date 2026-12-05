#import "../../utils/page.typ": page
#import "../../utils/ui.typ": callout, terminal
#import "../../utils/site.typ": REPO, mindtape, u
#import "../../utils/slices.typ": checked-slices, render-slices
#import "../../utils/config-ref.typ": config-keys-table

#let meta = (
  route: "/packs/sources/",
  label: "Pack sources",
  title: "Pack sources",
  summary: "Where `mt` finds a pack: a built-in name, a git source, or a directory in the project.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

#let schema = json("../../generated/config-schema.json")

= Pack sources

An `extends` entry with no `/` in it is `<source>:<pack>`. `mindtape` is the
one source `mt` knows without a declaration. It holds the
#link(u("/packs/built-in/"))[built-in packs]. `mt` refuses an unknown name and
lists the packs that source has:

#terminal("packs-unknown")

An entry with a `/` is a path to a TOML file, like the `./team.toml` on
#link(u("/packs/#adopt-a-pack"))[Adopt a pack], or to a
#link(u("/packs/sources/#a-pack-in-a-directory"))[folder]. A path is relative to the directory two levels above the config file that names
it. For `.mindtape/config.toml` that's the project root. For the user layer
`mindtape/defaults.toml` it's your config directory, such as `~/.config` on
Linux. `mt` refuses a missing file and prints the path it resolved.

#callout("warn")[
  `"tasks.toml"` has no `/`, so `mt` reads it as a pack name, not a file, and
  refuses it as unknown. Write `"./tasks.toml"` for a file of that name.
]

= Packs from a git source

Your team's packs can be in a git repository of their own. Declare it as
`[pack-sources.<name>]` in the project's `.mindtape/config.toml`, and adopt a
pack from it as `<name>:<pack>`:

#config-keys-table(schema, "pack-sources")

A pack from a git source comes only from the project config. A clone then
resolves the same packs on every machine. `mt` reserves the name `mindtape`.

`.mindtape/packs.lock` pins each source to the commit its `ref` named and a
hash of the files there, and you commit it beside the config. Every command
that reads the config checks the lock against the sources first. `mt` refuses a
source the lock lacks, or one pinned from another `git` or `ref`, as here after
a bump from `v1` to `v2`.

#terminal("packs-stale")

`mt packs update` writes the lock. It asks the repository which commit each
`ref` names, takes a 40- or 64-digit `ref` as the commit itself, fetches that
tree and rewrites the source's entry. Here it locks a source the lock lacked,
from a repository beside the project:

#terminal("packs-lock")

Name sources, as in `mt packs update acme`, to move only those. A source whose
`ref` still names the locked commit prints `up to date` and keeps its entry,
and `mt` drops an entry that has no declaring source. Read the lock's diff
before you commit it, since the new commit is the config every clone gets.

Under each source it moves, `mt packs update` prints what the move changes,
compared as parsed TOML. A reformatted pack reads as unchanged:

#table(
  columns: (auto, 1fr),
  table.header([Mark], [Meaning]),
  [`+`], [Added],
  [`~`], [Changed],
  [`-`], [Removed],
)

Each line gives a pack, a key, a rule or another array entry. A new `run` or
`editor` line prints in full under its entry, and still runs only once you
`mt allow` it. Any other file of the source, such as a template or a check
module, prints as `file <path>`. When your cache lacks the old tree, it fetches
it by its commit from the old `git`, or from the new one if that fails. If both
fail, it warns and lists the new tree as all added. Here the project bumps
`ref` to `v2`, whose commit tightens a rule, gates a close on a `run` line and
adds a pack:

#terminal("packs-update")

`mt` reads a source's packs from your cache directory, such as `~/.cache` on
Linux, under `mindtape/packs/<sha256>/`, named by the lock's hash.
`acme:team` is `team.toml` at the top of that tree, or `team/pack.toml` for a
#link(u("/packs/sources/#a-pack-in-a-directory"))[folder] pack. A pack name takes letters, digits, `-` and `_`. `MINDTAPE_CACHE_HOME`
moves the cache, as #link(u("/config/#environment-variables"))[Configuration]
says.

Every load hashes the cached tree again and refuses one that doesn't match the
lock, naming its directory, so a file edited by hand there can't slip in. It
hashes each source once, however many of its packs you adopt. Every command
computes that hash, so keep a pack source small: a repository that holds
packs and nothing else. A pack from a source can only reference dictionary
files inside the source's tree.
Only `mt packs` touches the network. Every other command refuses a source the
cache lacks, with a hint to fetch it:

#terminal("packs-not-installed")

`mt packs install` fetches each locked source the cache lacks and refuses a
tree that doesn't hash to the lock. Like `npm ci`, it refuses a lock that
disagrees with `[pack-sources]`, so a CI job or a fresh clone gets the packs
you reviewed and nothing newer. Here an empty cache gets the locked tree, and
a second run finds it there:

#terminal("packs-install")

In CI, run `mt packs install && mt check`.

= A pack in a directory

A folder named in `extends` is one pack or a set of chunks. A folder with
`pack.toml` inside is one pack, and `mt` reads that file. Its `templates/`
joins `[templates] dirs` behind your own directories, so `mt add -t feat` finds
a template the pack provides. #link(u("/templates/#where-a-template-lives"))[Where
  a template lives] says which one wins. `mt templates` lists both:

#terminal("packs-dir")

A folder without `pack.toml` is a set of chunks: every `*.toml` file directly
in it, one pack each, read in bytewise file name order. The order is
case-sensitive, so `A.toml` folds before `a.toml`. Adding a chunk means
dropping a file in the folder, while `config.toml` keeps the same `extends`
line. A chunk sets its parameter defaults in its own `[params]`, so `with`
refuses the folder by name, even when the folder holds one chunk. The folder's
files resolve from the folder, as a pack's do:

#terminal("packs-dir-chunks")

A `pack.toml` takes the folder over and ignores its other `*.toml` files.
Only a `pack.toml` folder provides `templates/`. A chunk folder doesn't add a
template directory. `mt` refuses a folder holding neither `pack.toml` nor a
`*.toml`, naming it:

#terminal("packs-dir-empty")

The folder can sit anywhere, inside the project or not. When two packs include
a template with one name, the later layer's pack wins, and within a layer the
one listed last. If a `team.toml` sits beside a `team/` folder,
`extends = ["./team"]` could mean either, so `mt` refuses it and names both:

#terminal("packs-ambiguous")

Write `"./team.toml"` to read the file.

= Files a pack names

A pack can name files of its own: a rule's Typst `check`, or a
#link(u("/named-sets/"))[dictionary] `path`. Both resolve from the pack's
directory, which is the folder of a directory pack, or the one holding a pack
file. So a pack in `team/` finds `team/check.typ` and
`team/words.txt` wherever the project is, with nothing copied across.

A pack's check file runs in a Typst world rooted at that directory. It imports
the pack's other files and `@local` packages, and it can't import a file of
the project. So `mt` refuses a `check` path that leaves the pack's directory.
A rule and a dictionary that the project declares resolve from the project
root, and so does a rule that replaces a pack's rule by name. The built-in
packs don't reference any files.
