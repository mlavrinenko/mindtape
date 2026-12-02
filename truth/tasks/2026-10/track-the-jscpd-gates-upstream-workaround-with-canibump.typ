#import "@local/mindtape:0.3.0": *
#import "/truth/lib.typ": *

#show: task.with(
  title: "Track the jscpd gate's upstream workaround with canibump",
  x-kind: "dev",
  priority: ice(
    impact: 3,
    confidence: 0.8,
    ease: 8,
  ),
  difficulty: 2,
  tags: ("tooling",),
  estimate: (src-files: 2),
  x-goals: (
    product: (
      readable-tasks: neutral,
      implementable-tasks: neutral,
      enforced-practice: neutral,
      cheap-adoption: neutral,
      typst-over-markdown: neutral,
      plain-files: neutral,
    ),
    process: (
      sound-codebase: helps[a workaround that waits on upstream says when it can go, instead of outliving its reason],
      docs-match-code: neutral,
    ),
  ),
  assignee: "agent",
  status: cancelled(
    2026,
    10,
    28,
  )[the jscpd fork's `--new-only` removed the filter this blocker was to track],
  links: depends-on(
    "gate-on-new-jscpd-clones-renamed-and-near-miss-copies-included.typ",
  )
    + depends-on("track-the-sweeps-repeats-arm-with-canibump.typ"),
)

== AS-IS

+ Read `.just/scripts/lint-dry.sh`.
+ 🔴 It filters jscpd's JSON report down to the new clones with `jq`, because under `--baseline` every reporter prints all clones, old ones included. The code never says when upstream fixes that. The filter stays after its reason has left.


== TO-BE

- 🟢 `.config/canibump.toml` holds a blocker on the upstream jscpd issue for new-only reports, and `just canibump` says when the filter can go.


== Changes

- `.config/canibump.toml`: the blocker, beside the one the repeats arm waits on.
- `.just/scripts/lint-dry.sh`: a link to the issue in its header comment, which a `canibump` scan then finds listed.


== Rollback

- Revert the commit. The filter stays, untracked.


== Out of scope

- Posting the upstream issue, which the maintainer does from the draft in `var/`. File this task's blocker once that issue exists.


== Dogfood

This repo's `just canibump` reports the jscpd blocker.
