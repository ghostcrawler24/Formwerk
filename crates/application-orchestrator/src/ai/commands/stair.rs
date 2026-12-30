//! What the AI can do with stairs.

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static STAIR: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Stair],
    listed_first: false,
    commands: &[
        AiCommand {
            name: "createStair",
            covers: Covers::Nothing,
            examples: &[example!(
                "createStair",
                after: ["id-counters.json", "objects/stair-001/object.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "editWalkingLine",
            covers: Covers::Fields(&["placement.walkingLine"]),
            examples: &[example!(
                "editWalkingLine",
                after: ["objects/stair-001/object.json"],
                changed: ["objects/stair-001/object.json"]
            )],
        },
    ],
};
