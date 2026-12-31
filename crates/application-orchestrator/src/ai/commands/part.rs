//! What the AI can do with a promoted detail (`part`, ADR 0022): take it back into its window or
//! door. Promoting is a command for the window or door (`opening.rs`); the values of the detail
//! change with the general `changeObjectParameters`.

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static PART: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Part],
    listed_first: false,
    commands: &[AiCommand {
        name: "demotePart",
        // Another detail is another `part`: this one goes back first.
        covers: Covers::Fields(&["parameters.part"]),
        examples: &[example!(
            "demotePart",
            after: ["id-counters.json", "objects/wall-001/window-001.json"],
            changed: ["id-counters.json", "objects/wall-001/window-001.json"],
            deleted: ["objects/wall-001/part-001.json"]
        )],
    }],
};
