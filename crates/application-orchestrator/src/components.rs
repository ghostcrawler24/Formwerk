//! Die Bauteil-Liste (#224): every 3D Object of the open project with ID, type, name, Storey,
//! host and AI Access (#225), for the panel „Bauteile“ and later for the AI of M10. It
//! reads the Project Kernel's snapshot, not the scenes, because the scenes show only walls
//! and Subblocks (windows, doors) are no part of them. It changes nothing and is no Undo
//! Step.

use std::collections::{BTreeMap, HashMap};

use project_kernel::{
    ComponentKind, HostChain, ProjectSnapshot, component_module, component_quantities,
    objects_locked_for_ai,
};
use serde::Serialize;

use crate::{AiAccess, Orchestrator, OrchestratorError, Stage};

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
    /// The ID of the Base Storey; for a Subblock at any depth that of its topmost Block, none
    /// if its hosts lead to no Block.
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

/// Whether the list shows the quantities of `kind` ([`ComponentEntry::quantities`]), as its
/// module says.
fn lists_quantities(kind: &ComponentKind) -> bool {
    component_module(kind).is_some_and(|module| module.lists_quantities())
}

/// The quantities of the components whose kind [`lists_quantities`] by their ID.
pub(crate) type ListedQuantities = HashMap<String, BTreeMap<String, f64>>;

impl Orchestrator {
    /// The Bauteil-Liste: every 3D Object of the open project, in the order of the project.
    /// An error without an open project. Its time is the stage [`Stage::Quantities`]; the
    /// quantities, a run of it, are made by the first list of each state (#497).
    pub fn component_list(&self) -> Result<Vec<ComponentEntry>, OrchestratorError> {
        let project = self.current_project()?;
        let quantities = project.quantities.get_or_init(|| {
            self.profiler.time(Stage::Quantities, || {
                let kinds = ComponentKind::KNOWN
                    .into_iter()
                    .filter(lists_quantities)
                    .collect::<Vec<_>>();
                component_quantities(&project.snapshot, &project.derived, &kinds)
            })
        });
        Ok(self
            .profiler
            .time_only(Stage::Quantities, || entries(&project.snapshot, quantities)))
    }
}

/// The entry of every 3D Object of `snapshot`, in its order, with its `quantities`.
fn entries(snapshot: &ProjectSnapshot, quantities: &ListedQuantities) -> Vec<ComponentEntry> {
    let locked = objects_locked_for_ai(snapshot);
    snapshot
        .objects()
        .iter()
        .map(|object| ComponentEntry {
            id: object.id().to_string(),
            object_type: object.object_type().to_string(),
            name: object.name().map(str::to_string),
            storey_id: HostChain::of(snapshot, object)
                .base_storey()
                .map(str::to_string),
            host_id: object.host_reference().map(str::to_string),
            ai_access: AiAccess::locked_if(locked.contains(object.id())),
            quantities: lists_quantities(object.kind())
                .then(|| quantities.get(object.id()).cloned())
                .flatten(),
        })
        .collect()
}
