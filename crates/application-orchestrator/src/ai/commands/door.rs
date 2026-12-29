//! What the AI can do with doors alone; with windows and doors alike: `opening.rs`.

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static DOOR: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Door],
    listed_first: false,
    commands: &[AiCommand {
        name: "createDoor",
        covers: Covers::Nothing,
        examples: &[example!(
            "createDoor",
            after: ["id-counters.json", "objects/wall-004/door-002.json"],
            changed: ["id-counters.json"]
        )],
    }],
};
