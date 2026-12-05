#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Estimate each documentation page's reading time",
  x-kind: "docs",
  priority: ice(
    impact: 4,
    confidence: 0.9,
    ease: 6,
  ),
  difficulty: 3,
  tags: ("www", "docs", "stateless"),
  status: done(2026, 12, 5),
  x-assignee: "agent",
)

== AS-IS

A docs page doesn't tell a reader how long its prose takes.

+ Open `www/content/config.typ` in the built site.
+ 🔴 The page shows its title, lede and sections, and no reading-time estimate.


== TO-BE

- 🟢 Every article page shows `N min read` under its lede.
- 🟢 Prose counts at 200 words a minute and block code at 100.
- 🟢 Tables, figures, equations, terminal captures, diagrams, LSP demos and `#skim[...]` blocks stay out of the count.
- 🟢 A fixture pins the rules and `docs::check` runs it.
- 🟢 Every task template carries its own `== Goals` heading, so a filled slot cannot drop it.

```
$ grep -o '[0-9]* min read' www/public/mindtape/dsl/index.html
4 min read
```


== Source of truth

- `www/utils/readtime.typ`: the walk, the rates and the `#skim` markers.
- `www/templates/layout.typ`: the badge under the lede.
- `www/utils/readtime-test.typ`: the fixture that pins the rules.


== Changes

- `.just/docs.just`: run the fixture from `docs::check`.
- `docs/src/contributing/docs-site-build.typ`: document the mechanism.
- `www/assets/styles/main.css`: style the badge.
- `www/content/cli.typ`: skim the generated help tail.
- `www/templates/base.typ`: mark tables as skipped.
- `www/templates/layout.typ`: render the estimate.
- `www/utils/cli-ref.typ`: skim generated command descriptions.
- `www/utils/readtime.typ`: count prose and code, skip lookup surfaces.
- `www/utils/readtime-test.typ`: pin the counter's rules.
- `www/utils/ui.typ`: mark captures, diagrams and LSP demos.
- `docs/contributing/docs-site-build.md`: regenerate the edited deep dive.
- `.config/outdatty.lock`: re-record `dev-shell-docs`.
- `.mindtape/templates/*.typ`: carry the `== Goals` heading in the template body.
- `contrib/ask-refactoring/goals.sh`: splice only the goal verdicts.
- `contrib/ask-refactoring/goal-names.typ`: say the helper returns verdicts.
- `crates/mindtape-cli/tests/it/add_config_scaffold_e2e.rs`: expect one template heading.
- `crates/mindtape-cli/tests/it/sweep_goals_e2e.rs`: pin the verdict-only helper.


== Out of scope

- A reading-time line in each page's Markdown copy. The HTML badge is the first step.
- Per-page rate overrides. The rates stay one project constant.


== Dogfood

The docs site shows the estimate on every article page, and `#skim` keeps its reference material out of the count.

== Goals

+ #Helps(maintainer, to: match-docs-to-code)[the counter and its fixture keep the badge tied to the page source].
+ #Neutral(read-tasks-at-a-glance, guide-the-implementer, run-checks-at-the-write, keep-the-engine-agnostic, adopt-in-one-line, beat-markdown, keep-plain-files, explain-itself, keep-changes-safe, break-rather-than-hoard).

