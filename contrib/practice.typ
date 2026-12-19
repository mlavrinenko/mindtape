// Use the same evidence check as filing. Follow only implementation links.
#import "/truth/practice.typ": evidence
#include sys.inputs.task

#context {
  let task = query(<mindtape>).first().value
  let links = task.fields.links
  let items = query(selector(heading).or(metadata).or(raw.where(block: true)))
  let work = links.filter(l => l.kind == "implements").map(l => l.task)
  let ux = task.extras.at("x-kind", default: none) == "ux-change"
  let approved = (
    ux
      and task.fields.status != none
      and task.fields.status.name in ("accepted", "wip", "done")
  )
  let claims = if ux and not approved { (:) } else { evidence(items, links) }
  [#metadata((claims, work, approved)) <result>]
}
