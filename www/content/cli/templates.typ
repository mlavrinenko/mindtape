#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("templates")

`mt templates` lists every template `mt add` accepts, with its name and slot
count. The `default` marker appears only on a template `mt add` can pick when
you name none. See #link(u("/templates/#choose-a-template"))[Choose a template]
for how to set it. The listing has no status column because `mt add` stamps
the status itself.

The listing reads the same template files `mt add` reads, so a template added
to a directory in `[templates] dirs` appears without a config change. To see
what one template's slots are, run `mt add -t <name> --describe`.

#cli-command("templates")

`--json` wraps the list in `templates` alongside `$schema`. Each entry has
`name`, `slots` and `default`.
