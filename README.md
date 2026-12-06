<!-- Generated from docs/src/readme.typ by `just docs md`. Do not edit; edit the source. -->

<h1 align="center"><img src="https://raw.githubusercontent.com/mlavrinenko/mindtape/main/www/assets/images/logo.svg" alt="Mindtape" width="120" /><br />
 Mindtape</h1>

<h4 align="center">Tasks as code. A tracker in your repo, one Typst file per task, checked against your own rules. Write rules in <code>.mindtape/config.toml</code>, and <code>mt check</code> runs them over every task and commit.</h4>

<h4 align="center"><a href="https://mlavrinenko.github.io/mindtape/">Documentation</a> · <a href="https://mlavrinenko.github.io/mindtape/quickstart/">Quickstart</a></h4>

---

Here's a real task.

[`examples/api-service/tasks/throttle-failed-logins-per-ip.typ`](https://github.com/mlavrinenko/mindtape/blob/main/examples/api-service/tasks/throttle-failed-logins-per-ip.typ)

````typ
#import "@local/mindtape:0.8.0": *
#show: task.with(
  title: "Throttle failed logins per IP",
  x-kind: "feat",
  priority: ice(impact: 7, confidence: 0.7, ease: 4),
  status: proposed(2026, 9, 28),
  estimate: (src-files: 2),
  tags: ("stateless",),
  links: depends-on("add-redis-client.typ"),
)

== AS-IS
Login answers as fast as a script can guess, with no limit per IP.

+ Run `for i in $(seq 50); do curl -so /dev/null -w '%{http_code} ' -d user=ada -d password=x localhost:8080/login; done`.
+ 🔴 It prints `401` fifty times. A script can guess passwords as fast as the server answers.

== TO-BE
- 🟢 After 10 failed logins from one IP in 10 minutes, `/login` returns `429` with a `Retry-After` header.

```sh
$ for i in $(seq 11); do curl -so /dev/null -w '%{http_code} ' -d user=ada -d password=x localhost:8080/login; done
401 401 401 401 401 401 401 401 401 401 429
$ curl -si -d user=ada -d password=x localhost:8080/login | grep -i '^retry-after:'
retry-after: 600
```

== Changes
- `src/auth/limiter.rs`, new: count failures per IP in Redis, each count expiring after 10 minutes.
- `src/auth/login.rs`: ask the limiter before checking the password, and record each failure.

== Alternatives
- A counter in process memory. Each replica would count on its own, so three replicas would allow 30 tries.

== Out of scope
- Locking accounts by username, which needs its own unlock flow.
````

And here’s how `mt ls` lists it, with the rest of the backlog.

```
$ mt ls
SLUG#  STATUS    READY       PRIORITY  DUE         TITLE
zpz    proposed  ▶ ready     🔴 red    2026-10-02  Index the orders by customer
qre    wip       ▶ ready     🟡 amber              Reject expired sessions on token refresh
05c    proposed  ▶ ready     🟡 amber  2026-10-05  Rotate the JWT signing key
ygv    proposed  ▶ ready     🟡 amber  2026-10-03  Document the webhook retry policy
re8    proposed  ▶ ready     🟡 amber              Add a Redis client to the app state
8f7    wip       ▶ ready     🟡 amber              Harden session tokens
4ze    proposed  ▶ ready     🟢 green  2026-10-20  Replace the deprecated search client
9ds    proposed  🔒 blocked  🟡 amber              Verify webhooks with the acme-pay SDK
2q0    proposed  🔒 blocked  🟢 green              Throttle failed logins per IP

9 of 14 tasks · default view (!terminal && (miss(start) || start <= now()))
```

## Bring your own rules

No rule is hardcoded in Mindtape. Every check is a few lines of config, either yours or from the `mindtape:tasks` pack that ships alongside. Here’s what `mt` says when a task breaks one.

| Recipe | What it does | What `mt` prints |
| --- | --- | --- |
| [Split oversized tasks](https://mlavrinenko.github.io/mindtape/split-oversized-tasks/) | Cap how many source files a task may touch when it takes judgment, so a big design gets split before it’s filed. | `error: <new task from template 'task'>:2: rules.judgment-stays-small: split the decision from the mechanical edits, so each task plans 5 source files or fewer` |
| [Require a task shape](https://mlavrinenko.github.io/mindtape/require-a-task-shape/) | Refuse a task that doesn’t say where it starts, what done looks like and which files change. | `error: missing required slots: 'to-be', 'changes', 'out-of-scope'` |
| [Start titles with a verb](https://mlavrinenko.github.io/mindtape/start-titles-with-a-verb/) | Refuse a task whose title doesn’t start with a verb, so each line of a list says what the task does. | `error: <new task from template 'task'>:2: rules.start-title-with-verb: start the title with an imperative verb` |
| [Tie work to your goals](https://mlavrinenko.github.io/mindtape/tie-work-to-goals/) | Make every task say how it serves your goals, and refuse one that helps none of them. | `error: <new task from template 'task'>:4: rules.goals: the task helps no goal; if nothing justifies it, cancel it` |
| [Limit work in progress](https://mlavrinenko.github.io/mindtape/limit-work-in-progress/) | Allow one milestone and one task in progress, and refuse to start a task before the tasks it depends on are done. | `error: tasks/add-redis-client.typ:2: rules.one-task: finish the task in progress before you start another` |
| [Wait on upstream](https://mlavrinenko.github.io/mindtape/wait-on-upstream/) | Hold a task until a command says the release it needs has landed, and free it the moment it has. | `error: status requires an unblocked task: 'wip'` |
| [Trace commits to tasks](https://mlavrinenko.github.io/mindtape/trace-commits-to-tasks/) | Refuse a commit that doesn’t point at a task, then ask which tasks changed a file before you edit it. | `error: .git/COMMIT_EDITMSG: commits.rules.name-task-in-refs-trailer: name the task this commit works on in a` `Refs: <stem>` `footer` |

## The elephant in the room: Typst vs Markdown + frontmatter

Why pick [Typst](https://typst.app/) over Markdown to power a local task tracker? Here are a few reasons.

1. **Language server autocompletion.** `task` declares every field as a named parameter, so your editor completes field names and flags a misspelled one.
2. **Shared helpers.** `#import` your own Typst module to fill tasks the way you like.
3. **Computed fields.** Fill a field with an expression, like `due: release - duration(days: 14)`. Change `release` in your shared module, and every deadline changes.
4. **Links that don’t rot.** A link is a path `mt check` resolves, so a dead one fails the check. `mt mv` renames a task and rewrites every link to it.
5. **Custom validators.** Bring your own checks by writing a Typst function. See [Self-validating tasks](https://mlavrinenko.github.io/mindtape/self-validating-tasks/).

## Install

```sh
cargo install mindtape-cli
```

[Quickstart](https://mlavrinenko.github.io/mindtape/quickstart/) covers prebuilt binaries, a Nix dev shell and a first project from `mt init` to `mt check`.

## Documentation

- **Start**: [Quickstart](https://mlavrinenko.github.io/mindtape/quickstart/) · [Read many projects](https://mlavrinenko.github.io/mindtape/read-many-projects/) · [Concepts](https://mlavrinenko.github.io/mindtape/concepts/) · [Comparison](https://mlavrinenko.github.io/mindtape/comparison/)
- **Tasks**: [Task files](https://mlavrinenko.github.io/mindtape/task-files/) · [Task DSL](https://mlavrinenko.github.io/mindtape/dsl/) · [Task links](https://mlavrinenko.github.io/mindtape/links/) · [Recurring tasks](https://mlavrinenko.github.io/mindtape/recurring/) · [Templates & slots](https://mlavrinenko.github.io/mindtape/templates/) · [Derived tags](https://mlavrinenko.github.io/mindtape/derived-tags/)
- **Fields**: [Statuses](https://mlavrinenko.github.io/mindtape/statuses/) · [Priority](https://mlavrinenko.github.io/mindtape/priority/) · [Estimates](https://mlavrinenko.github.io/mindtape/estimates/) · [Views & dictionaries](https://mlavrinenko.github.io/mindtape/named-sets/)
- **Checks**: [Rules](https://mlavrinenko.github.io/mindtape/rules/) · [Packs](https://mlavrinenko.github.io/mindtape/packs/) · [Commit rules](https://mlavrinenko.github.io/mindtape/commit-rules/) · [Hooks](https://mlavrinenko.github.io/mindtape/hooks/)
- **Reference**: [CLI reference](https://mlavrinenko.github.io/mindtape/cli/) · [Filter language](https://mlavrinenko.github.io/mindtape/filters/) · [Conditions](https://mlavrinenko.github.io/mindtape/conditions/) · [Columns](https://mlavrinenko.github.io/mindtape/columns/) · [Configuration](https://mlavrinenko.github.io/mindtape/config/) · [Canonical schema](https://mlavrinenko.github.io/mindtape/schema/)
- **Integrate**: [Self-validating tasks](https://mlavrinenko.github.io/mindtape/self-validating-tasks/) · [For AI agents](https://mlavrinenko.github.io/mindtape/agents/) · [Import & export](https://mlavrinenko.github.io/mindtape/import-export/) · [Internals](https://mlavrinenko.github.io/mindtape/internals/)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE).
