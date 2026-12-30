//! Project state: what the UI shows of the open project, as plain data. Everything in it
//! comes from the Project Kernel, the scenes from the geometry engine and the names of the
//! next Undo Steps from the orchestrator's history; this module only copies it into types
//! without kernel types, so it can cross to the UI.

use std::path::PathBuf;

use project_kernel::{
    CadAttributeKind, ValidationDiagnostic, ValidationReport, ValidationSeverity,
    format_project_record_path,
};
use serde::Serialize;

use crate::history::{Direction, History};
use crate::renovation_filter::RenovationFilter;
use crate::{
    AllStoreysScene, GeometryHint, MovedId, OpenProject, OrchestratorError, ProjectUnits,
    StoreyScene, WorkingChanges,
};

/// State of the open project after every operation.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectState {
    /// The project folder.
    pub folder: PathBuf,
    /// Project name from `project.json`; empty if the kernel cannot read one.
    pub name: String,
    /// The units of the Project Settings, in which the UI shows and takes lengths and
    /// angles; the defaults where `project.json` has none.
    pub units: ProjectUnits,
    /// The project's Storeys in the order of `storeys.json`.
    pub storeys: Vec<ProjectStorey>,
    /// Validation Errors and Warnings of the Project Kernel, in its order.
    pub diagnostics: Vec<ProjectDiagnostic>,
    /// Geometry hints: the walls the geometry engine rejected, next to the diagnostics.
    pub geometry_hints: Vec<GeometryHint>,
    /// The scene of each Storey, in the order of `storeys`.
    pub scenes: Vec<StoreyScene>,
    /// The scene of all Storeys together, for the 3D view.
    pub all_storeys_scene: AllStoreysScene,
    /// Name of the Undo Step that Rückgängig takes back next, e.g. „Wand anlegen“; `null`
    /// if there is none.
    pub undo: Option<String>,
    /// Names of all Undo Steps of Rückgängig, e.g. „Wand anlegen“, the one it takes back
    /// next first; at most 100, empty if there is none. Only to show them: Rückgängig takes
    /// back one step at a time.
    pub undo_steps: Vec<String>,
    /// Name of the Undo Step that Wiederholen applies again next; `null` if there is none.
    pub redo: Option<String>,
    /// The project's Pen Sets in the order of `cad/pen-sets.json`, from which the floor plan
    /// of each Storey can be drawn (#185). Optional in TypeScript, so that a state without
    /// them offers none.
    #[specta(optional)]
    pub pen_sets: Vec<ProjectPenSet>,
    /// The Umbau-Filter of the session (#326), which the scenes follow; the UI shows it from
    /// here. Optional in TypeScript, so that a state without it shows „Alle“.
    #[specta(optional)]
    pub renovation_filter: RenovationFilter,
    /// The current branch, from before the ID system of ADR 0019, that opening did not migrate
    /// because it has Working Changes (#465): the UI asks as before a switch (*Erst
    /// committen…*, *Verwerfen*, *Abbrechen*) and answers with
    /// [`crate::Orchestrator::migrate_current_branch`]. Left out otherwise; after *Abbrechen*
    /// it stays until the project is opened again or another branch is checked out.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub id_migration_pending: Option<String>,
    /// The objects that arrived in `main` when the project was opened (#544, ADR 0019), each
    /// from its Branch ID to the Main ID it got: `main` had no commit yet, e.g. in a copy of
    /// the folder of a branch without its repository. For the notice of the App; it stays
    /// until the project is opened again or loaded after a checkout. Left out when none did.
    // `default` as for `id_aliases`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub arrived_in_main: Vec<MovedId>,
    /// The entities that have a Main ID and had a Branch ID before (#461, ADR 0019), by Branch
    /// ID: how to show the current ID for an old one in texts, search and the Infobox. Left
    /// out while there are none.
    // `default` last: it makes the field optional for specta, which takes the test of
    // `skip_serializing_if` as optional only for `Option::is_none`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub id_aliases: Vec<ProjectIdAlias>,
    /// What changed in the project folder since the last commit of the current branch (#629), as
    /// [`crate::Orchestrator::working_changes`] gives it; left out if that cannot be told
    /// ([`Self::working_changes_failure`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub working_changes: Option<WorkingChanges>,
    /// Why the Working Changes cannot be told, e.g. without a Git repository, as the message for
    /// the panel „Git“; left out otherwise. The project and its changes hold all the same.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub working_changes_failure: Option<String>,
}

/// An entity that has a Main ID and had a Branch ID before (#461): texts with the Branch ID
/// show the Main ID, with the tooltip „früher …“.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectIdAlias {
    /// The Branch ID, e.g. `wall~DV-7f3k9q`.
    pub earlier: String,
    /// The Main ID `main` gave it, e.g. `wall-015`; the one shown.
    pub current: String,
    /// Whether the open branch is not updated since: its records still have the Branch ID, and
    /// the Main ID is the display only (tooltip „im Branch noch …“). Selecting the entity
    /// takes `earlier` then.
    pub pending: bool,
}

/// A Pen Set of the open project, to choose for a floor plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectPenSet {
    /// ID of the Pen Set, e.g. `pen-set-001`.
    pub id: String,
    /// Name of the Pen Set, e.g. „Standard“.
    pub name: String,
}

/// A Storey of the open project.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectStorey {
    /// ID of the Storey (a Project Entity ID).
    pub id: String,
    /// Name of the Storey, e.g. „Erdgeschoss“.
    pub name: String,
    /// Elevation of the Storey (metres).
    pub elevation: f64,
    /// Storey height (metres): the distance to the next Storey above, free for the top one.
    /// Derived by the kernel where `storeys.json` has none: the distance to the next
    /// Storey, 3.0 for the top one.
    pub height: f64,
}

/// A Validation Error or Warning of the Project Kernel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectDiagnostic {
    /// Error or Warning.
    pub severity: DiagnosticSeverity,
    /// ID of the Project Entity the diagnostic belongs to, if the kernel knows it.
    pub entity_id: Option<String>,
    /// Path of the Project Record relative to the project folder, joined with `/`.
    pub record_path: Option<String>,
    /// Message of the kernel in its wording (English in M1).
    pub message: String,
    /// What kind of diagnostic it is, for the UI to tell it apart without its wording, e.g.
    /// `smallSlope` for the warning of a small slope (#314); left out for most.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub code: Option<String>,
}

/// Level of a [`ProjectDiagnostic`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum DiagnosticSeverity {
    /// Validation Error: the project is invalid.
    Error,
    /// Validation Warning: the project stays valid.
    Warning,
}

impl ProjectState {
    /// The state of the open `project` with the validation `report` that holds on the current
    /// branch and its `history`, its scenes shown through the Umbau-Filter `renovation_filter`,
    /// with its `working_changes` or why there are none.
    pub(crate) fn of(
        project: &OpenProject,
        report: &ValidationReport,
        history: &History,
        renovation_filter: RenovationFilter,
        working_changes: Result<WorkingChanges, OrchestratorError>,
    ) -> Self {
        let (working_changes, working_changes_failure) = match working_changes {
            Ok(changes) => (Some(changes), None),
            Err(error) => (None, Some(error.to_string())),
        };
        Self {
            folder: project.snapshot.root().to_path_buf(),
            name: project
                .snapshot
                .project_metadata()
                .map(|metadata| metadata.name().to_string())
                .unwrap_or_default(),
            units: project_kernel::project_settings(&project.snapshot)
                .units
                .into(),
            storeys: project
                .snapshot
                .storeys()
                .iter()
                .map(|storey| ProjectStorey {
                    id: storey.id().to_string(),
                    name: storey.name().to_string(),
                    elevation: storey.elevation(),
                    height: storey.height(),
                })
                .collect(),
            diagnostics: report
                .diagnostics()
                .iter()
                .map(ProjectDiagnostic::from)
                .chain(project.agent_guide_failure.iter().map(|message| {
                    ProjectDiagnostic::warning(message, Some(crate::agent_guide::GUIDE_FILE))
                }))
                .chain(
                    project
                        .arrival
                        .failure
                        .iter()
                        .map(|message| ProjectDiagnostic::warning(message, None)),
                )
                .collect(),
            geometry_hints: project.scenes.geometry_hints.clone(),
            scenes: project.scenes.per_storey.clone(),
            all_storeys_scene: project.scenes.all_storeys.clone(),
            undo: history.next_name(Direction::Undo).map(String::from),
            undo_steps: history.names(Direction::Undo),
            redo: history.next_name(Direction::Redo).map(String::from),
            pen_sets: project
                .snapshot
                .cad_attributes()
                .iter()
                .filter(|entry| entry.kind() == CadAttributeKind::PenSet)
                .map(|entry| ProjectPenSet {
                    id: entry.id().to_string(),
                    name: entry.name().to_string(),
                })
                .collect(),
            renovation_filter,
            id_migration_pending: project.id_migration_pending.clone(),
            arrived_in_main: project.arrival.main_ids.clone(),
            id_aliases: project
                .id_aliases
                .iter()
                .map(|alias| ProjectIdAlias {
                    earlier: alias.earlier().to_string(),
                    current: alias.current().to_string(),
                    pending: alias.pending(),
                })
                .collect(),
            working_changes,
            working_changes_failure,
        }
    }
}

impl ProjectDiagnostic {
    /// A warning of the orchestrator beside those of the kernel, at the file `record_path`.
    fn warning(message: &str, record_path: Option<&str>) -> Self {
        Self {
            severity: DiagnosticSeverity::Warning,
            entity_id: None,
            record_path: record_path.map(str::to_string),
            message: message.to_string(),
            code: None,
        }
    }
}

impl From<&ValidationDiagnostic> for ProjectDiagnostic {
    fn from(diagnostic: &ValidationDiagnostic) -> Self {
        Self {
            severity: match diagnostic.severity() {
                ValidationSeverity::Error => DiagnosticSeverity::Error,
                ValidationSeverity::Warning => DiagnosticSeverity::Warning,
            },
            entity_id: diagnostic.project_entity_id().map(str::to_string),
            record_path: diagnostic.path().map(format_project_record_path),
            message: diagnostic.message().to_string(),
            code: diagnostic.code().map(str::to_string),
        }
    }
}
