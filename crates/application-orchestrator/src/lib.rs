//! Application Orchestrator: coordinates the Project Kernel, the geometry and version
//! control, and is the Rust side of `BackendClient`.
//!
//! It gets a [`GeometryEngine`], a [`VersionControl`] and the folder for user-local data
//! from outside and knows no implementation of either trait (ADR 0003); the app picks them
//! at start. It interprets no project data itself: what a valid project is, its name and
//! its Storeys come from the Project Kernel. It holds at most one open project.
//!
//! Every operation returns plain data or an [`OrchestratorError`] with a message for the
//! UI, never a panic. Each group of operations has its own module with an `impl
//! Orchestrator` block: `projects.rs` (create, open, close, project state),
//! `recent_projects.rs` (the list of recently used projects), `view_branches.rs` (the branch
//! each view stands on, #585), `changes.rs` (changes to
//! the open project, like „Wand anlegen“, and Rückgängig and Wiederholen; „Decke anlegen“ in
//! `slab_creation.rs`, „Aussparung anlegen“ in `slab_cutout.rs`, „Umriss bearbeiten“ in
//! `slab_edit.rs`, „Decke aus Wänden“ in `slab_from_walls.rs`, the operations on the slope
//! of a slab in `slab_slope.rs`, „Fenster anlegen“ in `window_creation.rs`, „Tür anlegen“ in `door_creation.rs`,
//! „Treppe anlegen“ in `stair_creation.rs`, „Lauflinie bearbeiten“ in `walking_line_edit.rs`),
//! `storey_change.rs` („Geschosse ändern“, on the path of `changes.rs`), `parameters.rs`
//! (parameter lists and „Einstellungen ändern“, on the same path), `project_settings.rs`
//! (the Project Settings and „Projekt-Einstellungen ändern“, on the same path),
//! `cad_attributes.rs` (the CAD Attributes and „Attribute ändern“, on the same path),
//! `tool_presets.rs` (the Werkzeug-Voreinstellungen in the user-local folder) and
//! `model_commit.rs` (the Model Commit), `working_changes.rs` (the Working Changes),
//! `branches.rs` (the Model Branches: creating, switching), `merge.rs` (the merge of a Model
//! Branch into the current one; its floor plans in `merge_scene.rs`, drawn like the scene of
//! a commit by `state_scene.rs`) and `criteria.rs` („nach Kriterien auswählen“,
//! which changes nothing), `components.rs` (the Bauteil-Liste) and `ai_access.rs` („AI
//! Access ändern“, on the path of `changes.rs`). `scene/` builds the scene of each Storey and
//! of all Storeys together whenever a project is loaded, with the display meshes in
//! memory, from the components each Component Kind gives it ([`ComponentSource`]);
//! `pending_scenes.rs` has what the App does not show computed later,
//! `history.rs` keeps the Undo Steps of the open project, `plan_views.rs` what
//! each floor plan is drawn with, one scene per open Saved View, `renovation_filter.rs` the
//! Umbau-Filter of 3D,
//! `clipboard.rs` the Zwischenablage and „Einfügen“. `remote.rs` holds the Remote of the
//! project with Push, Fetch and Pull, which run outside the lock like an AI order (#405,
//! #406); `github.rs` the account at GitHub with its sign-in (#409), outside the lock as well, and
//! `issues.rs` the issues of the project's repository there (#411).
//!
//! `backend_thread.rs` holds the thread and the queue the app runs these operations on, one
//! after another in the order they were sent (#501); `progress.rs` tells how far a long action
//! has come (#502).
//!
//! The module [`ai`] is the AI Orchestrator (M10): orders to an AI provider with the tools
//! the AI may use; its types stay under `ai::`.
//!
//! Data types that the app hands to the UI derive `specta::Type`: the app generates the
//! TypeScript types of `BackendClient` from them, documentation included.

use std::cell::{OnceCell, RefCell};
use std::path::PathBuf;
use std::sync::Arc;

use geometry::GeometryEngine;
use project_kernel::{
    Clipboard, DerivedModel, IdRandom, MergeSession, ProjectSnapshot, RecordFiles, ValidationReport,
};
use version_control::VersionControl;

use crate::arrival_in_main::Arrival;
use crate::history::History;
use crate::id_migration::PendingMigration;
use crate::profile::Profiler;
use crate::progress::{Progress, ProgressListener};
use crate::saved_views::ViewSessions;
use crate::scene::{Asked, ComponentSources, MeshCache, ProjectScenes, RenovationDisplay};
use crate::state_scene::SceneTools;

mod agent_guide;
pub mod ai;
mod ai_access;
mod arrival_in_main;
mod backend_thread;
mod branch_codes;
mod branch_view;
mod branches;
mod cad_attributes;
mod calendar;
mod changes;
mod clipboard;
mod comment_threads;
mod compare;
mod components;
mod criteria;
mod display_change;
mod door_creation;
mod error;
mod freeform_migration;
mod github;
mod history;
mod id_migration;
mod id_resolution;
mod id_scheme;
mod issues;
mod merge;
mod merge_into_main;
mod merge_scene;
mod migrated_branches;
mod model_commit;
mod notes;
mod opening_fit;
mod opening_flip;
mod opening_move;
mod opening_multiply;
mod opening_rehost;
mod opening_type_values;
mod parameter_names;
mod parameters;
mod pending_scenes;
mod plan_views;
mod profile;
mod progress;
mod project_settings;
mod projects;
mod recent_projects;
mod remote;
mod renovation_filter;
mod saved_views;
mod scene;
mod slab_creation;
mod slab_cutout;
mod slab_edit;
mod slab_from_walls;
mod slab_slope;
mod stair_creation;
mod state;
mod state_on_disk;
mod state_scene;
mod storey_change;
mod storey_move;
mod take_over;
mod tool_presets;
mod transform;
mod view_branches;
mod view_migration;
mod view_overrides;
mod walking_line_edit;
mod wall_adjust;
mod wall_creation;
mod wall_curve;
mod wall_offset;
mod window_creation;
mod wire;
mod working_changes;

pub use agent_guide::AGENT_GUIDE_VERSION;
pub use ai_access::AiAccess;
pub use backend_thread::{BackendThread, JobAborted};
pub use branch_codes::BranchCodeSuggestion;
pub use branches::{BranchUpstream, HistoryCommit, ModelBranch, SwitchChoice};
pub use cad_attributes::{
    CadAttributeEdit, CadAttributeEntry, CadAttributeList, SuppliedCadAttribute,
};
pub use changes::{
    ChangeEntry, ChangeOperation, ChangeResult, ChangeStatus, CornerMove, NewWall, WallSplit,
    WallTrim,
};
pub use comment_threads::{CommentEntry, CommentIssue, CommentThread};
pub use compare::{CompareBase, CompareMark, CompareMarkChange, CompareModelScene, CompareScene};
pub use components::ComponentEntry;
use components::ListedQuantities;
pub use criteria::Criterion;
pub use display_change::DisplayChange;
pub use door_creation::NewDoor;
pub use error::{ErrorMessage, OrchestratorError};
pub use github::{
    GITHUB_KEYCHAIN_ENTRY, GithubAccount, GithubRepository, GithubSignIn, GithubSignInStatus,
    connect_new_github_repository, github_account, github_repositories, github_sign_in_status,
    start_github_sign_in,
};
pub use id_resolution::IdResolution;
pub use issues::{
    ComponentIssue, GithubIssue, GithubIssueComment, IssueTextPart, create_github_issue,
    create_issue_from_comment, github_issue_comments, github_issues,
};
pub use merge::{
    MergeAnswer, MergeAppliedFix, MergeEntry, MergeEntryKind, MergeEntryStatus, MergeFix,
    MergeResult, MergeResultEntry, MergeResultOperation, MergeState, ParameterConflict,
};
pub use merge_into_main::{MergeIntoMain, merge_into_main_finish, merge_into_main_start};
pub use merge_scene::{
    MergeMark, MergeMarkChange, MergeModelScene, MergeScene, MergeSceneSide, MergeScenes,
};
pub use model_commit::ModelCommit;
pub use notes::Note;
pub use opening_flip::{OpeningFlip, OpeningFlipKind};
pub use opening_move::OpeningMove;
pub use opening_multiply::MultiplyOpening;
pub use opening_rehost::OpeningRehost;
pub use opening_type_values::{OpeningTypeSave, OpeningTypeValue};
pub use parameters::ValueOrigin;
pub use parameters::{
    CadAttributeKind, ObjectParameter, ParameterBound, ParameterCondition, ParameterDefinition,
    ParameterGroup, ParameterKind, ParameterOption, ParameterSetting, ParameterValue, TableGrid,
};
pub use profile::{ActionProfile, PROFILE_PREFIX, Stage, StageRuns};
pub use progress::{BackendProgress, ProgressAction};
pub use project_settings::{
    AngleUnit, AreaUnit, LengthUnit, ProjectSettings, ProjectUnits, VolumeUnit,
};
pub use recent_projects::RecentProject;
pub use remote::{
    MovedId, ProjectRemote, PullOutcome, RemotePage, clone_project, connect_remote, fetch_remote,
    pull_remote, push_remote, update_branch,
};
pub use saved_views::{
    DisplayStyle, NewSavedView, OwnSettings, ProjectSavedView, SavedViewSetting, SavedViewSettings,
    ViewCombination, ViewRegion,
};
pub use scene::SceneBelow;
pub use scene::SceneFaceGroup;
pub use scene::SceneHatchOrientation;
pub use scene::ViewScene;
pub use scene::{
    AllStoreysScene, GeometryHint, HatchKind, HatchScale, OutlineKind, SceneAppearance,
    SceneCutPolygon, SceneEmission, SceneHatchLine, SceneHatchPattern, SceneMesh, SceneOutline,
    ScenePen, ScenePlanKey, SceneSlab, SceneSlope, SceneSlopeDivider, SceneStair, SceneSurface,
    SceneWall, StoreyScene, WallConnections, WallEnd, WallEndRef,
};
pub use scene::{ComponentMesh, ComponentSource, PlanAttributes, PlanPieces};
pub use scene::{ComponentPieces, ComponentRecord, ModelDisplay, SceneDisplay, ScenePlace};
pub use scene::{FoundMeshes, MeshBytesError, MeshGeometry, MeshStore, PlanGeometry, PlanPolygon};
pub use scene::{LineKind, SceneLine};
pub use scene::{LineTypeKind, LineTypeScale, SceneDash, SceneLineType};
pub use scene::{OpeningKind, Protrusion, SceneCorner, SceneOpening, SceneReveal};
pub use scene::{PendingScenes, ScenePart};
pub use scene::{SceneStairRise, SceneStairShape, SceneStairSpiral};
pub use slab_creation::{NewSlab, OutlinePoint};
pub use slab_cutout::NewSlabCutout;
pub use slab_edit::{OutlineOperation, OutlineRing, SlabOutlineEdit};
pub use slab_from_walls::{SlabFromWalls, WallEdge};
pub use slab_slope::{NewSlope, SlabSlopeEdit, SlopeOperation};
pub use stair_creation::NewStair;
pub use state::{DiagnosticSeverity, ProjectDiagnostic, ProjectState, ProjectStorey};
pub use state::{ProjectCadAttribute, ProjectIdAlias, ProjectView};
pub use storey_change::StoreyEntry;
pub use transform::{ObjectTransform, Transformation};
pub use view_overrides::ProjectViewOverride;
pub use walking_line_edit::{WalkingLineEdit, WalkingLineOperation};
pub use wall_adjust::WallAdjust;
pub use wall_creation::WallChain;
pub use wall_curve::WallCurve;
pub use window_creation::{NewWindow, OpeningAnchor, WallSide};
pub use working_changes::{
    ChangeValidation, ChangedEntityKind, ParameterChange, ParameterState, WorkingChange,
    WorkingChanges,
};

/// The Application Orchestrator with at most one open project.
///
/// It is `Send`, so the app can keep it behind a mutex.
pub struct Orchestrator {
    /// The geometry engine, the Component Kinds and the Mesh-Store (`state_scene.rs`).
    scene_tools: SceneTools,
    /// Shared, so that Push and Fetch use it outside the lock (#405, `remote.rs`).
    version_control: Arc<dyn VersionControl + Send + Sync>,
    user_data_folder: PathBuf,
    open_project: Option<OpenProject>,
    /// Display meshes of the open project's components under their cache key.
    mesh_cache: MeshCache,
    /// What of the scenes is computed later than the answer (#667, `pending_scenes.rs`).
    later_drawing: pending_scenes::LaterDrawing,
    /// What the UI knows of the components drawn since the last whole state that went out, for the
    /// answers that only have what is drawn otherwise (#666, `display_change.rs`); `None` right
    /// after a whole state. Behind a cell, because giving the state only reads the orchestrator.
    known_components: RefCell<Option<scene::KnownComponents>>,
    /// Undo Steps of the open project. Kept here, not in [`OpenProject`], which every
    /// change replaces.
    history: History,
    /// The Umbau-Filter of 3D in the session (#326, `renovation_filter.rs`); kept here for the
    /// same reason.
    renovation_filter: Option<String>,
    /// The open Saved Views (#583), and what was set of a view and is not saved, e.g. its Pen
    /// Set (#581, `saved_views.rs`), likewise.
    view_sessions: ViewSessions,
    /// The AI providers (M10); orders run outside the lock, see [`ai::run_ai_order`].
    ai: ai::AiState,
    /// The Zwischenablage of the open project (#325, `clipboard.rs`); kept here for the same
    /// reason as the Undo Steps.
    clipboard: Option<Clipboard>,
    /// The merge of a Model Branch into the current one that runs, at most one (#363,
    /// `merge.rs`); closing the project aborts it.
    merge: Option<MergeSession>,
    /// What dates a merge and a take-over (`merge.rs`); `None`: the system time.
    merge_clock: Option<merge::Clock>,
    /// The states other than the open project drawn last with their display meshes, e.g. the
    /// sides of the merge or a commit (#382, `state_scene.rs`).
    kept_states: state_scene::KeptStates,
    /// The state of the last commit the Working Changes compare with (#500,
    /// `working_changes.rs`). Behind a cell, because the Working Changes only read the project.
    last_commit: RefCell<Option<working_changes::LastCommit>>,
    /// What is known of the files of the project folder without reading them again: whether it
    /// still holds the open state (#500) and which files changed since (#630); behind a cell for
    /// the same reason.
    record_files: RefCell<RecordFiles>,
    /// The account at GitHub with the sign-in that runs (#409, `github.rs`).
    github: github::GithubState,
    /// Where the random parts of Branch IDs come from (#456, `id_scheme.rs`).
    id_random: IdRandom,
    /// What „In main mergen“ keeps between its tries (#464, `merge_into_main.rs`).
    into_main: Option<merge_into_main::IntoMain>,
    /// Called between the merge commit of „In main mergen“ and its Push, in tests.
    before_merge_push: Option<Arc<dyn Fn() + Send + Sync>>,
    /// Told the open state after every change, in tests (#499, `state_on_disk.rs`).
    after_change: Option<state_on_disk::AfterChange>,
    /// Told the Working Changes each time they are asked for, in tests (#500).
    after_working_changes: Option<working_changes::AfterWorkingChanges>,
    /// The merge logs of the commits of `main` read for the aliases of a branch, by commit
    /// (#461, `id_resolution.rs`).
    main_logs: id_resolution::MainLogs,
    /// Measures the stages of the action that runs (#491, `profile.rs`).
    profiler: Profiler,
    /// The profile of the last action.
    last_profile: Option<ActionProfile>,
    /// Told how far a long action has come (#502, `progress.rs`).
    progress_listener: Option<ProgressListener>,
}

/// A state of the project in its folder with its ID-Schema, and the kernel's validation of
/// exactly this state (#498, #499): what the project becomes the open one from. It comes from
/// [`Orchestrator::checked`] for a loaded state; a state after a change has its validation from
/// the change ([`project_kernel::ChangeCheck`]) and needs no other.
struct CheckedSnapshot {
    snapshot: ProjectSnapshot,
    report: ValidationReport,
}

/// The open project as the Project Kernel loaded it, or built it for the last change, and
/// validated it, with its scenes.
struct OpenProject {
    snapshot: ProjectSnapshot,
    /// The derived model of `snapshot`, for every scene drawn of it (#496).
    derived: Arc<DerivedModel>,
    /// The quantities of the Bauteil-Liste, made of `derived` by the first list of this state
    /// (#497, `components.rs`); a change makes another project with none yet.
    quantities: OnceCell<ListedQuantities>,
    report: ValidationReport,
    /// `snapshot` as another branch sees it that Git beside Formwerk made the current one since
    /// ([`Orchestrator::rechecked`]). Behind a cell, because reading the project notices it.
    rechecked: RefCell<Option<Arc<CheckedSnapshot>>>,
    scenes: ProjectScenes,
    /// Why the Agent-Doku (`AGENTS.md`, `schema/`) an earlier Formwerk wrote could not be
    /// removed when the project was opened or loaded after a checkout (#403); the state
    /// shows it as a Warning.
    agent_guide_failure: Option<String>,
    /// The current branch, from before the ID system of ADR 0019, that opening did not migrate
    /// because of its Working Changes (#465) or a failure (#678); the state names both so the UI
    /// asks. The migration of
    /// the old Freeforms and of the Views waits for the same question (#553, #579), so the name,
    /// which the UI knows, says less than it holds.
    id_migration_pending: Option<PendingMigration>,
    /// What became of the Branch IDs in a `main` without a commit when the project was opened
    /// (#544, `arrival_in_main.rs`).
    arrival: Arrival,
    /// What has another ID since the merge that gave this state (#463, #579); empty again with the
    /// next state.
    moved_ids: Vec<MovedId>,
    /// The IDs the open state also knows under another one (#461, `id_resolution.rs`).
    id_aliases: Vec<project_kernel::IdAlias>,
}

impl OpenProject {
    /// The state and the validation that hold: those of `other`, or its own without one.
    fn state_or<'a>(
        &'a self,
        other: Option<&'a CheckedSnapshot>,
    ) -> (&'a ProjectSnapshot, &'a ValidationReport) {
        match other {
            Some(other) => (&other.snapshot, &other.report),
            None => (&self.snapshot, &self.report),
        }
    }
}

impl Orchestrator {
    /// An orchestrator without an open project. `user_data_folder` holds what belongs to
    /// the user and not to a project, like the list of recently used projects; it is
    /// created when it is first written to.
    pub fn new(
        geometry_engine: Box<dyn GeometryEngine + Send>,
        version_control: Box<dyn VersionControl + Send + Sync>,
        user_data_folder: impl Into<PathBuf>,
    ) -> Self {
        Self {
            scene_tools: SceneTools {
                engine: geometry_engine,
                sources: ComponentSources::default(),
                mesh_store: MeshStore::default(),
            },
            version_control: Arc::from(version_control),
            user_data_folder: user_data_folder.into(),
            open_project: None,
            mesh_cache: MeshCache::default(),
            later_drawing: Default::default(),
            known_components: RefCell::default(),
            history: History::default(),
            renovation_filter: None,
            view_sessions: ViewSessions::default(),
            ai: ai::AiState::default(),
            clipboard: None,
            merge: None,
            merge_clock: None,
            kept_states: Default::default(),
            last_commit: Default::default(),
            record_files: Default::default(),
            github: Default::default(),
            id_random: IdRandom::system(),
            into_main: None,
            before_merge_push: None,
            after_change: None,
            after_working_changes: None,
            main_logs: Default::default(),
            profiler: Profiler::default(),
            last_profile: None,
            progress_listener: None,
        }
    }

    /// Gives the scene the components of a further Component Kind beside the wall:
    /// `sources` gives them for each snapshot of a project (#266). They are built with the
    /// walls from the next time a project is loaded, after the walls, in the order the
    /// kinds were added.
    pub fn add_component_sources(
        &mut self,
        sources: impl Fn(&ProjectSnapshot) -> Vec<Box<dyn ComponentSource>> + Send + 'static,
    ) {
        self.scene_tools.sources.add(sources);
    }

    /// The Mesh-Store (#618): the geometry of the meshes of the scenes that went out, by their
    /// Mesh Key. The same store for as long as the orchestrator lives, to be read also while it
    /// is locked.
    pub fn mesh_store(&self) -> MeshStore {
        self.scene_tools.mesh_store.clone()
    }

    /// The open project, or [`OrchestratorError::NoOpenProject`] for an operation that
    /// needs one.
    fn current_project(&self) -> Result<&OpenProject, OrchestratorError> {
        self.open_project
            .as_ref()
            .ok_or(OrchestratorError::NoOpenProject)
    }

    /// The state `snapshot` the kernel loaded, with the ID-Schema of its branch
    /// ([`Self::id_scheme_or_kept`]) and validated by the kernel.
    fn checked(&self, snapshot: ProjectSnapshot) -> CheckedSnapshot {
        let scheme = self.id_scheme_or_kept(&snapshot);
        let snapshot = snapshot.with_optional_id_scheme(scheme);
        let report = self.validated(&snapshot);
        CheckedSnapshot { snapshot, report }
    }

    /// The project the kernel loaded, [`Self::checked`] and with its scenes
    /// ([`Self::load_checked`], with `action`).
    fn load(&mut self, snapshot: ProjectSnapshot, action: Option<ProgressAction>) -> OpenProject {
        let checked = self.checked(snapshot);
        self.load_checked(checked, action)
    }

    /// The project of the state `checked`, with the scene of each Storey, its floor plan as
    /// its View is shown, and of each open Saved View, the views settled with it; only
    /// components with a new cache key go to the engine. With `action`, the components done are
    /// reported as its progress (#502), unless the bodies come later (#667).
    fn load_checked(
        &mut self,
        checked: CheckedSnapshot,
        action: Option<ProgressAction>,
    ) -> OpenProject {
        let CheckedSnapshot { snapshot, report } = checked;
        let id_aliases = self.aliases_of(&snapshot);
        self.view_sessions.settle(&snapshot, &id_aliases);
        // After a change the project keeps the failure of the project that is open.
        let same = self
            .open_project
            .as_ref()
            .filter(|open| open.snapshot.root() == snapshot.root());
        let agent_guide_failure = same.and_then(|open| open.agent_guide_failure.clone());
        let id_migration_pending = same.and_then(|open| open.id_migration_pending.clone());
        let arrival = same.map(|open| open.arrival.clone()).unwrap_or_default();
        let before = same.map(|open| (&open.snapshot, open.derived.as_ref()));
        let derived = self.profiler.derived(&snapshot, before);
        let renovation = RenovationDisplay::of(&snapshot, self.renovation_filter.as_deref());
        let views = self.view_sessions.plans(&snapshot, &id_aliases);
        let now = self.later_drawing.plans_now(&snapshot);
        let action = action.filter(|_| now.is_none());
        OpenProject {
            agent_guide_failure,
            id_migration_pending,
            arrival,
            moved_ids: Vec::new(),
            id_aliases,
            report,
            rechecked: RefCell::default(),
            scenes: self.mesh_cache.scenes(
                &self.scene_tools.painter(&self.profiler, views, renovation),
                &snapshot,
                &derived,
                Asked::now(now.as_deref()),
                Progress::of(self.progress_listener.as_ref(), action),
            ),
            derived,
            quantities: OnceCell::new(),
            snapshot,
        }
    }
}
