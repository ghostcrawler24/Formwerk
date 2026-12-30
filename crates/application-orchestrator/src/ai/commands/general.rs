//! What the AI can do that belongs to no Component Kind: the changes that take components of
//! any kind, and the Storeys.

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static GENERAL: AiRegistration = AiRegistration {
    kinds: &[],
    listed_first: true,
    commands: &[
        AiCommand {
            name: "changeObjectParameters",
            covers: Covers::Parameters,
            examples: &[
                example!(
                    "changeObjectParameters",
                    after: ["objects/wall-002/object.json"],
                    changed: ["objects/wall-002/object.json"]
                ),
                example!(
                    "changeObjectParameters-slab",
                    after: ["objects/slab-001/object.json"],
                    changed: ["objects/slab-001/object.json"]
                ),
            ],
        },
        AiCommand {
            name: "changeStoreys",
            covers: Covers::Storeys,
            examples: &[example!(
                "changeStoreys",
                after: ["id-counters.json", "storeys.json", "views/view-001/view.json"],
                changed: ["id-counters.json", "storeys.json"]
            )],
        },
        AiCommand {
            name: "deleteObjects",
            covers: Covers::Nothing,
            examples: &[example!(
                "deleteObjects",
                after: ["id-counters.json"],
                changed: ["id-counters.json"],
                deleted: ["objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "moveObjects",
            covers: Covers::Fields(&["placement.axis"]),
            examples: &[example!(
                "moveObjects",
                after: ["objects/wall-006/object.json"],
                changed: ["objects/wall-006/object.json"]
            )],
        },
        AiCommand {
            name: "moveToStoreys",
            covers: Covers::Nothing,
            examples: &[example!(
                "moveToStoreys",
                after: ["objects/wall-003/object.json"],
                changed: ["objects/wall-003/object.json"]
            )],
        },
        AiCommand {
            name: "transformObjects",
            covers: Covers::Nothing,
            examples: &[example!(
                "transformObjects",
                after: ["objects/wall-006/object.json"],
                changed: ["objects/wall-006/object.json"]
            )],
        },
    ],
};
