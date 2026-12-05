#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("go")

`mt go` opens the task in `[go] editor`, and `mt add` opens the file it wrote in
`[add] editor`. Both wait for #link(u("/cli/allow/"))[`mt allow`]. Until then
`mt` tries `$VISUAL`, then `$EDITOR`, and warns once with the command it is
waiting to run. With neither set, `mt go` fails and `mt add` opens `vi`
(`notepad` on Windows).

#cli-command("go")
