//! Die Bauteil-Liste (#224): every 3D Object of the open project with ID, type, name, Storey,
//! host and AI Access (#225), for the panel „Bauteile“ and later for the AI of M10. It
//! reads the Project Kernel's snapshot, not the scenes, because the scenes show only walls
//! and Subblocks (windows, doors) are no part of them. It changes nothing and is no Undo
//! Step.

use std::collections::BTreeMap;

use serde::Serialize;

use crate::{AiAccess, Orchestrator, OrchestratorError};

/// One component in the list of „Bauteile“.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ComponentEntry {
    /// The ID of the 3D Object, e.g. `wall-001`.
    pub id: String,
    /// The object type, e.g. `wall`, `window`.
    pub object_type: String,
    /// The name of the component; the list shows its ID without one.
    #[specta(optional)]
    pub name: Option<String>,
    /// The ID of the Base Storey. A Subblock has none of its own: it stands on that of its
    /// host.
    #[specta(optional)]
    pub storey_id: Option<String>,
    /// The ID of the host of a Subblock, e.g. the wall of a window.
    #[specta(optional)]
    pub host_id: Option<String>,
    /// Whether the AI may change the component (#225), switched by the Schloss of its row.
    /// Optional in TypeScript, so that a component without it is free.
    #[specta(optional)]
    pub ai_access: AiAccess,
    /// The quantities of the component by name (#318), derived and never stored; so far only
    /// those of a slab: `areaGross`, `areaNet`, `perimeter`, `edgeArea`, `volumeNet` and per
    /// layer `layer<n>Area` and `layer<n>Volume` (and `count`, `area`, `thickness`,
    /// `volume`), and of a window or door (#349): `roughWidth`, `roughHeight`, `roughArea`,
    /// `frameWidth`, `frameHeight`, `glassArea`, `frameShare`, `clearWidth` and `clearHeight`
    /// (door), `revealAreaInterior`, `revealAreaExterior`. Without any, none.
    #[specta(optional)]
    pub quantities: Option<BTreeMap<String, f64>>,
}

impl Orchestrator {
    /// The Bauteil-Liste: every 3D Object of the open project, in the order of the project.
    /// An error without an open project.
    pub fn component_list(&self) -> Result<Vec<ComponentEntry>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let locked = project_kernel::objects_locked_for_ai(snapshot);
        let outputs = project_kernel::derive_project_outputs(snapshot);
        Ok(snapshot
            .objects()
            .iter()
            .map(|object| ComponentEntry {
                id: object.id().to_string(),
                object_type: object.object_type().to_string(),
                name: object.name().map(str::to_string),
                storey_id: object.storey_references().first().cloned(),
                host_id: object.host_reference().map(str::to_string),
                ai_access: AiAccess::locked_if(locked.contains(object.id())),
                quantities: matches!(object.object_type(), "slab" | "window" | "door")
                    .then(|| {
                        outputs
                            .quantity_summaries()
                            .iter()
                            .find(|summary| summary.entity_id() == object.id())
                            .map(|summary| summary.quantities().clone())
                    })
                    .flatten(),
            })
            .collect())
    }
}
