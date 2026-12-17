// Query the evaluated document, not the spelling of a fence or task field.
#include sys.inputs.task

#context {
  let task = query(<mindtape>).first().value
  let files = ()
  if task.extras.at("x-kind", default: none) == "ux-change" {
    let inside = false
    for item in query(selector(heading).or(raw.where(block: true))) {
      if item.func() == heading {
        inside = item.body == [TO-BE]
      } else if inside {
        assert(
          item.has("label"),
          message: "label each TO-BE block with its example path",
        )
        files.push((str(item.label), item.text + "\n"))
      }
    }
  }
  [#metadata((
    task.extras.at("x-kind", default: none),
    task.fields.status.name,
    files,
  )) <result>]
}
