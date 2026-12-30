//! What the AI can do with the Views, the Saved Views (#595) and the View Overrides (#596), which
//! are no components. No field is covered: `propose_patch` does not reach their files
//! (`project_files.rs`).

use super::super::examples::example;
use super::{AiCommand, AiRegistration, Covers};

pub(super) static VIEW: AiRegistration = AiRegistration {
    kinds: &[],
    listed_first: false,
    commands: &[
        AiCommand {
            name: "createSavedView",
            covers: Covers::Nothing,
            examples: &[example!(
                "createSavedView",
                after: ["id-counters.json", "saved-views/saved-view-002.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "changeSavedView",
            covers: Covers::Nothing,
            examples: &[
                example!(
                    "changeSavedView",
                    after: ["saved-views/saved-view-001.json"],
                    changed: ["saved-views/saved-view-001.json"]
                ),
                example!(
                    "changeSavedView-own",
                    after: ["saved-views/saved-view-001.json"],
                    changed: ["saved-views/saved-view-001.json"]
                ),
            ],
        },
        AiCommand {
            name: "createFloorPlanView",
            covers: Covers::Nothing,
            examples: &[example!(
                "createFloorPlanView",
                after: ["id-counters.json", "views/view-002/view.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "setViewOverride",
            covers: Covers::Nothing,
            examples: &[example!(
                "setViewOverride",
                after: ["id-counters.json", "views/view-001/overrides/override-002.json"],
                changed: ["id-counters.json"]
            )],
        },
        AiCommand {
            name: "resetViewOverrides",
            covers: Covers::Nothing,
            examples: &[example!(
                "resetViewOverrides",
                after: [],
                deleted: ["views/view-001/overrides/override-001.json"]
            )],
        },
    ],
};
