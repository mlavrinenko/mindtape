// Query the evaluated document, not the spelling of a fence or task field.
#include sys.inputs.task

#context {
  let task = query(<mindtape>).first().value
  let files = ()
  let kind = task.extras.at("x-kind", default: none)
  let status = if task.fields.status != none { task.fields.status.name }
  if (
    kind == "ux-change"
      and (sys.inputs.drafts == "1" or status in ("accepted", "wip", "done"))
  ) {
    let inside = false
    for item in query(selector(heading).or(raw.where(block: true))) {
      if item.func() == heading {
        inside = item.body == [TO-BE]
      } else if inside {
        assert(
          item.has("label"),
          message: "label each TO-BE block with its example path",
        )
        let data = if item.lang == "delete" {
          assert(item.text == "", message: "leave a deletion block empty")
          none
        } else if item.text == "" {
          ""
        } else {
          item.text + "\n"
        }
        files.push((str(item.label), data))
      }
    }
  }
  [#metadata((kind, status, files)) <result>]
}
