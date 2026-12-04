#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("dicts")

`mt dicts` lists every dictionary the project can read: the `[dicts.<name>]`
sections it declares and the built-ins `mt` provides. Each line gives the name,
the item count it resolved to, whether a lookup folds case, and where the
items come from. `inline` covers `values`, a `path` file and a built-in.
`include:` lists the dictionaries it merges. A dictionary built from both
built-in word lists then shows their count together.

`mt dicts <name>` prints one dictionary's items, one per line, after `mt`
merges `include`, `values` and `path`. Each line holds the item's value and its
properties as `name=value` columns, and a `fold` dictionary prints the value
lowercase. A dictionary with no properties prints one value per line. That's
the value list a rule reading the dictionary accepts. To declare a dictionary,
or to see how its items merge, read
#link(u("/named-sets/#dictionaries"))[Views & dictionaries].

#cli-command("dicts")
