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
use crate::saved_views::{ProjectSavedView, ViewSessions};
use crate::view_overrides::view_overrides_of;
use crate::{
    AllStoreysScene, GeometryHint, MovedId, OpenProject, ProjectUnits, ProjectViewOverride,
    SavedViewSettings, StoreyScene, ViewScene,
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
    /// The scene of each Storey, in the order of `storeys`, its floor plan as the View of the
    /// Storey is shown.
    pub scenes: Vec<StoreyScene>,
    /// The scene of each Saved View open in a tab (#583), in the order they were opened: the
    /// Storey of its View, drawn as the Saved View is shown. So this is also the list of the
    /// open ones. Optional in TypeScript like `saved_views`.
    #[specta(optional)]
    pub view_scenes: Vec<ViewScene>,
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
    /// ID of the Umbau-Filter that applies in 3D (#326, #586): the one chosen for the session,
    /// else the first of `renovation_filters`; the UI shows it from here. A floor plan has the
    /// one of its view (#593), without one the first. Optional in TypeScript, so that a state
    /// without it shows the first.
    #[specta(optional)]
    pub renovation_filter: String,
    /// The project's Umbau-Filters in the order of `cad/renovation-filters.json`; the
    /// supplied ones for a project without the file. Optional in TypeScript, like `pen_sets`.
    #[specta(optional)]
    pub renovation_filters: Vec<ProjectRenovationFilter>,
    /// The project's Modellansichtsoptionen, like `renovation_filters`; a floor plan has those of
    /// its view (#593), without any the first.
    #[specta(optional)]
    pub model_view_options: Vec<ProjectModelViewOptions>,
    /// The project's Override-Regeln in the order of `cad/override-rules.json`; a floor plan is
    /// drawn with those of its view (#593).
    #[specta(optional)]
    pub override_rules: Vec<ProjectOverrideRule>,
    /// The project's Layer Combinations in the order of `cad/layer-combinations.json`, of which a
    /// Saved View can name one (#599).
    #[specta(optional)]
    pub layer_combinations: Vec<ProjectLayerCombination>,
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
    /// What has another ID since the merge that gave this state and is no longer found by the old
    /// one (#463, #579): an own new object of the local `main` that moved up on a Pull, or a View
    /// whose Storey got another one from the other branch. The UI moves the tabs of views with
    /// them. Left out when there is none and from the next change on.
    // `default` as for `id_aliases`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub moved_ids: Vec<MovedId>,
    /// The entities that have a Main ID and had a Branch ID before (#461, ADR 0019), by Branch
    /// ID: how to show the current ID for an old one in texts, search and the Infobox. Left
    /// out while there are none.
    // `default` last: it makes the field optional for specta, which takes the test of
    // `skip_serializing_if` as optional only for `Option::is_none`.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    pub id_aliases: Vec<ProjectIdAlias>,
    /// The project's Views (#577) by record path: every Storey has a floor plan View, whose ID
    /// is the one of its tab. Optional in TypeScript, so that a state without them is one of a
    /// project from before.
    #[specta(optional)]
    pub views: Vec<ProjectView>,
    /// The project's Saved Views (#580) by record path, i.e. by ID: a View with a scale of its
    /// own, for the *Navigator*, each as saved and as shown (#581). Optional in TypeScript like
    /// `views`.
    #[specta(optional)]
    pub saved_views: Vec<ProjectSavedView>,
    /// The project's View Overrides (#591) by record path.
    #[specta(optional)]
    pub view_overrides: Vec<ProjectViewOverride>,
}

/// A View of the open project (#577).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectView {
    /// ID of the View, e.g. `view-001`.
    pub id: String,
    /// What it shows: `floorPlan` for the floor plan of a Storey, `plan` for one in the
    /// format from before.
    pub view_type: String,
    /// Name of the View, e.g. „Erdgeschoss“; empty if its record has none.
    pub name: String,
    /// The Storey a floor plan View shows; `null` for a View in the format from before.
    pub storey_id: Option<String>,
    /// What its floor plan is shown with now, once anything was chosen for it in the session
    /// (#593); left out, the standards count.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub shown: Option<SavedViewSettings>,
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

/// An Umbau-Filter of the open project, to choose for the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRenovationFilter {
    /// ID of the Umbau-Filter, e.g. `renovation-filter-001`.
    pub id: String,
    /// Name of the Umbau-Filter, e.g. „Alle“.
    pub name: String,
}

/// Modellansichtsoptionen of the open project, to choose for the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectModelViewOptions {
    /// ID of the entry, e.g. `model-view-options-001`.
    pub id: String,
    /// Name of the entry, e.g. „Übersicht“.
    pub name: String,
}

/// An Override-Regel of the open project, to switch on for the session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOverrideRule {
    /// ID of the rule, e.g. `override-rule-001`.
    pub id: String,
    /// Name of the rule, e.g. „Tragende Wände schwarz“.
    pub name: String,
}

/// A Layer Combination of the open project, to choose for a Saved View.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectLayerCombination {
    /// ID of the combination, e.g. `layer-combination-001`.
    pub id: String,
    /// Name of the combination, e.g. „Umbau“.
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
    /// What its floor plan is shown with now while it has no View yet, because the question of
    /// the migration waits (#579): the ID of the Storey stands for that of its View until then.
    /// Otherwise as [`ProjectView::shown`].
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub shown: Option<SavedViewSettings>,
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
    /// branch and its `history`, 3D shown through the Umbau-Filter `renovation_filter` chosen for
    /// the session, and its views as the `view_sessions` show them.
    pub(crate) fn of(
        project: &OpenProject,
        report: &ValidationReport,
        history: &History,
        renovation_filter: Option<&str>,
        view_sessions: &ViewSessions,
    ) -> Self {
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
                    shown: view_sessions.chosen(storey.id()),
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
            view_scenes: project.scenes.per_view.clone(),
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
            renovation_filter: project_kernel::renovation_filter(
                &project.snapshot,
                renovation_filter,
            )
            .map(|filter| filter.id().to_string())
            .unwrap_or_default(),
            renovation_filters: project_kernel::renovation_filters(&project.snapshot)
                .iter()
                .map(|filter| ProjectRenovationFilter {
                    id: filter.id().to_string(),
                    name: filter.name().to_string(),
                })
                .collect(),
            model_view_options: project_kernel::model_view_options(&project.snapshot)
                .iter()
                .map(|entry| ProjectModelViewOptions {
                    id: entry.id().to_string(),
                    name: entry.name().to_string(),
                })
                .collect(),
            override_rules: project
                .snapshot
                .cad_attributes()
                .iter()
                .filter(|entry| entry.kind() == CadAttributeKind::OverrideRule)
                .map(|entry| ProjectOverrideRule {
                    id: entry.id().to_string(),
                    name: entry.name().to_string(),
                })
                .collect(),
            layer_combinations: project
                .snapshot
                .cad_attributes()
                .iter()
                .filter(|entry| entry.kind() == CadAttributeKind::LayerCombination)
                .map(|entry| ProjectLayerCombination {
                    id: entry.id().to_string(),
                    name: entry.name().to_string(),
                })
                .collect(),
            id_migration_pending: project.id_migration_pending.clone(),
            arrived_in_main: project.arrival.main_ids.clone(),
            moved_ids: project.moved_ids.clone(),
            id_aliases: project
                .id_aliases
                .iter()
                .map(|alias| ProjectIdAlias {
                    earlier: alias.earlier().to_string(),
                    current: alias.current().to_string(),
                    pending: alias.pending(),
                })
                .collect(),
            views: project
                .snapshot
                .views()
                .iter()
                .map(|view| ProjectView {
                    id: view.id().to_string(),
                    view_type: view.view_type().to_string(),
                    name: view.name().unwrap_or_default().to_string(),
                    storey_id: view.storey_reference().map(String::from),
                    shown: view_sessions.chosen(view.id()),
                })
                .collect(),
            saved_views: view_sessions.listed(&project.snapshot),
            view_overrides: view_overrides_of(&project.snapshot),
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
