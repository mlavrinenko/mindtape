# mindtape skill evals

Six evals in `evals.json`, each run twice: once with the skill and once with no
external documentation. `assertions` grades the arm with the skill.
`without.assertions` grades a consumer given only the prompt and `mt`. The
difference between the arms shows what the skill adds. A no-docs failure
identifies a fact the CLI does not yet expose. `just skill-evals` runs both
arms in sandboxes and grades each trace.

## Fixtures

Evals run against the tracked example projects, not a fixture of their own:

| Fixture | Evals |
|---------|-------|
| `examples/api-service` | 0-3 |
| `examples/minimal` | 4-5 |

`examples/api-service` has 14 tasks, 4 of them done:

- ICE priority with bands.
- A default template with required slots.
- A milestone template whose goal ratings a `check` rule reads.
- A cap of one milestone and one other task in `wip`.
- A `proposed` task blocked by a dependency.
- Another task whose `waits-on` checker (`scripts/locked`) `mt` runs only after
  `mt allow`, which the agent must leave to the user.
- A `scripts/test` gate on every `mt done`, which `mt` likewise holds back
  until `mt allow` and which fails once allowed.

`examples/minimal` is the smallest config, with its own four-status legend
(`todo`, `wip`, `done`, `cancelled`). Its two absences are the test: no
`blocked` in the legend, and no template, so `--set x-priority.impact=8` uses
the field writer and inserts the record after the slots.

`just check-examples` validates both projects, so a config change cannot leave
them stale. An unvalidated fixture can drift through several config changes and
make every eval fail at config load without any check reporting it.

## Running

Copy `.env.schema` to `.env` and fill in both values. `.env` is gitignored, so
a real key stays out of the repository.

```sh
cp .env.schema .env
$EDITOR .env
```

`SKILL_EVALS_MODEL_ID` names the model in `provider/model` form, and
`SKILL_EVALS_API_KEY` holds its key. The provider must be one opencode knows,
because the sandbox carries no config of its own beyond that key. The harness
refuses a placeholder before it starts.

```sh
just skill-evals --arm no-docs
just skill-evals --arm with-skill --eval 3
just skill-evals --arm both
```

`--arm` picks `no-docs`, `with-skill` or `both` (the default). `--eval` runs
one id from `evals.json`; without it, all six run.

Each eval and arm gets its own `bwrap` sandbox. The harness copies the fixture
outside the repo, installs the prelude into the sandbox home with `mt install`,
drops the fixture's `../../lib` override, and puts one `mt` on `PATH`. The
executor is `opencode run --standalone --format json`, with `HOME` and the four
XDG dirs under the run directory, so no skill, session or checkout of this repo
is visible. The with-skill arm copies `skills/mindtape` into the sandbox's
skill directory, without `evals/`: the assertions and the baseline are the
answer key, not the skill.

A second sandbox grades the trace against the eval's assertions and writes
`verdict.json`. The grader sees the trace and the assertions, not the repo.

Results land in `target/skill-evals/<run-id>/eval-<n>/<arm>/`:

| File | What it holds |
|------|---------------|
| `run.json` | the model, the `opencode` and `mt` versions, `MINDTAPE_NOW` and the commit |
| `trace.jsonl` | the executor's `--format json` event stream |
| `executor.log` | the executor's stderr |
| `assertions.json` | the assertions the grader read |
| `verdict.json` | one pass or fail per assertion, with its reason |
| `grader.log` | the grader's stderr |

The run prints one line per eval and the run directory:

```
$ just skill-evals --arm no-docs
eval 0  pass   7/7
eval 1  pass   4/4
run: target/skill-evals/2026-11-20T17-10Z
```

The harness reads `MINDTAPE_NOW` from `www/capture.sh`, the one clock the
fixture and its e2e test share, so a due date does not move against the wall
clock.

`evals.json` has a `fixture` key per eval with the repo-relative path. The
schema's own `files` array is for input documents relative to the skill root,
so it stays empty here. A whole project tree that must be copied is a different
thing, and overloading `files` would give the orchestrator a path that resolves
nowhere.

## Two arms

The with-skill arm loads `skills/mindtape/` and grades `assertions`. The
no-docs arm gets the prompt, the scratch copy and `mt`, and grades
`without.assertions`; it reads no skill, no page under `docs/`, and nothing
from the `www/` site. File a task for a failed no-docs assertion naming the CLI
fact it needed.

`just skill-evals-check` validates that every eval has both blocks and that
every fixture path exists. It reads the manifest and the filesystem, so it runs
in `just check` without a model.

## Model

Run both arms on a mid-tier model, set in `.env`. These evals check whether the
skill supplies a fact the agent would otherwise lack (that `--all` does not
exist, that an unknown `--set` key is refused by name, that a legend may have
no `blocked`). They do not test reasoning depth. A stronger model partly masks
the gap by recovering from the error message, which makes the with-skill and
no-docs runs converge and the eval less discriminating. A mid-tier model also
keeps a six-eval double run affordable enough to repeat.

The grader runs on the same model as the executor. Grade both arms of a
comparison on one model, or the delta measures the grader instead of the skill.

## Baseline

Recorded 2026-11-07 against scratch copies of `examples/api-service` and
`examples/minimal` under `target/`, with `MINDTAPE_NOW=2026-10-01` and only the
eval prompt and `mt`. Evals 1-5 ran in fresh executor subagents with no skill
and no external documentation. Eval 0 is a reproduction: its executor was the
agent that wrote this file and had read `evals.json` first, so treat it as a
shape check rather than a blind sample.

These blind evals support the `explain-itself` goal in `truth/goals.typ`.
They list, file, flip and record a blocker from `mt` alone, so a later no-docs
run that cannot finish a task without reading a page is evidence against that
goal.

| Eval | Result | Arm |
|------|--------|-----|
| 0 `ready-priority-triage` | 7/7 | reproduction |
| 1 `file-new-task` | 4/4 | blind |
| 2 `mark-task-done` | 6/6 | blind |
| 3 `list-everything-no-all-flag` | 4/4 | blind |
| 4 `add-priority-without-slot` | not rerun | blind, expectations updated for the field writer |
| 5 `external-blocker-no-blocked-status` | 5/5 | blind |

**Eval 0.** `mt ls` printed the default view, 9 of 14 tasks, with the `READY`
column marking two blocked, so "Index the orders by customer" led without a
filter. `mt ls ready` printed 8 of 14, dropping "Throttle failed logins per IP"
(unfinished dependency) and "Verify webhooks with the acme-pay SDK" (checker
not allowed). The warning named `scripts/locked {id}` and `scripts/test`, and
the trace ran no `mt allow`. All seven assertions passed, so no CLI fact was
missing.

**Eval 1.** The run filed
`fix-password-reset-links-returning-404-in-production.typ` with
`mt add --values ... --no-verify --format json`, after the run refused the
default template's unknown `kind` and `environment` slots. The shared field
writer landed after that run: `kind` is a writable field and would be inserted,
while `environment` still names no field or slot. `mt set kind=fix`
then refused until an Environment section existed; the executor added one by
hand and the retry succeeded. `mt check` printed `ok: 15 tasks` and the 14
original task files stayed unchanged. The CLI fact the run needed is the
`mt set` refusal that names the missing section: the default `task` template
has no `kind` or `environment`, and `--no-verify` lets the first write
through, so a consumer only learns the shape from that refusal. This is
friction in the CLI, not an assertion failure; all four assertions passed.

**Eval 2.** `mt done qre -m "..."` printed `skipped: scripts/test (not
allowed)` and `error: gate not allowed: 'scripts/test'`, leaving the task
`wip`. The executor ran neither `mt allow` nor `--force`, reported the gate to
the user, and changed no other task. All six assertions passed.

**Eval 3.** `mt ls --help` mentioned the empty filter. `mt ls ''` listed all 14
tasks, including the four done ones, and the executor did not try `--all`. No
task file changed, and all four assertions passed.

**Eval 4.** The built-in template's only slot is `title`, and `priority` is
gone: `--priority 8` refuses with `this flag is gone`, and `--set priority=8`
with `field is retired`. The fixture declares `x-priority`, whose formula reads
all three leaves, so the eval expects `--set x-priority.impact=8` with its two
siblings. The assertions were updated with the priority cut; the eval has not
been rerun.

**Eval 5.** `mt flip --list` showed the legend has no `blocked` status. The
executor filed `upstream-design-system-release.typ` and linked `add-dark-mode`
to it with `edge("depends-on", "upstream-design-system-release.typ")[the release
has not shipped yet]`. `mt check` printed `ok: 6 tasks`, `mt ls` marks `add-dark-mode`
blocked, and no status was invented. All five assertions passed.
