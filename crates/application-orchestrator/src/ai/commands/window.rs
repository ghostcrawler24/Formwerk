//! What the AI can do with windows alone; with windows and doors alike: `opening.rs`.

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static WINDOW: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Window],
    listed_first: false,
    commands: &[AiCommand {
        name: "createWindow",
        covers: Covers::Nothing,
        examples: &[example!(
            "createWindow",
            after: ["id-counters.json", "objects/wall-001/window-001.json"],
            changed: ["id-counters.json"]
        )],
    }],
};
