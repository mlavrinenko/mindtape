#import "../utils/page.typ": page
#import "../utils/ui.typ": callout, terminal
#import "../utils/site.typ": REPO, mindtape, u
#import "../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/packs/",
  label: "Packs",
  title: "Packs",
  summary: "How a project adopts and tunes packs, how their rules merge, and the rules and parameters of the built-in packs.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

A pack is a TOML file in config syntax that a project adopts by name: its
rules, its priority framework, its views, whatever you'd otherwise copy around.
Each project can still change any of it locally.
#link(u("/config/"))[Configuration] lists the `extends` and `disable` keys.
This page covers how `mt` adopts and merges a pack.
#link(u("/packs/sources/"))[Pack sources] says where it finds one, and
#link(u("/packs/built-in/"))[Built-in packs] lists what each one holds.

= Adopt a pack

`extends` in any #link(u("/config/#layers"))[config layer] declares the packs
that layer adopts. If the layer declares a rule with the same `name` as a
pack's rule, it replaces that rule where the pack put it. #mindtape's own
`.mindtape/config.toml` adopts `mindtape:tasks` and, after it,
`mindtape:dogfood`, so a task can carry a Dogfood section. It adopts the other
#link(u("/packs/built-in/"))[built-in packs] too, `mindtape:budget` with
`max-files` set to 5. It keeps only its
own policy: the allowlist that names `Dogfood` and `Goals`, its goal check, its
tag list, its actors, its path sets and its close gate:

#let parts = (
  ("extends", "the adoption, at the top of the file"),
  (
    "allow-only-declared-sections",
    "the project's own rule, which replaces both packs' allowlist and names Dogfood and Goals",
  ),
)

#let slices = checked-slices(
  json("../generated/packs-config.json"),
  "packs-config",
  parts.map(p => p.at(0)),
)

#raw(render-slices(slices, parts, comment: "#"), lang: "toml", block: true)

A name replaces a rule only across sources. Two rules with one name in the
same file are a config error, as #link(u("/config/"))[Configuration]
describes.

= Keys a pack may hold

Any config key, except seven. `extends`, `disable` and `[pack-sources]` belong
to the project, so a pack can't extend another and there's only ever one level
to resolve. `project.code` is the project's own name, and `tasks.roots`,
`templates.dirs` and `[typst]` point into the project's own tree, which a
shared file can't know. `mt` refuses one and gives the pack and the key:

#terminal("packs-shape")

`[params]` is the one key a pack has that a layer doesn't. It declares the
pack's parameters, which `mt` writes into the pack's expressions and never
merges into the config.

= Drop a rule

To turn off a rule you don't want, list its name in `disable`. It drops the
rule or collector from any of the eight arrays, whichever pack or layer
declared it, a named #link(u("/hooks/"))[flip, add or rm hook] included. A name
that matches no rule is a config error, so a typo can't leave a rule running:

#terminal("packs-disable")

= Set a pack's parameters

A pack can leave a number open for each project to pick. It declares the
value with a default in `[params]`, and its expressions read it as
`param("name")`. A project sets its own value in the `extends` entry with
`with`, and still gets every later fix to the rule. Here the pack caps a task
at 5 files and the project raises the cap to 8:

#terminal("packs-params")

`mt` writes each value into the pack's expressions when it loads the config,
so `mt check` and `mt config show` both see `8`. It works in
every expression in the pack, from a rule's `when` and `assert` to a view's
`filter`, an `[[on.flip]]` `when` or `list`, an `[[on.add]]` `when`, each
`required` and the `[ls]` and `[rm]` filters. A `param()` inside a string
literal stays as written, and so does one in a rule's `message`, which is text
and no expression. A bare entry like `"./team.toml"` keeps every default.

A value is a string, a number or a boolean, of the same type as its default.
The parameters belong to their pack, so two packs can each have a
`max-files`. `mt` refuses a `with` key the pack doesn't declare and suggests
the nearest one:

#terminal("packs-params-unknown")

It also refuses a value of another type than the default. It refuses a
`param()` that doesn't specify a parameter, and one pack listed twice in one
`extends`, even by two paths to the same file. `mt` also refuses a `param()`
in a layer's own expression, since only a pack has parameters.

= A mistake in a pack

An error points at the file that contains the mistake, with the line, so you
open the pack and not your own config. That goes for a path pack, a directory pack,
a source's pack and the `defaults.toml` of a parent folder alike. An unknown
key:

#terminal("packs-typo")

And a value that doesn't pass its check:

#terminal("packs-bad-value")

A problem that only the merge causes, with no one file to blame, leads with
the key alone.

= Merge order

`mt` merges each config layer, and each layer's packs merge just below it.
#link(u("/config/#layers"))[Layers] gives the rule. So a project's
`[tasks.priority]` keeps the framework a pack picked, and the floor fills in
what neither sets:

#terminal("packs-merge")

A pack beats every layer below the one adopting it, and that layer beats the
pack. A #link(u("/named-sets/"))[dictionary] merges the same way, key by key.

Two packs in one `extends` that set one value differently are an error, since
nothing would say which one the project got. `mt` names the key and both
packs:

#terminal("packs-conflict")

Set that key in the layer that adopts both packs and the clash disappears,
since the layer's value wins anyway. Equal values agree, so two packs can both set
the same dictionary. Packs adopted by two different layers never clash: the
higher layer wins.

Eight arrays merge by name instead, as #link(u("/config/#layers"))[Layers]
describes. A flip, add or rm hook with no `name` appends and nothing can
replace it, so a pack's hook that the project should be able to change needs
one. After every layer merges, `mt` drops the rules named in any layer's
`disable`, and a name listed in two layers once.

= Read `mt config show --origin`

To see where each rule, key and parameter came from, run `mt config show
--origin`. It prints the layers that contributed, then one line per rule in
merge order: `rule <label>: <origin>`. `<label>` is the rule's array and name,
such as `tasks.rules.<name>`, `on.flip.<name>` or `on.add.<name>`, or
`tasks.rules[<index>]` for a rule with no name. An unnamed add hook reads
`on.add[<index>]`.
`mt check` names a broken rule without the leading `tasks.`. `<origin>` is a
layer (`embedded`, `xdg`, `dir` or `project`), or `pack <name>` for a pack.
The output in the #mindtape repository:

#terminal("packs-origin")

After the rules come the other keys a pack set, as `key <dotted path>:
<origin>`, and the parameters packs declare, as `param <name> = <value>: <set
by>, for pack <pack>`. A key reports the layer instead of the pack when the
layer replaced the value. `<set by>` is the layer whose `with` set the
parameter, such as `project` for `max-files`, or `default` for a parameter no
one set. To read each rule's severity and message as well, run
#link(u("/cli/config/"))[`mt config show --resolved`].

When `mt` reports a problem with a rule itself, not with a task, it points at
the rule's own `[[tasks.rules]]` header, whichever layer or pack declared it.
A layer or a path pack gives a file and line, and a built-in pack gives
`pack <name>:<line>`. `mt check` reports a rule skipped for lack of git this way.
