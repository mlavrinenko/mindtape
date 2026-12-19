#import "/truth/prelude/2/lib.typ": *

#show: task.with(
  x-kind: "milestone",
  title: "Try an invoice as a second kind of Typst record",
  x-assignee: "agent",
  tags: ("substrate",),
  links: (),
  status: proposed(2026, 12, 19),
)

== AS-IS

An invoice and a task can both be Typst files. We do not know which parts of loading, listing and editing a record need task semantics.

== TO-BE

Try one invoice with a customer and a payment state in a disposable project. List unpaid invoices, mark one paid and refuse a helper that ignores the edit. Record each step that forces a task concept on the author.

Compare project config alone with a small consumer of the existing Typst crates. Recommend keeping the boundary, moving a shared operation upstream or building a separate tool. Do not start a new crate or rename product concepts in the experiment.
