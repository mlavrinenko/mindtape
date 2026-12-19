#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  title: "Check pack authorship when filing a practice",
  x-kind: "dev",
  tags: ("mt", "stateless"),
  x-assignee: "agent",
  status: accepted(2026, 12, 17),
  links: parent(
    "let-projects-define-their-tasks-and-share-their-practices.typ",
  ),
)

== AS-IS

A task can claim that a project owns a practice without showing how to write it.

+ Read the tests for `keep-the-engine-agnostic` and `adopt-in-one-line` in `truth/goals.typ`.
+ A pack that relies on a private rule can pass both tests.

== TO-BE

- Revise the test for `keep-the-engine-agnostic`. Keep `adopt-in-one-line` about sharing. At filing, require a working example or a description of the missing capability. A project can use config alone.
- Run the same case with the built-in date pack and with a pack in the project. Compare the due date column and the result of an overdue query. Repeat with a different field name to catch a special case in the binary.

```text
Built-in pack alone                    refuse the claim
Project pack with the same behavior    accept
Missing capability named               track the gap, not a finished practice
```

Reuse labelled examples under `TO-BE` for the project version. Decide which filings need evidence:

- Ask the author to declare a practice. This covers config and Typst but the author can forget.
- Check changes to built-in packs. Git can catch an omission at commit time, not at filing, and a practice can live outside a pack.
- Combine the two. Check the declaration at filing and use the pack diff as a backstop.

Do not infer a new practice from a goal verdict. Removing a restriction can help the same goal. For a missing capability, link the gap to work that can close it rather than counting a built-in as evidence.

== Changes

- `truth/goals.typ`: revise the policy test without adding a goal.
- `AGENTS.md`: regenerate the goals with `just docs md`.
- `truth/lib.typ`: check the evidence on work that introduces a practice.
- `.mindtape/config.toml`: run the check when filing and on the backlog.
- `.just/scripts/check-examples.sh`: exercise both packs in a temporary project and check the refusal case.

== Out of scope

- A private exception for a built-in pack. Bring any new public name to the owner before adding it.
