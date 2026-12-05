// The project helper `[tasks] emit-imports` names. `mt import` writes
// `#import "/lib.typ": *` into every task it rebuilds, so a body that calls
// `owner` still evaluates.
#let owner = "platform"
