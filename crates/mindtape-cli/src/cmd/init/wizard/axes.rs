//! The `mt init` configuration axes: one enum per axis, its choices and their
//! TOML fragments.
//!
//! This is the declaration half. The walk that prompts a user over these axes,
//! and the composing of their answers, lives in [`super`]. The shared contract
//! between the two is [`super::Axis`]. The `super::axis!` macro, textually in
//! scope here because this module comes after it, generates each enum, its
//! [`super::Axis`] impl and its `clap::ValueEnum`.

use super::Axis;

axis!(Workflow ("Which statuses do you want?", default = Flow) {
    TodoDone = "todo-done": "todo and done, any move allowed"
        => include_str!("../axes/workflow_todo_done.toml"),
    Flow = "flow": "proposed, wip, blocked, done, cancelled, with fixed moves"
        => include_str!("../axes/workflow_flow.toml"),
    Gated = "gated": "made for agents, with a review step before done"
        => include_str!("../axes/workflow_gated.toml"),
    Personal = "personal": "inbox, next, waiting, someday"
        => include_str!("../axes/workflow_personal.toml"),
});

axis!(Priority ("How should tasks be ranked?", default = Off) {
    Off = "off": "no score; a task carries no priority"
        => "# priority: none; a task carries no score.\n",
    Ice = "ice": "an ICE score in low / normal / high bands"
        => "# priority: the mindtape:ice pack declares x-priority, scores it as\n\
            # derived.priority and names the bands: https://mlavrinenko.github.io/mindtape/packs/\n\
            extends = [\"mindtape:ice\"]\n",
});

axis!(Organization ("How do you want to organize tasks?", default = Folders) {
    Flat = "flat": "all in one tasks/ folder"
        => "# organization: one flat tasks/ root, no folder-derived tags.\n\
            [[tasks.roots]]\npath = \"tasks\"\n",
    Folders = "folders": "in folders under tasks/, each folder a tag"
        => "# organization: folders under tasks/ become tags automatically.\n\
            [[tasks.roots]]\npath = \"tasks\"\nderive-tags = true\n\n\
            [tasks.derive-tags]\nenabled = true\ncollect = [\"segments\"]\n",
});

axis!(Estimate ("Which units can an estimate use?", default = Off) {
    Off = "off": "any unit you like"
        => "# estimate: free-form, no unit allow-list.\n",
    DaysHours = "days-hours": "days and hours only"
        => "# estimate: days and hours.\n[tasks.estimate]\nunits = [\"days\", \"hours\"]\n",
});

axis!(Required ("What must every open task have?", default = None) {
    None = "none": "nothing extra"
        => "# required fields: nothing beyond the defaults.\n",
    Difficulty = "difficulty": "a difficulty rating"
        => "# required fields: difficulty on every open task.\n\
            [tasks.fields.x-difficulty]\ntype = { type = \"integer\", minimum = 0, maximum = 9 }\nrequired = \"not terminal\"\n",
});

axis!(Headers ("Which sections must a task body have?", default = Off) {
    Off = "off": "none, write the body any way you like"
        => "# body headers: no required sections.\n",
    Spec = "spec": "Summary, Acceptance criteria, Non-goals and Files"
        => include_str!("../axes/headers_spec.toml"),
});

axis!(Recurrence ("How do you write repeating tasks?", default = Off) {
    Off = "off": "with every(...) only"
        => "# recurrence: the built-in every(...) rules only.\n",
    Rrule = "rrule": "with every(...) or rrule(\"FREQ=...\")"
        => "# recurrence: also accept RFC-5545 rrule(\"FREQ=...\") strings.\n\
            # An rrule(...) is date-anchored, so it reads the date field\n\
            # [tasks.recur] due-field names. Declare it here.\n\
            [tasks.fields.x-due]\ntype = \"date\"\n\
            [tasks.recur]\nrrule = true\n",
});

/// The `spec` body-headers choice needs a template that produces its sections,
/// or the first `mt add` writes a task its own config rejects. Use the same
/// task template the `gated` preset does.
const SPEC_TEMPLATE: &str = include_str!("../presets/gated/templates/task.typ");

/// The `ice` priority choice adopts `mindtape:ice`, whose `x-priority` record
/// every open task must carry. The template writes it from one slot per leaf.
/// It carries the `spec` sections too, so it serves either headers choice.
const ICE_TEMPLATE: &str = include_str!("../axes/ice_template.typ");

impl Headers {
    /// Templates this choice must scaffold beside the config.
    pub(super) fn templates(self) -> Vec<(String, String)> {
        match self {
            Self::Off => Vec::new(),
            Self::Spec => vec![("task.typ".to_owned(), SPEC_TEMPLATE.to_owned())],
        }
    }
}

impl Priority {
    /// Templates this choice must scaffold beside the config. Only `ice` needs
    /// one: the pack requires a record the built-in template cannot write, and
    /// a record field is a hand edit at `mt add`.
    pub(super) fn templates(self) -> Vec<(String, String)> {
        match self {
            Self::Ice => vec![("task.typ".to_owned(), ICE_TEMPLATE.to_owned())],
            Self::Off => Vec::new(),
        }
    }
}
