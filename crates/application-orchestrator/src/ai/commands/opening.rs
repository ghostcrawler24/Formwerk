//! What the AI can do with windows and doors alike, and with their types.

use project_kernel::{CadAttributeKind, ComponentKind};

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static OPENING: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Window, ComponentKind::Door],
    listed_first: false,
    commands: &[
        AiCommand {
            name: "moveOpenings",
            covers: Covers::Fields(&["parameters.opening.centerDistanceAlongHost"]),
            examples: &[example!(
                "moveOpenings",
                after: ["objects/wall-002/door-001.json"],
                changed: ["objects/wall-002/door-001.json"]
            )],
        },
        AiCommand {
            name: "multiplyOpening",
            covers: Covers::Nothing,
            examples: &[example!(
                "multiplyOpening",
                after: ["id-counters.json", "objects/wall-001/window-003.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "rehostOpening",
            covers: Covers::Fields(&["references.hostRef"]),
            examples: &[example!(
                "rehostOpening",
                after: ["objects/wall-004/window-002.json"],
                deleted: ["objects/wall-001/window-002.json"]
            )],
        },
        AiCommand {
            name: "fitOpenings",
            covers: Covers::Nothing,
            examples: &[example!(
                "fitOpenings",
                after: ["objects/wall-001/window-002.json"],
                changed: ["objects/wall-001/window-002.json"]
            )],
        },
        AiCommand {
            name: "flipOpenings",
            covers: Covers::Nothing,
            examples: &[example!(
                "flipOpenings",
                after: ["objects/wall-002/door-001.json"],
                changed: ["objects/wall-002/door-001.json"]
            )],
        },
        AiCommand {
            name: "resetToType",
            covers: Covers::Nothing,
            examples: &[example!(
                "resetToType",
                after: ["objects/wall-001/window-001.json"],
                changed: ["objects/wall-001/window-001.json"]
            )],
        },
        AiCommand {
            name: "takeIntoType",
            covers: Covers::Nothing,
            examples: &[example!(
                "takeIntoType",
                after: ["cad/window-types.json", "objects/wall-001/window-001.json"],
                changed: ["cad/window-types.json", "objects/wall-001/window-001.json"]
            )],
        },
        AiCommand {
            name: "saveAsType",
            covers: Covers::Nothing,
            examples: &[example!(
                "saveAsType",
                after: [
                    "cad/window-types.json",
                    "id-counters.json",
                    "objects/wall-001/window-001.json"
                ],
                changed: [
                    "cad/window-types.json",
                    "id-counters.json",
                    "objects/wall-001/window-001.json"
                ]
            )],
        },
        AiCommand {
            name: "changeOpeningTypes",
            covers: Covers::CadAttributes(&[
                CadAttributeKind::WindowType,
                CadAttributeKind::DoorType,
            ]),
            examples: &[example!(
                "changeOpeningTypes",
                after: ["cad/window-types.json"],
                changed: ["cad/window-types.json"]
            )],
        },
        AiCommand {
            name: "promotePart",
            covers: Covers::Nothing,
            examples: &[example!(
                "promotePart",
                after: [
                    "id-counters.json",
                    "objects/wall-001/part-001.json",
                    "objects/wall-001/window-001.json"
                ],
                changed: ["id-counters.json", "objects/wall-001/window-001.json"]
            )],
        },
    ],
};
