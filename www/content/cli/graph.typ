#import "../../utils/cli-ref.typ": cli-command, cli-page
#import "../../utils/site.typ": u

#show: cli-page.with("graph")

`mt graph` prints tasks and the resolved `links:` edges between them as
Graphviz DOT or Mermaid. Without a filter it graphs every task. A filter
narrows the nodes, and `--no-terminal` leaves out finished tasks. It draws
every `links:` edge that resolves between selected tasks, not only the
blocking kinds `ready` and `blocked` read. A configured kind whose targets
are outside the backlog draws its target as a leaf node instead. The task's
configured local kind styles each edge between tasks by its `blocking` flag
and `role`, never by its name. An undeclared kind uses a neutral line. Each
task node shows its title and status, colored ready, blocked or finished.
#link(u("/links/"))[Task links] describes the edge kinds.

#cli-command("graph")
