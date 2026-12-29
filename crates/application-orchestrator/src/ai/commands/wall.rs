//! What the AI can do with walls.

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static WALL: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Wall],
    listed_first: true,
    commands: &[
        AiCommand {
            name: "adjustWalls",
            covers: Covers::Nothing,
            examples: &[example!(
                "adjustWalls",
                after: [
                    "objects/wall-002/object.json",
                    "objects/wall-003/object.json"
                ],
                changed: [
                    "objects/wall-002/object.json",
                    "objects/wall-003/object.json"
                ]
            )],
        },
        AiCommand {
            name: "createWall",
            covers: Covers::Nothing,
            examples: &[example!(
                "createWall",
                after: ["id-counters.json", "objects/wall-007/object.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "createWalls",
            covers: Covers::Nothing,
            examples: &[example!(
                "createWalls",
                after: [
                    "id-counters.json",
                    "objects/wall-007/object.json",
                    "objects/wall-008/object.json"
                ],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "curveWall",
            covers: Covers::Nothing,
            examples: &[example!(
                "curveWall",
                after: ["objects/wall-006/object.json"],
                changed: ["objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "joinCorners",
            covers: Covers::Fields(&["references.connections"]),
            examples: &[example!(
                "joinCorners",
                after: [
                    "objects/wall-003/object.json",
                    "objects/wall-004/object.json"
                ],
                changed: [
                    "objects/wall-003/object.json",
                    "objects/wall-004/object.json"
                ]
            )],
        },
        AiCommand {
            name: "moveCorner",
            covers: Covers::Fields(&["placement.axis"]),
            examples: &[example!(
                "moveCorner",
                after: ["objects/wall-006/object.json"],
                changed: ["objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "offsetWall",
            covers: Covers::Nothing,
            examples: &[example!(
                "offsetWall",
                after: ["objects/wall-006/object.json"],
                changed: ["objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "splitObjects",
            covers: Covers::Nothing,
            examples: &[example!(
                "splitObjects",
                after: [
                    "id-counters.json",
                    "objects/wall-001/object.json",
                    "objects/wall-005/object.json"
                ],
                changed: ["id-counters.json", "objects/wall-001/object.json"]
            )],
        },
        AiCommand {
            name: "splitWall",
            covers: Covers::Nothing,
            examples: &[example!(
                "splitWall",
                after: [
                    "id-counters.json",
                    "objects/wall-006/object.json",
                    "objects/wall-007/object.json"
                ],
                changed: ["id-counters.json", "objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "switchReferenceSides",
            covers: Covers::Nothing,
            examples: &[example!(
                "switchReferenceSides",
                after: ["objects/wall-006/object.json"],
                changed: ["objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "trimWall",
            covers: Covers::Nothing,
            examples: &[example!(
                "trimWall",
                after: [
                    "objects/wall-001/object.json",
                    "objects/wall-002/object.json"
                ],
                changed: [
                    "objects/wall-001/object.json",
                    "objects/wall-002/object.json"
                ]
            )],
        },
    ],
};
