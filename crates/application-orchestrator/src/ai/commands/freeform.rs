//! What the AI can do with Freiformen and Objekte alike, the kinds that may be a Block as well as
//! a Subblock (ADR 0022). The host of a window or door is a wall and changes with
//! `rehostOpening` (`opening.rs`).

use project_kernel::ComponentKind;

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static FREEFORM: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Freeform, ComponentKind::GenericObject],
    listed_first: false,
    commands: &[AiCommand {
        name: "moveIntoBlock",
        covers: Covers::Fields(&["references.hostRef"]),
        examples: &[
            example!(
                "moveIntoBlock",
                after: [
                    "objects/wall-001/freeform-001.json",
                    "objects/wall-001/freeform-002.json"
                ],
                deleted: [
                    "objects/freeform-001/freeform-002.json",
                    "objects/freeform-001/object.json"
                ]
            ),
            example!(
                "moveIntoBlock-loesen",
                after: [
                    "objects/freeform-001/freeform-002.json",
                    "objects/freeform-001/object.json"
                ],
                deleted: [
                    "objects/wall-001/freeform-001.json",
                    "objects/wall-001/freeform-002.json"
                ]
            ),
        ],
    }],
};
