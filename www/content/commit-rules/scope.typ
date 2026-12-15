#import "../../utils/page.typ": page
#import "../../utils/ui.typ": terminal
#import "../../utils/site.typ": u
#import "../../utils/slices.typ": checked-slices, render-slices

#let meta = (
  route: "/commit-rules/scope/",
  label: "Task and tip scope",
  title: "Task and tip scope",
  summary: "Commit rules that read a task: once per task the commit touches, or once per task a range names.",
)
#metadata(meta) <page-meta>

#show: page.with(..meta)

A #link(u("/commit-rules/"))[commit rule] runs once per commit by default. Two
other scopes read a task instead: `scope = "task"` runs once for each task the
commit changes or names, and `scope = "tip"` once for each task a checked range
names, over the task as it stands at the range's newest commit.

#let parts = (
  ("task-scope", "a rule that runs once per task the commit touches"),
  ("tip-scope", "a rule that runs once per task a range names"),
)

#let slices = checked-slices(
  json("../../generated/commit-rules-config.json"),
  "commit-rules-config",
  ("trailer", "commit-scope", "task-scope", "tip-scope", "run"),
)

#raw(render-slices(slices, parts, comment: "#"), lang: "toml", block: true)

= Task scope

To check what a commit does to a task, such as closing it without any work,
use `scope = "task"`. It runs the rule once for each task the commit changes
or names in its trailer. The rule reads the
#link(u("/commit-rules/#commit-rules"))[commit's fields], and the task in one of
three states:

#table(
  columns: 2,
  table.header([Reads], [Holds]),
  [`head(<expr>)`],
  [The task before the commit's change. In a hook or working-tree check it is
    `HEAD`, or `HEAD^` under `git commit --amend`. In an `mt check --commits`
    range check it is the parent tree.],

  [`staged(<expr>)`],
  [The task after the commit's change. In a hook or working-tree check it is
    the index, which the commit records. In a range check it is the commit's
    own tree.],

  [`worktree(<expr>)`],
  [The task as it stands on disk. A hook or working-tree check reads it. A
    range check has no working tree.],

  [`named`], [Whether the trailer lists the task.],
  [`retires-other`],
  [Whether the commit retires a task other than this one. The head state holds
    it and the staged state doesn't. In a hook the head state is `HEAD` (or
    `HEAD^` under `git commit --amend`), and it holds a task the index lacks.
    In a range check the head state is the parent tree, and it holds a task the
    commit's tree lacks. A rename drops the old stem and `mt rm` removes the
    task. Both count. A change to its file, which `records-other` reads, is not
    a retirement.],

  [`records-other`],
  [Whether the commit changes a task file other than this one, as a record
    correction does. The task's own flip is not another file, so a close that
    changes nothing else still fails.],
)

A wrapper takes one #link(u("/filters/"))[filter expression] and evaluates it
against that state's task record and task set, so `ready`, `blocked` and
`tasks.filter(...).len()` read the tasks as they stand there. Inside a wrapper,
`exists` is false if the state has no file for the task, so
`head(exists) and not staged(exists)` is a deletion. As a value in a
comparison, a wrapper is the field's value in that state, as in
`worktree(status.name) == staged(status.name)`. `mt` refuses a bare task field,
because a reader could not tell which state the rule means.

`into("done")` is a prelude function. It matches when
`staged(status.name == "done") and not head(status.name == "done")`, the
commit that moves the task into status `done`. Pass any configured status name
as the argument.

A compared state may import a prelude this `mt` does not support. The hook then
warns and skips every task-scope rule. The `Refs` trailer check still runs, and
so do the commit-scope rules. `mt check --commits` skips a commit whose own
tree or parent tree imports an unsupported prelude, because a task rule cannot
read a state whose prelude does not load.

The `mindtape:tasks` pack's `flip-task-with-its-work` uses `retires-other` so
that a cleanup task closes in the commit that runs `mt rm` on other tasks,
though that commit stages nothing but task files. `records-other` lets a
record correction through: a task whose only work is one line of another
task's record starts and closes in the commit that edits it. The rule also
lets a task of `x-kind: "milestone"` close alone, because a milestone ends
through its leaves and has no work of its own. A task with no work at all
still needs `x-kind: "decision"` or `x-kind: "milestone"`, and the refusal names
both.

A breach gives the rule, then the task. Here `mt done` changed the task
file, but only the code sits in the index:

#terminal("commit-task-scope")

= Tip scope

A branch that works on a task should finish it. `scope = "tip"` runs the rule
once for each task a checked commit of a range names in its trailer, over the
task as it stands at the tip, the range's newest commit. Only
`mt check --commits` runs it, since `mt check --commit-msg` checks one commit
with no range. A tip rule
is an ordinary #link(u("/filters/"))[filter expression], like a
`[[tasks.rules]]` one: `status.name`, `ready`, `blocked` and
`tasks.filter(...).len()` read the tip's tasks, and there are no commit fields
or state wrappers. The `mindtape:tasks` pack has `finish-named-task-at-tip`,
which asserts `status.name != "wip"`, and the config above has the same rule as
`finish-named-tasks`. `mt` checks a task named in two commits once, and a
breach leads with the tip's id and gives the task. Here a branch starts a task
and never finishes it:

#terminal("commit-tip")

`mt` skips a task missing from the tip, because the range deleted or retired
it: it has no state to be wrong in. It skips a tip rule that calls
`changed(...)` like any rule that reads the working tree.

To refuse a branch at merge time, run `mt check --commits main..HEAD` in the
`pre-merge` hook of `wt merge`, or in CI.

= Check a range

A hook doesn't run under `git commit --no-verify`, so check the commits a
push contains in CI too. `mt check --commits <range>` checks every commit
`git rev-list` lists for the range, oldest first, with the same trailer check
and rules. The only difference is `in-range`, which is true here.

`mt` reads each commit against its first parent, and skips a merge by default,
as above. Pass `--check-merges` to read it like any other commit. The newest
commit still supplies the tip state when it is a merge. The tip rules then
apply to the tree the range ends on. `subject` and `refs` come from the message, and
`files` from what the commit changes against its first parent. `staged(...)`
reads the commit's tree and `head(...)` the parent's. A task ref must give a
task the commit's tree holds. A past commit has no working tree, so `mt` skips
a rule that calls `worktree(...)` or `changed(...)`, and says so once.
`count_paths(files, …)` reads the commit's own files, so it still runs. `mt`
skips a commit whose tree or parent tree imports an unsupported prelude
version, with one warning per version naming the version and the set. Its
refs never reach
the rules. A skipped tip state also skips the tip rules. `mt` lists
only commits with something to report, each with its lines indented below it:

#terminal("commit-range")
