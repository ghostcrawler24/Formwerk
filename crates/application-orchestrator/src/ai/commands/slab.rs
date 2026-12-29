//! What the AI can do with slabs.

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static SLAB: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Slab],
    listed_first: false,
    commands: &[
        AiCommand {
            name: "createSlab",
            covers: Covers::Nothing,
            examples: &[example!(
                "createSlab",
                after: ["id-counters.json", "objects/slab-001/object.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "createSlabFromWalls",
            covers: Covers::Nothing,
            examples: &[example!(
                "createSlabFromWalls",
                after: ["id-counters.json", "objects/slab-001/object.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "createSlabCutout",
            covers: Covers::Nothing,
            examples: &[example!(
                "createSlabCutout",
                after: ["objects/slab-001/object.json"],
                changed: ["objects/slab-001/object.json"]
            )],
        },
        AiCommand {
            name: "editSlabOutline",
            covers: Covers::Fields(&["placement.outline", "placement.cutouts", "parameters.size"]),
            examples: &[example!(
                "editSlabOutline",
                after: ["objects/slab-001/object.json"],
                changed: ["objects/slab-001/object.json"]
            )],
        },
        AiCommand {
            name: "editSlabSlope",
            covers: Covers::Fields(&["parameters.slopes", "parameters.slopeDividers"]),
            examples: &[example!(
                "editSlabSlope",
                after: ["objects/slab-001/object.json"],
                changed: ["objects/slab-001/object.json"]
            )],
        },
    ],
};
