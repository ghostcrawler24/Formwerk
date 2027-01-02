//! Commands of `BackendClient`: each one forwards to one operation of the
//! [`Orchestrator`] (or to the folder dialog) and returns its result, without logic of its
//! own, so everything worth testing lies at the orchestrator's seam (ADR 0001, Seam B).
//! The documentation of a command ends up in the TypeScript bindings.
//!
//! Most commands only call one operation of the orchestrator and turn its error into an
//! [`ErrorMessage`]; they come from the macro `backend_commands!`, one line each. Their work is
//! a job of the [`BackendThread`], so they run one after another in the order the UI sent them,
//! and never on the main thread (#501, [`crate::answer`]). The orchestrator itself is no state
//! of the app: a command reaches it only through the backend thread.
//! The few with logic of their own are written by hand: here [`pick_folder`] and
//! [`change_cad_attributes`], the orders to the AI and *Prüfen* in [`crate::ai_commands`],
//! „Mit Remote verbinden“, Fetch, Push and Pull in [`crate::remote_commands`], the GitHub account in
//! [`crate::github_commands`]; [`app_version`] and [`check_for_update`] need no orchestrator,
//! [`install_update`] waits for the network beside the queue. [`meshes`] answers raw bytes and so
//! stands outside of the bindings; [`with_meshes`] adds it to the others.
//! [`all`] lists every command of the bindings, in their order. The jobs of the commands here run
//! as an action with a profile ([`crate::profile_log`], #491).

use std::collections::BTreeMap;
use std::path::PathBuf;

use application_orchestrator::AllStoreysScene;
use application_orchestrator::CommentThread;
use application_orchestrator::ComponentIssue;
use application_orchestrator::GithubIssue;
use application_orchestrator::MoveIntoBlock;
use application_orchestrator::NewStair;
use application_orchestrator::Note;
use application_orchestrator::WalkingLineEdit;
use application_orchestrator::WorkingChanges;
use application_orchestrator::ai::{
    AiAccount, AiChatRecord, AiChatSummary, AiDecision, AiDirectiveScope, AiLockAnswer, AiMemory,
    AiOpenSet, AiPriceList, AiProviderInfo, AiRates, AiUsage,
};
use application_orchestrator::{
    AiAccess, BackendThread, CadAttributeEdit, CadAttributeList, ChangeResult, ComponentEntry,
    CornerMove, Criterion, ErrorMessage, ModelCommit, MultiplyOpening, NewDoor, NewSlab,
    NewSlabCutout, NewWall, NewWindow, ObjectParameter, ObjectTransform, OpeningFlip, OpeningMove,
    OpeningRehost, ParameterDefinition, ParameterSetting, ProjectSettings, ProjectState,
    RecentProject, SlabFromWalls, SlabOutlineEdit, SlabSlopeEdit, StoreyEntry, StoreyScene,
    WallAdjust, WallChain, WallCurve, WallSplit, WallTrim,
};
use application_orchestrator::{
    BranchCodeSuggestion, HistoryCommit, MergeAnswer, MergeFix, MergeModelScene, MergeSceneSide,
    MergeScenes, MergeState, ModelBranch, ProjectRemote, SwitchChoice,
};
use application_orchestrator::{CadAttributeKind, NewSavedView, SavedViewSetting};
use application_orchestrator::{CompareBase, CompareModelScene, CompareScene};
use application_orchestrator::{OpeningDetailEntry, PartPromotion};
use application_orchestrator::{OpeningTypeSave, OpeningTypeValue};
use tauri::async_runtime::block_on;
use tauri::ipc::{Invoke, Response};
use tauri::{AppHandle, Runtime, State, Window};

use crate::answer::{Answer, reply_of_result, reply_of_value};
use crate::updates::{self, AvailableUpdate, UpdateSource};
use crate::{
    Build, TestOverrides, ai_commands, folder_dialog, github_commands, profile_log, remote_commands,
};

/// Defines the commands of `BackendClient` that only forward to the orchestrator, and
/// [`all`], the list of every command for tauri-specta. One entry per command, its doc
/// comment first (it goes into the bindings):
///
/// - `fn name(argument: Type, …) -> Answer => operation(input, …);` is the command `name`
///   with the arguments of the UI: on the backend thread it answers with `operation(input, …)`
///   of the orchestrator, where an input may use the arguments (`&argument`,
///   `argument.as_deref()`). With the answer `Result<T, ErrorMessage>` the error of the
///   operation becomes the [`ErrorMessage`]; without an answer the command answers nothing.
/// - `use path;` puts a command written by hand into the list; one for every runtime names that
///   of the app (`use path::<tauri::Wry>;`).
///
/// The order of the entries is the order of the commands in the bindings. Each entry is
/// expanded on its own by `backend_command!`, so the list may grow without reaching the
/// recursion limit of the compiler.
macro_rules! backend_commands {
    ($(
        $(use $($segment:ident)::+ $(::<$runtime:ty>)?)?
        $(
            $(#[$($doc:tt)*])*
            fn $name:ident($($argument:ident: $type:ty),*)
                $(-> $answer:ident $(<$($generic:ty),+>)?)?
                => $operation:ident($($input:expr),*)
        )?;
    )*) => {
        $($(
            backend_command! {
                $(#[$($doc)*])*
                fn $name($($argument: $type),*) $(-> $answer $(<$($generic),+>)?)?
                    => $operation($($input),*)
            }
        )?)*

        /// Every command of `BackendClient` but [`meshes`], for the app and for the bindings.
        pub fn all() -> tauri_specta::Commands<tauri::Wry> {
            tauri_specta::collect_commands![$($($($segment)::+ $(::<$runtime>)?)? $($name)?),*]
        }
    };
}

/// One command of `backend_commands!`, a job of the backend thread (see [`crate::answer`]):
/// with the answer `Result` the error of the operation becomes the error of the answer.
macro_rules! backend_command {
    (
        $(#[$($doc:tt)*])*
        fn $name:ident($($argument:ident: $type:ty),*) -> Result<$answer:ty, $error:ty>
            => $operation:ident($($input:expr),*)
    ) => {
        $(#[$($doc)*])*
        #[tauri::command]
        #[specta::specta]
        pub fn $name(
            backend: State<'_, BackendThread>,
            $($argument: $type),*
        ) -> Answer<Result<$answer, $error>> {
            Answer::queued(
                &backend,
                stringify!($name),
                move |orchestrator| {
                    orchestrator.$operation($($input),*).map_err(<$error>::from)
                },
                reply_of_result,
            )
        }
    };
    (
        $(#[$($doc:tt)*])*
        fn $name:ident($($argument:ident: $type:ty),*) -> $answer:ty
            => $operation:ident($($input:expr),*)
    ) => {
        $(#[$($doc)*])*
        #[tauri::command]
        #[specta::specta]
        pub fn $name(
            backend: State<'_, BackendThread>,
            $($argument: $type),*
        ) -> Answer<$answer> {
            Answer::queued(
                &backend,
                stringify!($name),
                move |orchestrator| orchestrator.$operation($($input),*),
                reply_of_value,
            )
        }
    };
    (
        $(#[$($doc:tt)*])*
        fn $name:ident($($argument:ident: $type:ty),*)
            => $operation:ident($($input:expr),*)
    ) => {
        /// The command for the bindings alone: specta gives a command `Promise<void>` only if
        /// its `fn` is written without an answer, and the real one answers once its job is
        /// done. The glob below brings what specta generates here to the real one, whose own
        /// name goes before that of this `fn`.
        mod $name {
            #[allow(unused_imports)]
            use super::*;

            $(#[$($doc)*])*
            #[specta::specta]
            #[allow(dead_code, unused_variables)]
            pub fn $name(backend: State<'_, BackendThread>, $($argument: $type),*) {}
        }
        #[allow(unused_imports)]
        pub use self::$name::*;

        $(#[$($doc)*])*
        #[tauri::command]
        pub fn $name(
            backend: State<'_, BackendThread>,
            $($argument: $type),*
        ) -> Answer<()> {
            Answer::queued(
                &backend,
                stringify!($name),
                move |orchestrator| orchestrator.$operation($($input),*),
                reply_of_value,
            )
        }
    };
}

backend_commands! {
    /// The recently used projects, the last opened first.
    fn recent_projects() -> Vec<RecentProject> => recent_projects();

    use pick_folder;

    /// Creates a new project in the empty folder `folder`, named after the folder, and opens
    /// it. A folder that is not empty stays as it is.
    fn create_project(folder: PathBuf) -> Result<ProjectState, ErrorMessage>
        => create_project(&folder);

    /// Opens the project in `folder`. A folder without `project.json` or `storeys.json` is no
    /// Formwerk project and stays as it is; a folder that no longer exists leaves the recently
    /// used projects.
    fn open_project(folder: PathBuf) -> Result<ProjectState, ErrorMessage> => open_project(&folder);

    /// Closes the open project, if there is one; it stays among the recently used projects.
    fn close_project() => close_project();

    /// The state of the open project: name, Storeys, diagnostics, geometry hints and the scene
    /// of each Storey (`scenes`, one per Storey in the order of `storeys`). An error if no
    /// project is open.
    fn project_state() -> Result<ProjectState, ErrorMessage> => project_state();

    /// Creates a straight wall in the open project („Wand anlegen“) on the Storey
    /// `wall.baseStorey`, with its axis from `wall.start` to `wall.end` (project coordinates in
    /// metres) and the parameters `wall.parameters` of its Main Node, e.g. the
    /// Werkzeug-Voreinstellungen (`tool_presets`). A reference the project lacks falls back
    /// instead of blocking the wall (a Layer to the first Layer, an Assembly to the thickness
    /// 0.24 m without Building Material, a Building Material to none), and `notice` says so; a
    /// parameter whose condition does not hold is left out. The Project Kernel validates it: a
    /// wall that would give the project a Validation Error is `blocked`, nothing is written,
    /// and `message` holds the kernel's text for the user. Either way `state` is the state of
    /// the project afterwards. Drawn in the Saved View `saved_view` (#593), `notice` goes by the
    /// Layers that one hides, else by those of the floor plan of the Storey. An error means there
    /// is no open project, `saved_view` is none, or the project folder could not be read or
    /// written.
    fn create_wall(wall: NewWall, saved_view: Option<String>) -> Result<ChangeResult, ErrorMessage>
        => create_wall_in(&wall, saved_view.as_deref());

    /// Moves the components `entity_ids` of the open project by `offset`, `[dx, dy]` in metres
    /// in plan („Verschieben“, the Undo Step of that name). The Project Kernel adds it to the
    /// axis of each wall, whose windows and doors move with it; a connection to a partner that
    /// does not move along dissolves in both walls. It validates the result: a move that would
    /// give the project a Validation Error is `blocked`, nothing is written, and `message` says
    /// „Die Bauteile wurden nicht verschoben: …“. Either way `state` is the state of the
    /// project afterwards. An error means there is no open project, the kernel cannot move what
    /// `entity_ids` names (none, an unknown ID, a window or door without its wall, a component
    /// without an axis), or the project folder could not be read or written.
    fn move_objects(entity_ids: Vec<String>, offset: [f64; 2]) -> Result<ChangeResult, ErrorMessage>
        => move_objects(&entity_ids, offset);

    /// „Ecke verschieben“ (Strecken): moves the end `cornerMove.corner` of a wall's axis to
    /// `cornerMove.target`, `[x, y]` in metres in plan (the Undo Step „Ecke verschieben“). The
    /// other end and the height stay, windows and doors keep their distance from the start of
    /// the axis. The wall ends connected to the corner go along and stay connected; at the
    /// target it is connected to the wall ends `cornerMove.connections` (e.g. the end snapped
    /// to and the ends connected to it). A move that would give the project a Validation Error
    /// (e.g. a wall of length zero, a wall end to connect to
    /// that does not lie at the target) is `blocked`, nothing is written, and `message` says
    /// „Die Ecke wurde nicht verschoben: …“. Either way `state` is the state of the project
    /// afterwards. An error means there is no open project, the ID names no wall, or the
    /// project folder could not be read or written.
    fn move_corner(corner_move: CornerMove) -> Result<ChangeResult, ErrorMessage>
        => move_corner(&corner_move);

    /// „Wand teilen“: splits the wall `wallSplit.wallId` at the new point `wallSplit.distance`
    /// (metres from the start of its axis), which goes to `wallSplit.target`, `[x, y]` in
    /// metres in plan (the Undo Step „Wand teilen“). The wall keeps its ID up to the target, a
    /// new wall with its parameters runs from there to the old end; both are connected there
    /// and to the wall ends `wallSplit.connections` (e.g. the end snapped to and the ends
    /// connected to it), the connections of the old end go over to the new wall, and windows
    /// and doors go into the half in which their centre lies. A split that would give the
    /// project a Validation Error (e.g. a wall
    /// end to connect to that does not lie at the target) is `blocked`, nothing is written, and
    /// `message` says „Die Wand wurde nicht geteilt: …“. Either way `state` is the state of the
    /// project afterwards. An error means there is no open project, the ID names no wall, the
    /// split point does not lie between the ends, the target lies on the line of the axis (no
    /// new corner), or the project folder could not be read or written.
    fn split_wall(wall_split: WallSplit) -> Result<ChangeResult, ErrorMessage>
        => split_wall(&wall_split);

    /// The parameter list of the component of the tool `tool` (e.g. `wall`): per parameter its
    /// key, label, group, kind, bounds and the condition under which its field applies, with
    /// the CAD Attributes and Storeys of the open project as the options of the fields that
    /// reference them. The settings dialog is built from it. An error without an open project
    /// or for a tool without a list.
    fn parameter_list(tool: String) -> Result<Vec<ParameterDefinition>, ErrorMessage>
        => parameter_list(&tool);

    /// The values of the components `entity_ids` of the open project, per parameter of their
    /// list: the value they all have, or `varied` („verschieden“) where they differ. An error
    /// without an open project, for an ID that is no 3D Object or a component without a
    /// parameter list.
    fn object_parameters(entity_ids: Vec<String>) -> Result<Vec<ObjectParameter>, ErrorMessage>
        => object_parameters(&entity_ids);

    /// „Einstellungen ändern“: gives the components `entity_ids` of the open project the values
    /// of `settings` and nothing else, in one change, the Undo Step „Einstellungen ändern“. A
    /// new Reference Side keeps the body where it is (the axis moves to the new reference
    /// line); a thickness or an Assembly replaces the other; a new thickness keeps the axis. A
    /// change that would give the project a Validation Error (e.g. a thickness of zero) is
    /// `blocked`, nothing is written, and `message` reads „Die Einstellungen wurden nicht
    /// geändert: …“. Either way `state` is the state of the project afterwards. An error means
    /// there is no open project, the kernel refuses the change as invalid („invalid change: …“:
    /// no ID, an unknown one, an unknown key, a value of the wrong kind, a field whose
    /// condition does not hold), or the project folder could not be read or written.
    fn change_object_parameters(entity_ids: Vec<String>, settings: Vec<ParameterSetting>)
        -> Result<ChangeResult, ErrorMessage> => change_object_parameters(&entity_ids, &settings);

    /// The Project Settings of the open project for the dialog „Projekt-Einstellungen“: the
    /// parameter list (project name, project info, units, reference elevation; keys are the
    /// paths below `settings` in `project.json`, e.g. `units.length`, and `name`) with the
    /// value of each parameter, missing ones as their defaults. An error without an open
    /// project.
    fn project_settings() -> Result<ProjectSettings, ErrorMessage> => project_settings();

    /// „Projekt-Einstellungen ändern“: gives `project.json` of the open project the values of
    /// `settings` and nothing else, in one change, the Undo Step „Projekt-Einstellungen
    /// ändern“. No component changes, whatever the units; `state.units` holds the new ones. A
    /// value the project may not have (e.g. 9 decimals) is `blocked`, nothing is written, and
    /// `message` reads „Die Projekt-Einstellungen wurden nicht geändert: …“. An error means
    /// there is no open project, the kernel refuses the change as invalid („invalid change: …“:
    /// an unknown key, a value of the wrong kind or an option the list does not have, an empty
    /// project name), or the project folder could not be read or written.
    fn change_project_settings(settings: Vec<ParameterSetting>)
        -> Result<ChangeResult, ErrorMessage> => change_project_settings(&settings);

    /// The Werkzeug-Voreinstellungen of the tool `tool` (e.g. `wall`), per user in the
    /// user-local folder, not in the project: a value for each parameter of the component's
    /// list (`parameter_list`), as saved, else the standard value (for the wall height 2.80 m,
    /// thickness 0.24 m, Reference Side centre, straight, on the Layer „Wand“). A reference the
    /// open project lacks is given as saved; „Wand anlegen“ replaces it. An error without an
    /// open project or for a tool without a list.
    fn tool_presets(tool: String) -> Result<Vec<ParameterSetting>, ErrorMessage>
        => tool_presets(&tool);

    /// Saves `settings` as the Werkzeug-Voreinstellungen of the tool `tool`; the other values
    /// stay, and they outlast a restart. No change to the project and no Undo Step. An error
    /// for a tool without a list, an unknown key or a value of the wrong kind („invalid change:
    /// …“), or if the file in the user-local folder could not be written.
    fn save_tool_presets(tool: String, settings: Vec<ParameterSetting>) -> Result<(), ErrorMessage>
        => save_tool_presets(&tool, &settings);

    /// The CAD Attributes of the open project for the attribute editors, one list per kind
    /// (Layer, Pen Set, Hatch Pattern, Surface, Building Material, Assembly, Criteria Set, the
    /// Kriterien-Sets of *Suchen & Auswählen* in `cad/criteria.json`): the parameter list of an
    /// entry, the values a new entry starts with (`newValues`), and each entry with its values
    /// and `usages`, how many components and other entries use it. An error without an open
    /// project.
    fn cad_attributes() -> Result<Vec<CadAttributeList>, ErrorMessage> => cad_attributes();

    use change_cad_attributes;

    /// Rückgängig: takes back the latest change of the open project, its Undo Step, which
    /// `ProjectState.undo` names (e.g. „Wand anlegen“). The Project Kernel restores the files
    /// the change changed and validates the result like every change: `blocked` keeps the step,
    /// with the message „Rückgängig ist nicht möglich: …“. A file changed outside Formwerk is
    /// `blocked` as well, its message names the file, and Rückgängig and Wiederholen are empty
    /// afterwards. Accepted, the step is next for `redo`. Without a step an error, „Es gibt
    /// nichts rückgängig zu machen.“
    fn undo() -> Result<ChangeResult, ErrorMessage> => undo();

    /// Wiederholen: applies the latest Undo Step taken back again, which `ProjectState.redo`
    /// names; like `undo` the other way round („Wiederholen ist nicht möglich: …“, „Es gibt
    /// nichts zu wiederholen.“). Every new change empties Wiederholen.
    fn redo() -> Result<ChangeResult, ErrorMessage> => redo();

    /// Löschen: deletes the 3D Objects `entity_ids` of the open project in one change, together
    /// with everything that sits in them through `hostRef` (windows and doors in a wall), at
    /// any depth, and the connections of a deleted wall leave its partners. Bemaßungen and View
    /// Overrides on a deleted component stay and are warned as orphaned. Accepted, it is the
    /// Undo Step „Löschen“; a deletion that would give the project a Validation Error is
    /// `blocked`, nothing is deleted, and `message` reads „Die Bauteile wurden nicht gelöscht:
    /// …“. No ID, an unknown one or one that is no 3D Object is an error with the kernel's text
    /// („invalid change: …“), and nothing is written.
    fn delete_objects(entity_ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => delete_objects(&entity_ids);

    /// „Schnittpunkt“: lengthens or shortens the two walls `wall_ids` of the open project up to
    /// the intersection of their axes, each at the end nearer to it, and connects them there
    /// (Verknüpfung) in one change, the Undo Step „Schnittpunkt“ (none if it changed nothing).
    /// A connection of a moved end to another wall dissolves. The Project Kernel validates the
    /// change: a wall without length is `blocked`, nothing is
    /// written, and `message` reads „Die Wände wurden nicht zum Schnittpunkt geführt: …“. Not
    /// exactly two walls, an ID that is no wall and parallel axes are an error with the
    /// kernel's text („invalid change: …“), and nothing is written.
    fn join_corners(wall_ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => join_corners(&wall_ids);

    /// Makes a Model Commit of the open project with the user's `title` and `description`
    /// (may be empty): it records everything in the project folder that `.gitignore` does
    /// not exclude, with the author from the Git configuration. Nothing is committed if the title is empty, the project
    /// has Validation Errors, nothing changed since the last Model Commit („Keine Änderungen“)
    /// or the author is missing; the message says which.
    fn model_commit(title: String, description: String) -> Result<ModelCommit, ErrorMessage> => model_commit(&title, &description);

    /// The Working Changes of the open project (#357): what changed in the project folder
    /// since the last commit of the current branch, also by hand, as the Change Summary of the
    /// Project Kernel, one entry per component (Storey, CAD Attribute …) with its changed
    /// parameters before and after (a missing field is a state of its own, not `null`), its
    /// host, the subblocks deleted with it and the kernel's check. Before the first commit
    /// everything is created. It changes nothing. An error without an open project or if the
    /// folder or the last commit could not be read.
    fn working_changes() -> Result<WorkingChanges, ErrorMessage> => working_changes();

    /// The Compare Mode of the floor plan of the Storey `storey_id` (#386): the open project
    /// compared with `base` (#394: the last commit of the current branch, of another branch or a
    /// commit of the history), also after a change not committed; with `branch`, a view on that
    /// branch (#385), the state of its last commit instead of the open project. The Change
    /// Summary as in `working_changes`, and the mark of every component of the Storey that was
    /// added, deleted or changed; what was deleted and the old state of what was changed come
    /// as the base has them, drawn like the floor plan (Pen Set, Umbau-Filter). It changes
    /// nothing. With `saved_view`, the floor plan of that Saved View (#599): drawn as it is shown,
    /// and without what its Layer Combination hides. An error without an open project, with an
    /// unknown Storey, for a branch that does not exist or has no commit and for a Saved View that
    /// does not exist or, without `branch`, is not open.
    fn compare_scene(storey_id: String, base: CompareBase, branch: Option<String>, saved_view: Option<String>)
        -> Result<CompareScene, ErrorMessage>
        => compare_scene(&storey_id, &base, branch.as_deref(), saved_view.as_deref());

    /// The Compare Mode of the 3D view (#390): the open project compared with `base` like
    /// `compare_scene`, for all Storeys. The Change Summary, the
    /// mark of every component that was added, deleted or changed, and the meshes of what was
    /// deleted and the old state of what was changed as the commit has them; the open project
    /// itself is the scene of the 3D view; with `branch`, a 3D view on that branch (#393), the
    /// state of its last commit. It changes nothing. An error without an open project and as
    /// with `compare_scene` for the base and the branch.
    fn compare_model_scene(base: CompareBase, branch: Option<String>) -> Result<CompareModelScene, ErrorMessage>
        => compare_model_scene(&base, branch.as_deref());

    /// The Model Branches of the open project (#360), sorted by name, the current one marked;
    /// before the first Model Commit only `main` without a commit.
    fn branches() -> Result<Vec<ModelBranch>, ErrorMessage> => branches();

    /// „Neuer Branch“ (#360): creates the branch `name` at the last commit of the current
    /// branch and makes it the current one; the Working Changes and Undo Steps come along.
    /// The branch has the Branch Code `code` (#455), the suggestion for `name` without one, in
    /// a first commit „Branch <Name> angelegt (Kürzel <Code>)“ that adds its entry to
    /// `branch-codes.json`. Answers with the Model Branches after it. Nothing is created if the
    /// name breaks a rule of Git or exists already, or the code is of the wrong form or taken
    /// (the message says which), or before the first Model Commit.
    fn create_branch(name: String, code: Option<String>) -> Result<Vec<ModelBranch>, ErrorMessage>
        => create_branch(&name, code.as_deref());

    /// The Branch Code the dialog „Neuer Branch“ suggests for the branch `name` (#455): the
    /// initials of its words, a digit from 2 to 9 added if the code is taken by the current
    /// state, `main`, a local branch or a branch of the Remote as of the last Fetch (the dialog
    /// fetches when it opens). `message` says why the code cannot be used, if it cannot.
    fn suggest_branch_code(name: String) -> Result<BranchCodeSuggestion, ErrorMessage>
        => suggest_branch_code(&name);

    /// Why `code` cannot be a Branch Code (#455): of the wrong form, or taken by another
    /// branch, as a sentence for the dialog; `null` if it can. `ownBranch` is the branch whose
    /// code is changed, which may keep its own.
    fn check_branch_code(code: String, own_branch: Option<String>) -> Result<Option<String>, ErrorMessage>
        => check_branch_code(&code, own_branch.as_deref());

    /// „Kürzel ändern…“ (#455): gives the current branch `name` the Branch Code `code` in a
    /// commit „Kürzel von <Name> geändert (<alt> → <neu>)“; its Branch IDs stay. Only the
    /// current branch can change it, and `main` has none. Answers with the Model Branches
    /// after it.
    fn set_branch_code(name: String, code: String) -> Result<Vec<ModelBranch>, ErrorMessage>
        => set_branch_code(&name, &code);

    /// „Branch hier anlegen“ (#362): creates the branch `name` at the commit `commitId` of the
    /// history and makes it the current one, loading the project from that commit as
    /// `switch_branch` does, with its rules for Working Changes and `choice` (#361). Nothing is
    /// created if the name breaks a rule of Git or exists already (the message says which), and
    /// nothing stays created if the switch does not take place. The branch has the Branch Code
    /// `code` (#455) in a first commit of its own, as with `create_branch`.
    fn create_branch_at(name: String, code: Option<String>, commit_id: String, choice: Option<SwitchChoice>) -> Result<ProjectState, ErrorMessage>
        => create_branch_at(&name, code.as_deref(), &commit_id, choice);

    /// The history of the open project (#362): the Model Commits of every branch in
    /// topological order, newer ones first, with parents, title, description, Validation
    /// Warnings, author, time (seconds since 1970) and the names of the branches at them.
    /// `limit` commits after the first `offset` ones; empty after the last page. It changes
    /// nothing.
    fn history(offset: u32, limit: u32) -> Result<Vec<HistoryCommit>, ErrorMessage>
        => history(offset, limit);

    /// „Wechseln“ (#360): makes `name` the current branch and loads the project again from
    /// its last commit, as opening does: the Undo Steps are empty, an open AI Change Set
    /// lapses with „Branch gewechselt“, the Zwischenablage stays. Working Changes block it
    /// (the message says so) unless `choice` says what to do with them (#361): `commit` makes
    /// a Model Commit first (a failing one cancels the switch), `discard` puts the folder back
    /// to the last commit, new files included, but not `.cache/`. Answers with the state of
    /// the project on the other branch.
    fn switch_branch(name: String, choice: Option<SwitchChoice>) -> Result<ProjectState, ErrorMessage>
        => switch_branch(&name, choice);

    /// „Löschen“ (#361): deletes the branch `name`, never the current one or `main` (the
    /// message says so). Answers with the Model Branches after it.
    fn delete_branch(name: String) -> Result<Vec<ModelBranch>, ErrorMessage>
        => delete_branch(&name);

    /// How many commits of the branch `name` stand in no other branch (#361): the ones that
    /// are lost if it is deleted, for the question before.
    fn unmerged_commits(name: String) -> Result<u32, ErrorMessage> => unmerged_commits(&name);

    /// The answer to the question about the Working Changes of the current branch from before
    /// the ID system (#465, `idMigrationPending` of the state): `commit` makes a Model Commit
    /// first, `discard` puts the folder back to the last commit, as before a switch; then the
    /// branch gets its Branch Code and Branch IDs in a commit „ID-System umgestellt“. Without
    /// `choice`, Working Changes block it (the message says so). Answers with the state of the
    /// project after it.
    fn migrate_current_branch(choice: Option<SwitchChoice>) -> Result<ProjectState, ErrorMessage>
        => migrate_current_branch(choice);

    /// The Remote of the open project (#405) with its `address`; `null` while it is connected
    /// with none.
    fn remote() -> Result<Option<ProjectRemote>, ErrorMessage> => remote();

    use remote_commands::connect_remote;
    use remote_commands::fetch_remote;
    use remote_commands::push_remote;
    use remote_commands::clone_project;
    use remote_commands::pull_remote;
    use remote_commands::debug_build;
    use remote_commands::update_branch;
    use remote_commands::merge_into_main_start;
    use remote_commands::merge_into_main_finish;

    /// „In <aktuell> mergen“ (#363): starts the merge of the branch `source` into the current
    /// one (ADR 0016) and answers with its two steps. Working Changes, a merge that runs
    /// already, a branch without a commit the current one lacks („nichts zu mergen“) and two
    /// branches without a common state refuse it; nothing is written until the finish.
    fn merge_start(source: String) -> Result<MergeState, ErrorMessage> => merge_start(&source);

    /// The merge that runs (#363), `null` without one.
    fn merge_state() -> Result<Option<MergeState>, ErrorMessage> => merge_state();

    /// Answers the entry `key` of the merge (#363): `keep` or `revert` in step 1, `take` or
    /// `skip` in step 2, which waits for step 1. A changed step 1 measures step 2 anew.
    fn merge_answer(key: String, answer: MergeAnswer) -> Result<MergeState, ErrorMessage>
        => merge_answer(&key, answer);

    /// „Alle behalten“ (#363): every open entry of step 1 is kept.
    fn merge_keep_all() -> Result<MergeState, ErrorMessage> => merge_keep_all();

    /// „Alle ohne Widerspruch übernehmen“ (#363): every open entry of step 2 without a
    /// contradiction is taken, once step 1 is done.
    fn merge_take_all_without_conflict() -> Result<MergeState, ErrorMessage>
        => merge_take_all_without_conflict();

    /// „Einpassen“, „Verschieben…“ or „Weglassen“ in the result of the merge (#369): repairs
    /// the component `entity_id` with its Validation Error and answers with the merge.
    fn merge_fix(entity_id: String, fix: MergeFix) -> Result<MergeState, ErrorMessage>
        => merge_fix(&entity_id, fix);

    /// „Merge abschließen“ (#363): writes the result, makes the merge commit „Merge <Quelle>
    /// in <Ziel>“ with both branches as parents and loads the project again, as switching does
    /// (the Undo Steps are empty, an open AI Change Set lapses with „Merge abgeschlossen“).
    /// Refused while a step is open, the result has a Validation Error, the folder has Working
    /// Changes or the current branch moved; nothing is written then.
    fn merge_finish() -> Result<ProjectState, ErrorMessage> => merge_finish();

    /// „Abbrechen“ (#363): forgets the merge that runs; nothing was written.
    fn merge_abort() => merge_abort();

    /// The floor plans of the Storey `storey_id` in the merge that runs (#368): target and
    /// incoming branch after the answers so far, the result once both steps are done, each
    /// with the mark of every component against the common state. Without a merge or with an
    /// unknown Storey an error.
    fn merge_scene(storey_id: String) -> Result<MergeScenes, ErrorMessage>
        => merge_scene(&storey_id);

    /// The 3D view of the side `side` of the merge that runs (#379): all Storeys of its state
    /// after the answers so far, with the same marks as its floor plans; `null` for the result
    /// while a step is open. Without a merge an error.
    fn merge_model_scene(side: MergeSceneSide) -> Result<Option<MergeModelScene>, ErrorMessage>
        => merge_model_scene(side);

    /// The Comment Threads of the open project (#383), by ID: each with the components it is
    /// attached to (`objectRefs`, a component that is gone stays), whether it is done
    /// (`resolved`) and its entries by time, each with author, time (RFC 3339 in UTC) and
    /// text. An error without an open project.
    fn comment_threads() -> Result<Vec<CommentThread>, ErrorMessage> => comment_threads();

    /// „Kommentar anlegen“ (#383): a new Comment Thread `comments/comment-<n>.json` at the
    /// components `object_refs` with the first entry `text`, by the author of the Git
    /// configuration (`user.name`), now. Accepted, it is the Undo Step „Kommentar anlegen“ and
    /// a Working Change („Kommentar comment-001“). Nothing is written and the answer is an
    /// error without an open project, without `user.name`, without a component, for an ID
    /// that is no 3D Object („invalid change: …“) and for an empty text.
    fn create_comment(object_refs: Vec<String>, text: String) -> Result<ChangeResult, ErrorMessage>
        => create_comment(&object_refs, &text);

    /// The floor plan of the Storey `storey_id` on the Model Branch `branch` (#385), from the
    /// state of its last commit, without a checkout, only to look at; on the current branch
    /// without its Working Changes. With `saved_view`, drawn as that Saved View of the open project
    /// is shown, e.g. by its Layer Combination (#599), for what is laid over it. An error for a
    /// branch that does not exist or has no commit yet, for a Storey its state lacks and for an ID
    /// that is no Saved View.
    fn branch_scene(branch: String, storey_id: String, saved_view: Option<String>)
        -> Result<StoreyScene, ErrorMessage>
        => branch_scene(&branch, &storey_id, saved_view.as_deref());

    /// The 3D view of the Model Branch `branch` (#393): all Storeys of the state of its last
    /// commit, without a checkout and without its Working Changes, as `allStoreysScene` of a
    /// project state holds them; a new commit of the branch gives its new state. Errors as
    /// with `branchScene`.
    fn branch_model_scene(branch: String) -> Result<AllStoreysScene, ErrorMessage>
        => branch_model_scene(&branch);

    /// The Comment Threads of the Model Branch `branch` (#393), as `commentThreads` lists them
    /// for the state of its last commit: what the panel *Kommentare* shows next to a view only
    /// to look at. Errors as with `branchScene`.
    fn branch_comment_threads(branch: String) -> Result<Vec<CommentThread>, ErrorMessage>
        => branch_comment_threads(&branch);

    /// The values of the components `entity_ids` on the Model Branch `branch` (#385), merged
    /// like `objectParameters`, from the state of its last commit: what the infobox of a view
    /// on that branch shows, only to look at. Errors as with `branchScene`, and for an ID its
    /// state lacks.
    fn branch_object_parameters(branch: String, entity_ids: Vec<String>)
        -> Result<Vec<ObjectParameter>, ErrorMessage>
        => branch_object_parameters(&branch, &entity_ids);

    /// The parameter list of the tool `tool` like `parameterList`, with the CAD Attributes and
    /// Storeys of the Model Branch `branch` as options (#472), from the state of its last
    /// commit: the settings dialog of a view on that branch is built from it, only to look at.
    /// Errors as with `branchScene`, and for a tool without a list.
    fn branch_parameter_list(branch: String, tool: String)
        -> Result<Vec<ParameterDefinition>, ErrorMessage>
        => branch_parameter_list(&branch, &tool);

    /// The CAD Attributes of the Model Branch `branch` like `cadAttributes` (#472), from the
    /// state of its last commit: the previews in the settings dialog of a view on that branch
    /// are drawn from them. Errors as with `branchScene`.
    fn branch_cad_attributes(branch: String) -> Result<Vec<CadAttributeList>, ErrorMessage>
        => branch_cad_attributes(&branch);

    /// „Antworten“ (#387): a new entry `text` of the Comment Thread `id`, by the author of the
    /// Git configuration (`user.name`), now. Accepted, it is the Undo Step „Antworten“. Nothing
    /// is written and the answer is an error without an open project, without `user.name`, for
    /// an ID that is no Comment Thread („invalid change: …“) and for an empty text.
    fn reply_to_comment(id: String, text: String) -> Result<ChangeResult, ErrorMessage>
        => reply_to_comment(&id, &text);

    /// „Erledigt“ (`resolved` true) and „Wieder öffnen“ (false) of the Comment Thread `id`
    /// (#387), each one Undo Step („Kommentar erledigen“, „Kommentar wieder öffnen“). An error
    /// for an ID that is no Comment Thread.
    fn resolve_comment(id: String, resolved: bool) -> Result<ChangeResult, ErrorMessage>
        => resolve_comment(&id, resolved);

    /// „Mit Issue verknüpfen“ (#414): the Comment Thread `id` points at the issue `number` of
    /// the list read from GitHub last (`githubIssues`); an earlier link is replaced. Undo Step
    /// „Mit Issue verknüpfen“, a Working Change of the thread. An error for an ID that is no
    /// Comment Thread and a number that is not in the list.
    fn link_comment_to_issue(id: String, number: u32) -> Result<ChangeResult, ErrorMessage>
        => link_comment_to_issue(&id, number);

    /// „Verknüpfung lösen“ (#414): the Comment Thread `id` points at no issue any more; the
    /// issue on GitHub stays. Undo Step „Verknüpfung lösen“.
    fn unlink_comment_from_issue(id: String) -> Result<ChangeResult, ErrorMessage>
        => unlink_comment_from_issue(&id);

    /// The Notes of the open project (#384), by ID: each with title, text, author (of the Git
    /// configuration) and creation time (RFC 3339 in UTC). An error without an open project.
    fn notes() -> Result<Vec<Note>, ErrorMessage> => notes();

    /// „Notiz anlegen“ (#384): a new Note `notes/note-<n>.json` with `title` and `text`, by
    /// the author of the Git configuration (`user.name`), now. Accepted, it is the Undo Step
    /// „Notiz anlegen“ and a Working Change („Notiz note-001“). Nothing is written and the
    /// answer is an error without an open project, without `user.name` and for an empty
    /// title („invalid change: …“).
    fn create_note(title: String, text: String) -> Result<ChangeResult, ErrorMessage>
        => create_note(&title, &text);

    /// „Notiz ändern“ (#384): gives the Note `id` the title `title` and the text `text`;
    /// author and creation stay. One Undo Step „Notiz ändern“. An error for an ID that is no
    /// Note and for an empty title.
    fn change_note(id: String, title: String, text: String) -> Result<ChangeResult, ErrorMessage>
        => change_note(&id, &title, &text);

    /// „Notiz löschen“ (#384): removes the Note `id`, one Undo Step „Notiz löschen“. An error
    /// for an ID that is no Note.
    fn delete_note(id: String) -> Result<ChangeResult, ErrorMessage> => delete_note(&id);

    /// „Saved View anlegen“ (#580): a new Saved View `saved-views/saved-view-<n>.json` of the
    /// View `saved_view.viewId`, with a name and a scale; it is in `ProjectState.savedViews`
    /// then. One Undo Step „Saved View anlegen“ and a Working Change. An error without an open
    /// project, for an empty name, for an ID that is no View, for a scale or a width of the
    /// region that is not above 0 and for a combination or an Override-Regel the project lacks
    /// („invalid change: …“).
    fn create_saved_view(saved_view: NewSavedView) -> Result<ChangeResult, ErrorMessage>
        => create_saved_view(&saved_view);

    /// Shows the Saved View `id` with `settings` instead of the saved ones (#581), for the
    /// session only: neither a Working Change nor an Undo Step. `ProjectState.savedViews` names
    /// what is saved, what is shown and whether they differ; the saved value again takes the one
    /// set back. An error without an open project, for an ID that is no Saved View and for a
    /// value it cannot have („invalid change: …“); then nothing is set. `id` may also be a floor
    /// plan View (#583), or a Storey that has none yet (#579), which takes every setting but the
    /// scale and the region, e.g. the Pen Set or the Umbau-Filter (#593), until the project is
    /// closed; `ProjectState.views` and `storeys` name what is shown. Own values (#594) are
    /// edited only where a Saved View has some of the kind.
    fn change_saved_view(id: String, settings: Vec<SavedViewSetting>)
        -> Result<ProjectState, ErrorMessage>
        => change_saved_view(&id, &settings);

    /// „Saved View speichern“ (#581): writes everything set of the Saved View `id` as one Undo
    /// Step „Saved View speichern“; only its file changes. Blocked, what was set stays. An error
    /// without an open project, for an ID that is no Saved View and with nothing unsaved.
    fn save_saved_view(id: String) -> Result<ChangeResult, ErrorMessage> => save_saved_view(&id);

    /// The Saved Views with something unsaved that the state of the commit `commit_id` does not
    /// have, by ID (#579): a switch to a branch at that commit loses it, for the question before.
    /// An error without an open project and for a commit that cannot be read.
    fn unsaved_lost_at_commit(commit_id: String) -> Result<Vec<String>, ErrorMessage>
        => unsaved_lost_at_commit(&commit_id);

    /// „Eigene Einstellungen“ (#594): gives the Saved View `id` values of its own of `kind`, a
    /// Pen Set, Layer Combination, Umbau-Filter, Modellansichtsoptionen or the Override-Regeln,
    /// starting with those it is shown with now; it no longer follows the entry it named then.
    /// One Undo Step „Eigene Einstellungen“; what else is unsaved stays unsaved. An error without
    /// an open project, for an ID that is no Saved View and for a kind it cannot have or has own
    /// values of already.
    fn use_own_settings(id: String, kind: CadAttributeKind) -> Result<ChangeResult, ErrorMessage>
        => use_own_settings(&id, kind);

    /// „Als Kombination speichern…“ (#594): the own values of `kind` the Saved View `id` is shown
    /// with now, also those not saved yet, become an entry of the project named as in `names`, of
    /// the Override-Regeln one each, `names` in their order; the Saved View names it from then
    /// on, and the created Change Entries do. One Undo Step „Als Kombination speichern“; blocked,
    /// `message` reads „Die Kombination wurde nicht gespeichert: …“. An error without an open
    /// project, for an ID that is no Saved View, without own values of `kind` and without a name
    /// per entry.
    fn save_as_combination(id: String, kind: CadAttributeKind, names: Vec<String>)
        -> Result<ChangeResult, ErrorMessage>
        => save_as_combination(&id, kind, &names);

    /// „Zurücksetzen“ (#581): shows the Saved View `id` as it is
    /// saved. An ID with nothing unsaved changes nothing. An error without an open project.
    fn reset_saved_view(id: String) -> Result<ProjectState, ErrorMessage>
        => reset_saved_view(&id);

    /// Opens the Saved View `id` (#583): `ProjectState.viewScenes` has a scene of its own for
    /// it, drawn as it is shown, until it is closed. Nothing is written and no component built.
    /// An error without an open project, for an ID that is no Saved View and without its floor
    /// plan.
    fn open_saved_view(id: String) -> Result<ProjectState, ErrorMessage> => open_saved_view(&id);

    /// Closes the Saved View `id`: its scene and what is unsaved of it go. An ID that is not
    /// open changes nothing. An error without an open project.
    fn close_saved_view(id: String) -> Result<ProjectState, ErrorMessage>
        => close_saved_view(&id);

    /// „Auswahl in <aktueller Branch> übernehmen“ (#389): the components `entity_ids` of the
    /// last commit of the Model Branch `branch` come into the current branch, by the rules of
    /// the Project Kernel (the same component replaced, a new one with its ID, one whose ID the
    /// current branch gave another component refused, a host with its windows and doors).
    /// Accepted, it is the Undo Step „Aus Branch übernehmen“; blocked, `message` reads „Die
    /// Bauteile wurden nicht übernommen: …“. An error for the current branch, a branch that
    /// does not exist or has no commit, no common state, and a window whose wall the current
    /// branch lacks („Wand wall-003 fehlt in main; übernimm sie mit“).
    fn take_over_from_branch(branch: String, entity_ids: Vec<String>)
        -> Result<ChangeResult, ErrorMessage>
        => take_over_from_branch(&branch, &entity_ids);

    /// „Kopieren“ in a view on the Model Branch `branch` (#389): the components `entity_ids`
    /// of the state of its last commit go into the Zwischenablage of the app like
    /// `copyToClipboard`; „Einfügen“ then puts copies with new IDs into the current branch.
    /// Errors as with `branchScene` and `copyToClipboard`.
    fn branch_copy_to_clipboard(branch: String, entity_ids: Vec<String>)
        -> Result<(), ErrorMessage>
        => branch_copy_to_clipboard(&branch, &entity_ids);

    /// „Geschosse ändern“: gives the open project the Storeys `storeys`, its complete new list
    /// from the bottom to the top. An entry with `id: null` is a new Storey, which gets its ID
    /// from the Project Kernel (e.g. `storey-001`, never given out twice); a Storey missing
    /// from the list is deleted; the walls of a Storey with a new elevation move with it. The
    /// kernel validates the change like every change: e.g. deleting a Storey that a wall stands
    /// on is `blocked`, with the message „Die Geschosse wurden nicht geändert: …“. Accepted, it
    /// is the Undo Step „Geschosse ändern“, unless it changed nothing. An error means there is
    /// no open project, an ID names no Storey, or the project folder could not be read or
    /// written.
    fn change_storeys(storeys: Vec<StoreyEntry>) -> Result<ChangeResult, ErrorMessage>
        => change_storeys(&storeys);

    /// „Bezugsseite umschalten“: gives each of the walls `wall_ids` the next Reference Side,
    /// `left` → `center` → `right` → `left`, from `layer` and `free` to `left`, in one change.
    /// The body of each wall stays where it is; its axis jumps to the new reference line,
    /// across by half the thickness or the whole of it. A connection of a switched wall stays
    /// only where the connected ends still meet, otherwise it dissolves. Accepted, it is the
    /// Undo Step „Bezugsseite ändern“; blocked, `message` reads „Die Bezugsseite wurde nicht
    /// geändert: …“. No ID, an unknown one or one that is no wall is an error with the kernel's
    /// text („invalid change: …“), and nothing is written.
    fn switch_reference_sides(wall_ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => switch_reference_sides(&wall_ids);

    /// „Versetzen“ (#149): the wall `wall_id` goes `distance` metres across its axis, positive
    /// to its left seen from its start to its end, in parallel or, on an arc, concentrically
    /// with the same arc angle; the thickness stays. Straight neighbours connected at its
    /// corners that are not parallel follow to the new intersection and stay connected; other
    /// connections whose ends part and T joints whose end leaves the reference line dissolve.
    /// Accepted, it is the Undo Step „Versetzen“, unless the distance is 0; blocked, `message`
    /// reads „Die Wand wurde nicht versetzt: …“. An ID that is no wall, a distance that is not
    /// finite and an arc offset onto its centre are an error with the kernel's text („invalid
    /// change: …“), and nothing is written.
    fn offset_wall(wall_id: String, distance: f64) -> Result<ChangeResult, ErrorMessage>
        => offset_wall(&wall_id, distance);

    /// „Auf Geschoss verschieben“ (`copy` false) of the components `entity_ids` to the one
    /// Storey in `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each Storey in
    /// `storeys`. The plan and the offset from the Base Storey stay, z follows the new
    /// elevation, a Top Storey goes along by as many Storeys, and windows and doors go with
    /// their wall. Moving dissolves the connections to walls that stay behind; copies get new
    /// IDs and are connected among themselves as their originals are. Accepted, it is the Undo
    /// Step „Auf Geschoss verschieben“ or „Auf Geschoss kopieren“; moving to the own Storey
    /// changes nothing and is none. Blocked, `message` reads „Die Auswahl wurde nicht auf das
    /// Geschoss verschoben: …“ (or „… nicht auf die Geschosse kopiert: …“). No ID, an unknown
    /// ID or Storey, not exactly one Storey to move to, and a Top Storey without a Storey to go
    /// to („the Top Storey of wall-001 cannot go along: the project has no storey 1 above
    /// storey-upper“) are an error with the kernel's text („invalid change: …“).
    fn move_to_storeys(entity_ids: Vec<String>, storeys: Vec<String>, copy: bool)
        -> Result<ChangeResult, ErrorMessage> => move_to_storeys(&entity_ids, &storeys, copy);

    /// „Kopieren“ (#325): the 3D Objects `entity_ids` of the open project, with the windows
    /// and doors in them, go into the Zwischenablage of the app as they are now, instead of
    /// what it held; not into the clipboard of the system. It holds while the project is open,
    /// over every change of Storey, and ends when a project is opened or closed. It writes
    /// nothing and is no Undo Step. An error means there is no open project, or none, an
    /// unknown ID, a Subblock without its host or a component without a Base Storey („invalid
    /// change: …“); the Zwischenablage then stays as it was.
    fn copy_to_clipboard(entity_ids: Vec<String>) -> Result<(), ErrorMessage>
        => copy_to_clipboard(&entity_ids);

    /// „Einfügen“ (#325): copies of what the Zwischenablage holds on the Storey `storey`, as
    /// with „Auf Geschoss kopieren“: at the same place in plan with the same offset from the
    /// Storey, so on the Storey they were copied from they lie on their originals; new IDs,
    /// connected only among themselves; the created Change Entries name them. Accepted, it is
    /// the Undo Step „Einfügen“, and the Zwischenablage stays; blocked, `message` reads „Die
    /// Bauteile wurden nicht eingefügt: …“. An error means there is no open project, the
    /// Zwischenablage is empty („Die Zwischenablage ist leer.“), an unknown Storey („invalid
    /// change: there is no Storey …“), or the project folder could not be read or written.
    fn paste_from_clipboard(storey: String) -> Result<ChangeResult, ErrorMessage>
        => paste_from_clipboard(&storey);

    /// „Spritze“: gives the wall `entity_id` of the open project the Werkzeug-Voreinstellungen
    /// of the wall (`tool_presets`) like „Einstellungen ändern“, without its place and
    /// geometry: its axis, its arc angle and its Storeys with their offsets stay. A field that
    /// does not apply to the wall as it then is (e.g. the height of a wall with a Top Storey)
    /// is left out; a reference the project lacks falls back as for „Wand anlegen“, and
    /// `notice` says which. A new Reference Side keeps the body where it is. Accepted, it is
    /// the Undo Step „Spritze“, unless the wall already had the presets; blocked, `message`
    /// reads „Die Voreinstellung wurde nicht übertragen: …“. An error means there is no open
    /// project, the ID names no wall, or the project folder could not be read or written.
    fn spray_tool_presets(entity_id: String) -> Result<ChangeResult, ErrorMessage>
        => spray_tool_presets(&entity_id);

    /// „Nach Kriterien auswählen“: the IDs of the components of the open project that all of
    /// `criteria` hit (`{field, operator, value}`, as in `cad/criteria.json`), in the order of
    /// the project; none hit every component. With `storey`, only those whose Base Storey it
    /// is. The fields are `type`, `layer`, `assembly`, `buildingMaterial` (also in a layer of
    /// the Assembly), `storey`, `height`, `thickness` (metres) and `name`; the operators `is`,
    /// `isNot`, for `height`/`thickness` also `lessThan`/`greaterThan`, for `name` also
    /// `contains`. `null` as the value of `layer`, `assembly` or `buildingMaterial` means none
    /// (`assembly is null`: direct thickness). It changes nothing, is no Undo Step and writes
    /// no Provenance Log entry; *Suchen & Auswählen*, *Alle gleichen auswählen* and the AI of
    /// M10 use it. An error without an open project, or for invalid criteria with the Project
    /// Kernel's reason („invalid criteria: criterion 2: …“); a reference to a missing entry is
    /// none, it hits nothing. Only what the view shows is among them (#593): the Saved View
    /// `saved_view`, else the floor plan of `storey`, without both 3D with the Umbau-Filter of the
    /// session; a Layer is locked as the project has it.
    fn select_by_criteria(criteria: Vec<Criterion>, storey: Option<String>, saved_view: Option<String>)
        -> Result<Vec<String>, ErrorMessage>
        => select_by_criteria(&criteria, storey.as_deref(), saved_view.as_deref());

    /// „Transformieren“ of the components `transform.entityIds` in plan, e.g. „Drehen“
    /// (`transformation.kind: "rotate"`): their axes turn about `centre`, `[x, y]` in metres,
    /// by `angle` degrees counter-clockwise, x and y rounded to 1e-9 m, z and the arc angle
    /// stay; windows and doors go along. Connections between the components turned stay, those
    /// to walls not turned dissolve. Accepted, it is the Undo Step „Drehen“; a rotation by 0°
    /// changes nothing and is none. Blocked, `message` reads „Die Bauteile wurden nicht
    /// gedreht: …“. No ID, an unknown one or a component without an axis are an error with the
    /// kernel's text („invalid change: …“). „Spiegeln“ (`transformation.kind: "mirror"`, #145)
    /// mirrors the axes at the line through the two points of `axis`, `[[x, y], [x, y]]` in
    /// metres, and swaps start and end, so that Reference Side, layers and arc angle come out
    /// as the mirror image; connections swap their ends along, in the partners too, and windows
    /// and doors keep their place on the wall. Accepted, it is the Undo Step „Spiegeln“;
    /// blocked, „Die Bauteile wurden nicht gespiegelt: …“. Two equal points are an error
    /// („invalid change: mirroring needs an axis through two different points“). „Erhöhen“
    /// (`transformation.kind: "raise"`) changes the base offset of the components and the z of
    /// their axes by `difference` metres (negative lowers them), rounded to 1e-9 m; the plan
    /// and every connection stay. Accepted, it is the Undo Step „Erhöhen“; 0 changes nothing
    /// and is none. Blocked, `message` reads „Die Bauteile wurden nicht erhöht: …“.
    /// „Verschieben“ (`transformation.kind: "move"`, #147) moves the axes by `offset`, `[dx,
    /// dy]` in metres, like `move_objects`; it is the Undo Step „Verschieben“. With `copies` ≥
    /// 1 (#147) the components stay as they are and that many copies of them are made, copy `i`
    /// with the transformation applied `i` times, each with a new ID, its windows and doors
    /// along, and connected among the copies of its round as the originals are, to no original.
    /// Accepted, it is the one Undo Step „Kopieren“, with a Change Entry „created“ (`entries`)
    /// per copy; blocked, „Die Bauteile wurden nicht kopiert: …“. More than one mirrored copy
    /// is an error („invalid change: mirroring makes at most one copy“). An error also means
    /// there is no open project or the project folder could not be read or written.
    fn transform_objects(transform: ObjectTransform) -> Result<ChangeResult, ErrorMessage>
        => transform_objects(&transform);

    /// „Wände anlegen“: creates the straight walls `walls` (at least one) of a Polywand or a
    /// Rechteck in one change, each like `create_wall` with the connections it names, and
    /// connects them end to start as `chain` says: `open` in a row, `closed` in a ring of at
    /// least three (the last one's end to the first one's start as well), `unchained` not.
    /// Accepted, the walls are the one Undo Step „Wände anlegen“; blocked, e.g. because the
    /// ends of a chain do not meet, nothing is written and `message` reads „Die Wände wurden
    /// nicht angelegt: …“. No wall, or a closed chain of fewer than three, is an error with the
    /// kernel's text („invalid change: …“), and nothing is written. `saved_view` as for
    /// `create_wall`.
    fn create_walls(walls: Vec<NewWall>, chain: WallChain, saved_view: Option<String>)
        -> Result<ChangeResult, ErrorMessage>
        => create_walls_in(&walls, chain, saved_view.as_deref());

    /// „Decke anlegen“ (#303): creates a slab in the open project on the Storey
    /// `slab.baseStorey`, its top on the Storey's elevation, with the outline `slab.outline`
    /// (a closed ring of points `[x, y]` in metres with the bulge of the piece to the next
    /// point, 0 straight) and the parameters `slab.parameters` of its Main Node, e.g. the
    /// Werkzeug-Voreinstellungen of the tool `slab` (`tool_presets`). A reference the project
    /// lacks falls back instead of blocking the slab (a Layer to the first Layer, an Assembly
    /// to the standard thickness without Building Material, a Building Material to none), and
    /// `notice` says so. Accepted, it is the Undo Step „Decke anlegen“; an outline with fewer
    /// than three points, without area or crossing itself is `blocked`, nothing is written,
    /// and `message` reads „Die Decke wurde nicht angelegt: …“. An error means there is no
    /// open project, a parameter is unknown or of the wrong kind, or the project folder could
    /// not be read or written.
    fn create_slab(slab: NewSlab) -> Result<ChangeResult, ErrorMessage> => create_slab(&slab);

    /// „Aussparung anlegen“: cuts the ring `cutout.ring` (points `[x, y]` in metres in plan,
    /// each with the bulge of the piece to the next one, 0 straight) out of the slab
    /// `cutout.slabId`, through all its layers. A ring that overlaps or touches cut-outs
    /// merges with them, one that touches the outline becomes an indentation of it. Accepted,
    /// it is the Undo Step „Aussparung anlegen“ and writes only the slab's record. An error
    /// means there is no open project, the ID is no slab, the ring lies outside the slab,
    /// reaches beyond its outline or cuts it in pieces, a ring or the slab has an arc (not
    /// yet), or the project folder could not be read or written.
    fn create_slab_cutout(cutout: NewSlabCutout) -> Result<ChangeResult, ErrorMessage>
        => create_slab_cutout(&cutout);
    /// „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“, „Gefälle löschen“ (#314):
    /// the operation `edit.operation` (`kind` `set`, `move`, `turn` or `delete`) on the slope
    /// arrows of the slab `edit.slabId`, one Undo Step named after it that writes only the
    /// slab's record; „Teilungslinie setzen“, „Teilungslinie verschieben“, „Teilungslinie
    /// löschen“ (#315, `kind` `setDivider`, `moveDivider`, `deleteDivider`) on its slope
    /// dividers. A slope naming a layer the slab lacks or a slope divider outside the outline
    /// is `blocked` („Das Gefälle wurde nicht gesetzt: …“); an error means there is no open
    /// project, the ID is no slab, the index names no slope or slope divider, the direction
    /// or the slope divider has no length or the slope is negative.
    fn edit_slab_slope(edit: SlabSlopeEdit) -> Result<ChangeResult, ErrorMessage>
        => edit_slab_slope(&edit);

    /// „Umriss bearbeiten“: does `edit.operation` to the ring `edit.ring` (the outline or the
    /// cut-out at `index`, from 0) of the slab `edit.slabId`: insert a point after point
    /// `edge` („Punkt einfügen“), move point `index` to `to` („Punkt verschieben“) or delete
    /// it while three stay („Punkt löschen“); points `[x, y]` in metres in plan, counted from
    /// 0. A cut-out brought onto or beyond the outline becomes an indentation of it.
    /// Accepted, it is one Undo Step named after the operation and writes only the slab's
    /// record. An error means there is no open project, the ID is no slab, the slab lacks the
    /// ring, point or edge, the ring would cross itself or lose one of its last three points,
    /// or the project folder could not be read or written.
    fn edit_slab_outline(edit: SlabOutlineEdit) -> Result<ChangeResult, ErrorMessage>
        => edit_slab_outline(&edit);

    /// „Decke aus Wänden“ (Zauberstab): a new slab whose outline is the smallest area round
    /// `wand.point` (`[x, y]` in metres in plan) that the walls of `wand.baseStorey` enclose,
    /// along their inner faces, outer faces or axes (`wand.edge`), counter-clockwise from its
    /// corner at the bottom left, arcs as bulges; with `wand.slabId` a cut-out of that slab
    /// instead. Accepted, it is the Undo Step „Decke aus Wänden“ or „Aussparung aus Wänden“.
    /// An error means there is no open project, the point lies in a wall or in no area the
    /// walls enclose, a parameter is unknown or of the wrong kind, or the project folder could
    /// not be read or written.
    fn create_slab_from_walls(wand: SlabFromWalls) -> Result<ChangeResult, ErrorMessage>
        => create_slab_from_walls(&wand);

    /// „Fenster anlegen“ (#331): a new window in the wall `window.hostRef`, its anchor point
    /// (`window.anchor` `left`, `center` or `right`) `window.distance` metres along the axis
    /// from its start, its exterior on the wall side `window.exteriorSide` (`left` or
    /// `right`), with the parameters `window.parameters` of its Main Node, e.g. the
    /// Werkzeug-Voreinstellungen of the tool `window` (`tool_presets`); a Layer the project
    /// lacks falls back to the first, and `notice` says so. Accepted, it is the Undo Step
    /// „Fenster anlegen“ and writes `objects/<wall>/<window>.json`. One not touching the
    /// wall or over another opening of it is `blocked`, one reaching beyond it is allowed
    /// (ADR 0018); nothing is written, and `message` reads „Das Fenster wurde nicht angelegt: …“. An error means
    /// there is no open project, the host is no wall, a parameter is unknown or of the wrong
    /// kind, or the project folder could not be read or written.
    fn create_window(window: NewWindow) -> Result<ChangeResult, ErrorMessage>
        => create_window(&window);

    /// „Öffnung verschieben“: gives the windows and doors `moves` new centres along their
    /// walls (`centerDistance`, metres from the start of the axis), in one change; only the
    /// centre of each file changes. Accepted, it is the Undo Step „Öffnung verschieben“. An
    /// opening no longer touching its wall or overlapping another one is `blocked`, one
    /// reaching beyond it is allowed (ADR 0018), unless the project had that error already; nothing is written, and `message` reads „Die Öffnung wurde nicht
    /// verschoben: …“. An ID that is no window or door, a centre that is not finite and no
    /// move at all are an error with the kernel's text.
    fn move_openings(moves: Vec<OpeningMove>) -> Result<ChangeResult, ErrorMessage>
        => move_openings(&moves);

    /// „Öffnung multiplizieren“: `multiplyOpening.count` copies of the window or door
    /// `multiplyOpening.entityId` along its wall, `multiplyOpening.distance` metres apart (and
    /// from the original to the first copy; negative towards the start of the axis). Each copy
    /// gets a new ID and a file of its own in the folder of the wall; accepted, it is one Undo
    /// Step „Öffnung multiplizieren“. A copy not touching its wall or overlapping another
    /// opening is `blocked`, one reaching beyond it is allowed (ADR 0018); nothing is written, and `message` reads „Die
    /// Öffnung wurde nicht multipliziert: …“. An ID that is no window or door, no copy at all
    /// and a distance that is not finite are an error with the kernel's text.
    fn multiply_opening(multiply_opening: MultiplyOpening) -> Result<ChangeResult, ErrorMessage>
        => multiply_opening(&multiply_opening);

    /// „In andere Wand verschieben“: puts the window or door `rehost.entityId` into the wall
    /// `rehost.hostRef` at the centre `rehost.centerDistance` (metres from the start of its
    /// axis); it keeps ID and values, its file goes into the folder of the new wall, and a
    /// wall running the other way swaps the sides so that outside stays outside. Accepted, it
    /// is the Undo Step „Öffnung in andere Wand verschieben“. One not touching the wall or
    /// overlapping another opening is `blocked`, one reaching beyond it is allowed (ADR 0018);
    /// nothing is written,
    /// and `message` reads „Die Öffnung wurde nicht in die andere Wand verschoben: …“. An ID
    /// that is no window or door, a host that is no wall and a centre that is not finite are an
    /// error with the kernel's text.
    fn rehost_opening(rehost: OpeningRehost) -> Result<ChangeResult, ErrorMessage>
        => rehost_opening(&rehost);

    /// „Links/rechts spiegeln“ (`flip.flip` = `hinge`) and „Aufschlag wechseln“ (`swing`) of the
    /// windows and doors `flip.entityIds`: a door swaps its hinge side or its swing side, a
    /// window mirrors its division with the hinge of every field; the direction after DIN
    /// follows. Accepted, it is the Undo Step „Links/rechts spiegeln“ or „Aufschlag wechseln“.
    /// An ID that is no window or door and the swing of a window are an error with the
    /// kernel's text.
    fn flip_openings(flip: OpeningFlip) -> Result<ChangeResult, ErrorMessage>
        => flip_openings(&flip);

    /// „Tür anlegen“: creates a door in the wall `door.hostRef`, its anchor point
    /// (`door.anchor` `left`, `center` or `right`) `door.distance` metres along the axis from
    /// its start, its hinge at the edge `door.hingeSide` (`left` nearer the start, `right`
    /// nearer the end) and its leaf opening to the wall side `door.swingSide`, with the
    /// parameters `door.parameters` of its Main Node, e.g. the Werkzeug-Voreinstellungen of
    /// the tool `door` (`tool_presets`); a Layer the project lacks falls back to the first, and
    /// `notice` says so. Accepted, it is the Undo Step „Tür anlegen“ and writes
    /// `objects/<wall>/<door>.json`. One not touching the wall or over another opening of
    /// it is `blocked`, one reaching beyond it is allowed (ADR 0018); nothing is written, and `message` reads „Die
    /// Tür wurde nicht angelegt: …“. An error means there is no open project, the host is no
    /// wall, a parameter is unknown or of the wrong kind, or the project folder could not be
    /// read or written.
    fn create_door(door: NewDoor) -> Result<ChangeResult, ErrorMessage>
        => create_door(&door);

    /// „In Wand einpassen“: brings the windows and doors `ids` into their walls: the centre is
    /// shifted into the wall, width and height are shrunk only where shifting does not reach
    /// (round the middle of the wall), the anchor stays. One Undo Step „In Wand einpassen“;
    /// an opening that fits stays as it is. An overlap with another opening afterwards is
    /// `blocked`, nothing is written, and `message` reads „Die Öffnung wurde nicht in die
    /// Wand eingepasst: …“. No ID and an ID that is no window or door are an error with the
    /// kernel's text.
    fn fit_openings(ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => fit_openings(&ids);

    /// „In Typ übernehmen“: the value `value.key` of the window or door `value.entityId`, which
    /// overrides its type, goes into the type and leaves the file of the window; every window
    /// of the type that does not override it gets it. Accepted, it is one Undo Step „In Typ
    /// übernehmen“ with a Change Entry for the window and one for the type; a value the window
    /// does not override changes nothing. An ID that is no window or door or one without a
    /// type, a key that is no value of a type and a value that does not apply to the type
    /// (a value of a sill the type has off) are an error with the kernel's text.
    fn take_into_type(value: OpeningTypeValue) -> Result<ChangeResult, ErrorMessage>
        => take_into_type(&value);

    /// „Auf Typ zurücksetzen“: the value `value.key` leaves the file of the window or door
    /// `value.entityId`, which then reads the value of its type. Accepted, it is one Undo Step
    /// „Auf Typ zurücksetzen“; a value the window does not override changes nothing. Errors as
    /// for `take_into_type`.
    fn reset_to_type(value: OpeningTypeValue) -> Result<ChangeResult, ErrorMessage>
        => reset_to_type(&value);

    /// „Als Typ speichern“: a new Window or Door Type named `save.name`, with the next code
    /// (F01, T01 …), of the values of the window or door `save.entityId`, which then names it
    /// in `typeRef` and loses those values, so that it looks as before. Accepted, it is one
    /// Undo Step „Als Typ speichern“ with a Change Entry for the window and one for the new
    /// type. An ID that is no window or door is an error with the kernel's text.
    fn save_as_type(save: OpeningTypeSave) -> Result<ChangeResult, ErrorMessage>
        => save_as_type(&save);

    /// „Stutzen“: cuts off the part of the straight wall `wallTrim.wallId` around the clicked
    /// point `wallTrim.point`, `[x, y]` in metres in plan, between the nearest crossings of its
    /// reference line with those of other walls of its Storey, or from the nearest crossing up
    /// to its end. A middle piece leaves two walls (the second with a new ID, which takes over
    /// the connections of the old end); a new end strictly between the ends of the crossing
    /// wall is connected to it as a T, one on an end of it as a corner. Accepted, it is the
    /// Undo Step „Stutzen“; blocked (e.g. an overlap of two openings), `message` reads
    /// „Die Wand wurde nicht gestutzt: …“. An ID that is no straight wall, a point not between
    /// its ends and a wall that no other wall crosses are an error with the kernel's text, and
    /// nothing is written.
    fn trim_wall(wall_trim: WallTrim) -> Result<ChangeResult, ErrorMessage>
        => trim_wall(&wall_trim);

    /// „Teilen“: splits each of the walls `entity_ids` that the infinite line through the two
    /// points `line`, `[[x, y], [x, y]]` in metres in plan, crosses, at each crossing of its
    /// reference line strictly between its ends; an arc wall where the line crosses its arc,
    /// each part with its share of the arc angle. Each wall keeps its ID up to its first cut,
    /// each further part is a new wall (e.g. `wall-004`); the parts are connected, the
    /// connections of the old end go over to the last part, as with `split_wall`, and windows
    /// and doors go into the part in which their centre lies. A wall the line does not cross
    /// stays. Accepted, it is the Undo Step „Teilen“ with a Change Entry per wall; blocked,
    /// `message` reads „Die Bauteile wurden nicht geteilt: …“. No ID, an ID that is no wall, a
    /// line of two same points and a line that crosses none of the walls are an error with the
    /// kernel's text („invalid change: …“), and nothing is written.
    fn split_objects(entity_ids: Vec<String>, line: [[f64; 2]; 2])
        -> Result<ChangeResult, ErrorMessage> => split_objects(&entity_ids, line);

    /// „Kante krümmen“: bends the wall `wallCurve.wallId` so that it runs on the arc through
    /// the ends of its axis and `wallCurve.through`, `[x, y]` in metres in plan; the kernel
    /// sets `placement.arcAngle` from the three, and a point on the chord makes the wall
    /// straight. The ends and their connections stay; a T joint on its body whose end leaves
    /// the reference line dissolves. Accepted, it is the Undo Step „Kante krümmen“ (the same
    /// arc again is none); blocked (e.g. an overlap of two openings), `message` reads „Die
    /// Kante wurde nicht gekrümmt: …“. An unknown ID, one that is no wall and a point on the
    /// line of the axis outside the wall are an error with the kernel's text („invalid change:
    /// …“), and nothing is written.
    fn curve_wall(wall_curve: WallCurve) -> Result<ChangeResult, ErrorMessage>
        => curve_wall(&wall_curve);

    /// „Anpassen“: lengthens or shortens each of the straight walls `wallAdjust.wallIds` at its
    /// end nearer to the straight wall `wallAdjust.targetWall`, up to the line through its
    /// reference line; the end is connected to the target as a T strictly between its ends, as
    /// a corner on one of its ends, else not at all, and leaves the walls it was connected to
    /// if it moves. Accepted, it is the Undo Step „Anpassen“; blocked (e.g. an overlap of two openings), `message`
    /// reads „Die Wände wurden nicht angepasst: …“. Walls parallel to
    /// the target stay as they are, and `notice` names them („Parallel zur Ziel-Wand und daher
    /// nicht angepasst: wall-005.“); with nothing else to do it is no Undo Step. No wall, the
    /// target among the walls, an ID that is no wall and an arc wall are an error with the
    /// kernel's text, and nothing is written.
    fn adjust_walls(wall_adjust: WallAdjust) -> Result<ChangeResult, ErrorMessage>
        => adjust_walls(&wall_adjust);

    /// „Multiplizieren“ (#148): a row of `transform.copies` copies of the components
    /// `transform.entityIds` in one change, copy `i` with `transform.transformation`, the step
    /// of the row, applied `i` times, like the copies of `transform_objects` (new IDs, windows
    /// and doors along, connected among the copies of a round like the originals). The UI works
    /// out the step and the number from the method of the dialog (Abstand, Verteilen, Füllen);
    /// the kernel only knows „`n` copies with a step“. Accepted, it is the one Undo Step
    /// „Multiplizieren“, whatever the transformation, with a Change Entry „created“ per copy;
    /// blocked, `message` reads „Die Bauteile wurden nicht multipliziert: …“. No copies are an
    /// error („Multiplizieren braucht mindestens eine Kopie.“), as are the errors of
    /// `transform_objects`, and nothing is written.
    fn multiply_objects(transform: ObjectTransform) -> Result<ChangeResult, ErrorMessage>
        => multiply_objects(&transform);

    /// The Umbau-Filter of 3D (#326): chooses the Umbau-Filter `filter_id` of the project (#586; an
    /// ID it does not have stands for its first entry), which hides components by their
    /// `renovationStatus` (a component without it is new). The state of the project, whose 3D scene
    /// lacks the hidden components, which no selection there takes; a floor plan has the one of its
    /// view (`change_saved_view`, #593). The choice holds for the session through every change, until
    /// the project is opened or closed; nothing is written, so there is neither a Working Change nor
    /// an Undo Step. An error without an open project.
    fn choose_renovation_filter(filter_id: String) -> Result<ProjectState, ErrorMessage>
        => choose_renovation_filter(&filter_id);

    /// Whether presets of the tool `tool` are saved in the user-local folder, e.g. by an earlier
    /// session; without, `tool_presets` gives the standard values. An error for a tool without a
    /// list.
    fn has_saved_tool_presets(tool: String) -> Result<bool, ErrorMessage>
        => has_saved_tool_presets(&tool);

    /// Die Bauteil-Liste (#224): every 3D Object of the open project, in the order of the
    /// project, with its `id`, `objectType` (e.g. `wall`, `window`), `name` (if it has one),
    /// `storeyId` (the Base Storey; a Subblock has none of its own) and `hostId` (the host of a
    /// Subblock, e.g. the wall of a window). Windows and doors are in it though the scenes show
    /// only walls. It changes nothing and is no Undo Step. An error without an open project.
    fn component_list() -> Result<Vec<ComponentEntry>, ErrorMessage> => component_list();

    /// „AI Access ändern“ (#225), the Schloss of the Bauteil-Liste: the components `entity_ids`
    /// of the open project get the AI Access `access` (`locked`: the AI may change them in no
    /// way; `free`), as one Undo Step „Für KI sperren“ or „Für KI freigeben“; the result holds
    /// the state of the project afterwards. For the user nothing else changes; the list and the
    /// scene carry the new `aiAccess`. An error means there is no open project, no ID or one
    /// that names no component, or the project folder could not be read or written.
    fn change_ai_access(entity_ids: Vec<String>, access: AiAccess)
        -> Result<ChangeResult, ErrorMessage> => change_ai_access(&entity_ids, access);

    use ai_commands::send_ai_order;
    use ai_commands::cancel_ai_order;

    /// Konten (#218): the accounts with the AI providers that take an API key, in their order,
    /// each with whether a key is set (`keySet`) and its last four characters (`keyEnd`), never
    /// the key itself. An error if the keychain of the operating system cannot be read.
    fn ai_accounts() -> Result<Vec<AiAccount>, ErrorMessage> => ai_accounts();

    /// Sets `key` as the API key of the provider `provider` in the keychain of the operating
    /// system, in place of the one before, and answers with its account (without the key). An
    /// error for an empty key or an unknown provider.
    fn set_ai_key(provider: String, key: String) -> Result<AiAccount, ErrorMessage>
        => set_ai_key(&provider, &key);

    /// Removes the API key of the provider `provider` from the keychain and answers with its
    /// account.
    fn remove_ai_key(provider: String) -> Result<AiAccount, ErrorMessage>
        => remove_ai_key(&provider);

    use ai_commands::check_ai_key;

    use github_commands::github_account;
    use github_commands::start_github_sign_in;
    use github_commands::github_sign_in_status;

    /// *Abbrechen* while the sign-in waits for the browser (#419): ends the sign-in that runs,
    /// so a confirmation on GitHub after it keeps no token.
    fn cancel_github_sign_in() => cancel_github_sign_in();

    /// *Abmelden* (#409): removes the GitHub token from the keychain of the operating system.
    fn sign_out_of_github() -> Result<(), ErrorMessage> => sign_out_of_github();

    use github_commands::open_github_page;
    use github_commands::github_repositories;
    use github_commands::connect_new_github_repository;

    /// Whether the Remote of the open project lies on GitHub (#411): only then has the project
    /// issues, and the left side the tab *Issues*.
    fn remote_on_github() -> Result<bool, ErrorMessage> => remote_on_github();

    /// The issues of the project's repository on GitHub read last (`githubIssues`) with
    /// the comments read since, cut anew into text and references against the open model,
    /// without asking GitHub; none before.
    fn known_github_issues() -> Result<Vec<GithubIssue>, ErrorMessage> => known_github_issues();

    /// The issues read last (`knownGithubIssues`) whose title, text or comments read so far
    /// mention the component `id` of the open model, also under its Branch ID (#458) or an ID
    /// it had before a merge renumbered it (#413): number, title and whether it is open, open
    /// ones first.
    fn component_issues(id: String) -> Result<Vec<ComponentIssue>, ErrorMessage> => component_issues(&id);

    use github_commands::github_issues;
    use github_commands::github_issue_comments;
    use github_commands::create_github_issue;
    use github_commands::create_issue_from_comment;

    /// The open AI Change Set of the project (Approval Mode, #223): the text of its order, its
    /// entries not yet decided (`open` or `blocked`, each with `acceptable` and `dependsOn`)
    /// and the `preview` of the open ones, the scenes after them with only the components they
    /// create, change or delete, each wall and mesh with `proposed`. `null` without one: no
    /// order in Approval, every entry decided, or a new order, opening or closing a project
    /// discarded it. Every change of the project checks it again; it changes nothing.
    fn ai_open_set() -> Option<AiOpenSet> => ai_open_set();

    /// Accepts (`accept`) or rejects (`reject`) the entries `numbers` of the open AI Change Set
    /// (#223). Accepting applies them as one Undo Step „KI: <Auftrag gekürzt>“; rejecting takes
    /// them out of the set with the entries that depend on them and changes no file. The result
    /// holds the state of the project afterwards; a decision that cannot be made (e.g. an entry
    /// whose dependency is still open) is `blocked` with a message and changes nothing, and
    /// `notice` names a Provenance Log that could not be written. An error means there is no
    /// open project or the project folder could not be read or written.
    fn decide_ai_entries(numbers: Vec<u32>, decision: AiDecision)
        -> Result<ChangeResult, ErrorMessage> => decide_ai_entries(&numbers, decision);

    /// The AI providers in their order (#220), for the head of the chat and *Konten*, each with
    /// the models its adapter ships (`models`: ID, name, whether it reads pictures and PDFs;
    /// the standard model first), the day of that list (`modelsAsOf`) and the model a new chat
    /// starts with (`defaultModel`: the one set in *Konten*, else the first of the list, empty
    /// for a provider without a list).
    fn ai_providers() -> Vec<AiProviderInfo> => ai_providers();

    /// Sets the standard model of the provider `provider` (#220) to `model`, any name, or
    /// `null` for the standard model of the adapter; it lies in the user-local folder, never in
    /// the project. Answers with the provider. An error for an unknown provider.
    fn set_default_model(provider: String, model: Option<String>)
        -> Result<AiProviderInfo, ErrorMessage> => set_default_model(&provider, model.as_deref());

    /// The most rounds an order to the AI may take (#452), as the user set it, else 10; it lies
    /// in the user-local folder, never in the project.
    fn ai_max_rounds() -> u32 => ai_max_rounds();

    /// Sets the most rounds an order may take (#452), 1 to 100, and answers with it. An error for
    /// another number, which changes nothing.
    fn set_ai_max_rounds(rounds: u32) -> Result<u32, ErrorMessage> => set_ai_max_rounds(rounds);

    /// The current conversation of the open project (#220, #281): its lines and the provider
    /// and model chosen, empty if there is none. Every conversation lies as a file of its own
    /// in the user-local folder, never in the project. An error without an open project.
    fn ai_chat() -> Result<AiChatRecord, ErrorMessage> => ai_chat();

    /// Saves `chat` as the current conversation of the open project, in place of the one
    /// before (#220); the first save of one with lines gives it its ID (#281), an empty one is
    /// never written. An error without an open project.
    fn save_ai_chat(chat: AiChatRecord) -> Result<(), ErrorMessage> => save_ai_chat(&chat);

    /// *Neuer Chat* (#281): the current conversation stays in the archive and an empty one
    /// begins. An error without an open project.
    fn new_ai_chat() -> Result<(), ErrorMessage> => new_ai_chat();

    /// The conversations of the open project (#282), the newest first, each with its ID, its
    /// beginning, provider and model, the number of its lines and the start of its first line
    /// of the user. One whose file is missing or is no chat is left out. An error without an
    /// open project.
    fn ai_chats() -> Result<Vec<AiChatSummary>, ErrorMessage> => ai_chats();

    /// The conversation `id` of the open project, to read it (#282); it does not become the
    /// current one. An error for one that is missing or is no chat.
    fn ai_chat_by_id(id: String) -> Result<AiChatRecord, ErrorMessage> => ai_chat_by_id(&id);

    /// Deletes the conversation `id` of the open project, its JSON and its Markdown (#282); if
    /// it is the current one, an empty one begins. An error for one that is missing.
    fn delete_ai_chat(id: String) -> Result<(), ErrorMessage> => delete_ai_chat(&id);

    /// Sets the address and the model name of the local OpenAI-compatible server `provider`
    /// (#219), e.g. `http://localhost:11434/v1` and `llama3.1`; empty text is not set. They are
    /// kept in the user-local folder, never in the project. Answers with its account. An error
    /// for a provider with a fixed address and for an address that does not start with
    /// `http://` or `https://`.
    fn set_ai_server(provider: String, address: String, model: String)
        -> Result<AiAccount, ErrorMessage> => set_ai_server(&provider, &address, &model);

    /// Nachfrage bei Sperren (#226): answers the `question` of the entry `number` of the open
    /// AI Change Set, an entry blocked because it would change components locked for the AI.
    /// `allowOnce` (*Einmalig erlauben*) lets the AI change them in this order only; `unlock`
    /// (*Sperre aufheben*) sets their AI Access to `free`, its own Undo Step „Für KI
    /// freigeben“, which a locked Layer does not offer (`unlockable`). Then the entry is
    /// checked again: in Full Access it is applied at once („KI: <Auftrag gekürzt>“), in
    /// Approval it becomes acceptable. An answer that cannot be given, or an entry still
    /// blocked, is `blocked` with a message; `notice` names a Provenance Log that could not be
    /// written. An error means there is no open project or the project folder could not be read
    /// or written.
    fn answer_ai_lock(number: u32, answer: AiLockAnswer) -> Result<ChangeResult, ErrorMessage>
        => answer_ai_lock(number, answer);

    /// The tokens and estimated costs of every order so far (#231), by day (`days`) and by
    /// month (`months`) for each provider, the latest period first. A day is a day in UTC. The
    /// costs follow the price list of now. They lie in the user-local folder, never in the
    /// project.
    fn ai_usage() -> AiUsage => ai_usage();

    /// The price list of the models (#231): USD for a million tokens in and out, the shipped
    /// prices with the day they were checked (`asOf`) and the ones the user changed
    /// (`changed`).
    fn ai_prices() -> AiPriceList => ai_prices();

    /// Sets the price of the model `model` to `rates` and answers with the list. An error for a
    /// price below 0 or that is no number.
    fn set_ai_price(model: String, rates: AiRates) -> Result<AiPriceList, ErrorMessage>
        => set_ai_price(&model, rates);

    /// Takes every change of the user back, so the shipped prices count again; answers with the
    /// list.
    fn reset_ai_prices() -> Result<AiPriceList, ErrorMessage> => reset_ai_prices();

    /// *Merken* (#517): keeps the AI Directive that the open question `id` (a line `directive`)
    /// of the current conversation shows, as it is saved, for the open project; the AI gets it
    /// with every order from the next one on. It lies in the user-local folder, never in the
    /// project, and is no Undo Step. *Verwerfen* needs no call: the UI saves the question as
    /// `rejected`. An error, which keeps nothing, for a question that is not in the current
    /// conversation or decided already, and for a memory that cannot be read or written.
    fn remember_ai_directive(id: String) -> Result<(), ErrorMessage> => remember_ai_directive(&id);

    /// The AI Directives that hold in the open project (#518), the oldest first: those of the
    /// project (`project`) and those for every project (`global`). For a file that cannot be
    /// read `failure` says why; it is left as it is, and none of its directives holds. An error
    /// without an open project.
    fn ai_memory() -> Result<AiMemory, ErrorMessage> => ai_memory();

    /// Changes the text of the AI Directive `id` of the list `scope` (#518), from the next
    /// order on; kept is one line without characters nobody sees. An error, which changes
    /// nothing, for a text that is empty, longer than 500 characters or that of another
    /// directive, for a directive that is gone, and for a file that cannot be read or written.
    fn edit_ai_directive(scope: AiDirectiveScope, id: String, text: String)
        -> Result<(), ErrorMessage> => edit_ai_directive(scope, &id, &text);

    /// Makes the AI Directive `id` of the list `scope` hold where `to` says (#518), from the
    /// next order on: in every project, or only in the open one. One that is there already with
    /// the same text stays the only one. An error, which changes nothing, for a directive that
    /// is gone and for a file that cannot be read or written.
    fn move_ai_directive(scope: AiDirectiveScope, id: String, to: AiDirectiveScope)
        -> Result<(), ErrorMessage> => move_ai_directive(scope, &id, to);

    /// Deletes the AI Directive `id` of the list `scope` (#518), from the next order on. An
    /// error, which changes nothing, for one that is gone and for a file that cannot be read or
    /// written.
    fn delete_ai_directive(scope: AiDirectiveScope, id: String) -> Result<(), ErrorMessage>
        => delete_ai_directive(scope, &id);

    /// „In Block aufnehmen“ (`change.hostRef` names the host) and „Aus Block lösen“ (`null`) of
    /// the Freiformen and Objekte `change.entityIds`: each gets its role, its host and the Storey
    /// that goes with it, and its file moves with those of all that sits in it, into the folder
    /// of the new topmost Block or into one of its own. Accepted, it is one Undo Step with the
    /// title of the action. With a component or the host on a locked Layer it is `blocked`,
    /// nothing is written, and `message` reads „Die Bauteile wurden nicht aufgenommen: …“ or „Die
    /// Bauteile wurden nicht gelöst: …“. A host that is the component itself or sits in it is an
    /// error with a message for the user; another ID, an unknown host and taking out what sits
    /// in none are an error with the kernel's text.
    fn move_into_block(change: MoveIntoBlock) -> Result<ChangeResult, ErrorMessage>
        => move_into_block(&change);

    /// „Treppe anlegen“ (#604): creates a stair on the Storey `stair.baseStorey` up to the higher
    /// Storey `stair.topStorey`, along the Walking Line `stair.walkingLine` from the Antritt to
    /// the Austritt (points `[x, y]` in metres), with the parameters `stair.parameters` over the
    /// standard values, e.g. the Werkzeug-Voreinstellungen of the tool `stair` (`tool_presets`);
    /// what they name and the project lacks falls back, and `notice` says so. Accepted, it is the
    /// Undo Step „Treppe anlegen“ and writes `objects/<stair>/object.json`. A Walking Line no
    /// stair can be built on, and Storeys that are missing or not one above the other, are
    /// `blocked`: nothing is written, and `message` reads „Die Treppe wurde nicht angelegt: …“.
    /// An error means there is no open project, a parameter is unknown, computed, of the wrong
    /// kind or does not apply, or the project folder could not be read or written.
    fn create_stair(stair: NewStair) -> Result<ChangeResult, ErrorMessage>
        => create_stair(&stair);

    /// „Lauflinie bearbeiten“ (#610): one operation of the Pet Palette on the Walking Line of the
    /// stair `edit.stairId`, by its `kind`: „Knick einfügen“ (`insertPoint` on the piece
    /// `segment`), „Punkt der Lauflinie verschieben“ (`movePoint`) or „Knick löschen“
    /// (`deletePoint`); points and pieces are counted from 0 from the Antritt. Accepted, it is
    /// the Undo Step of that name and writes `objects/<stair>/object.json`; the width stays. A
    /// Walking Line no stair can be built on is `blocked`: nothing is written. An error means
    /// there is no open project, `stairId` is no stair, its Walking Line lacks the point or piece
    /// or would lose one of its last two points, or the project folder could not be read or
    /// written.
    fn edit_walking_line(edit: WalkingLineEdit) -> Result<ChangeResult, ErrorMessage>
        => edit_walking_line(&edit);

    /// The details the window or door `entityId` has, e.g. no sill that is off, each with the ID
    /// of its `part` if it is promoted; those without one `promote_part` takes. An error with the
    /// kernel's text for any other ID.
    fn opening_details(entity_id: String) -> Result<Vec<OpeningDetailEntry>, ErrorMessage>
        => opening_details(&entity_id);

    /// „Detail fördern“: the detail `promotion.part` of the window or door `promotion.entityId`
    /// gets an ID and a file of its own, as a `part` that sits in it. Accepted, it is one Undo
    /// Step, and the Change Entries name the new `part`. With the opening on a locked Layer it is
    /// `blocked`, nothing is written, and `message` reads „Das Detail wurde nicht gefördert: …“.
    /// Another ID, a detail the opening does not have and one promoted already are an error with
    /// the kernel's text.
    fn promote_part(promotion: PartPromotion) -> Result<ChangeResult, ErrorMessage>
        => promote_part(&promotion);

    /// „Detail zurücknehmen“ of the `part` `entityId`: its values go back into its window or door,
    /// and its file goes. Accepted, it is one Undo Step. With the opening on a locked Layer it is
    /// `blocked`, nothing is written, and `message` reads „Das Detail wurde nicht zurückgenommen:
    /// …“. An ID that is no `part` and one other components sit in are an error with the kernel's
    /// text.
    fn demote_part(entity_id: String) -> Result<ChangeResult, ErrorMessage>
        => demote_part(&entity_id);

    use app_version;

    use check_for_update::<tauri::Wry>;

    use install_update;

    /// The branches the views of the open project stand on (#585), by the ID of their View, the
    /// 3D view as `3d`: only branches that still exist, none without an open project.
    fn view_branches() -> BTreeMap<String, Vec<String>> => view_branches();

    /// Keeps for the next start, in the user-local folder, that the view `view_id` of the open
    /// project stands on the branch `branch`; the project stays as it is.
    fn remember_view_branch(view_id: String, branch: String)
        => remember_view_branch(&view_id, &branch);

    /// Drops that the view `view_id` stands on the branch `branch`: its tab is closed.
    fn forget_view_branch(view_id: String, branch: String)
        => forget_view_branch(&view_id, &branch);

    /// The fields of a View Override (#591): Sichtbarkeit, Stift, Farbe, Füllung and Linientyp,
    /// each optional, with the Line Types of the open project as options. An error without an
    /// open project.
    fn view_override_parameters() -> Result<Vec<ParameterDefinition>, ErrorMessage>
        => view_override_parameters();

    /// „Darstellung in View ändern“ (#591): draws the components `entity_ids` by `settings` in
    /// the floor plan View `view_id` and in no other, one Undo Step. A field without a value
    /// leaves the View Override, the others stay; one that keeps no field is removed. `blocked`
    /// for a value a drawing cannot have. An error, which writes nothing, for a field that is
    /// not about the drawing (e.g. `offset`), an unknown View or component, one on another
    /// Storey, or no component.
    fn set_view_override(
        view_id: String,
        entity_ids: Vec<String>,
        settings: Vec<ParameterSetting>
    ) -> Result<ChangeResult, ErrorMessage>
        => set_view_override(&view_id, &entity_ids, settings);

    /// „Darstellung in View zurücksetzen“ (#591): removes the View Overrides in the View
    /// `view_id` that `ids` name, by their components or by their own IDs, e.g. where the
    /// component is missing; one Undo Step. A component without one stays as it is. An error for
    /// an unknown View or ID and for no ID.
    fn reset_view_overrides(view_id: String, ids: Vec<String>)
        -> Result<ChangeResult, ErrorMessage>
        => reset_view_overrides(&view_id, &ids);

    /// „Saved View umbenennen“ (#582): gives the Saved View `id` the name `name`, one Undo Step;
    /// what is unsaved of it stays. An error for an ID that is no Saved View, an empty name and
    /// the name it has already.
    fn rename_saved_view(id: String, name: String) -> Result<ChangeResult, ErrorMessage>
        => rename_saved_view(&id, &name);

    /// „Saved View duplizieren“ (#582): a new Saved View like `id` as it is saved, with an ID of
    /// its own (`created` in `entries`) and a name no other has, e.g. „Umbau Kopie“; one Undo
    /// Step. An error for an ID that is no Saved View and for one whose View is missing.
    fn duplicate_saved_view(id: String) -> Result<ChangeResult, ErrorMessage>
        => duplicate_saved_view(&id);

    /// „Saved View löschen“ (#582): removes the Saved View `id` and forgets what is unsaved of
    /// it, one Undo Step; its View stays. An error for an ID that is no Saved View, e.g. a View.
    fn delete_saved_view(id: String) -> Result<ChangeResult, ErrorMessage>
        => delete_saved_view(&id);
}

/// Asks the user for a folder with the native dialog of the operating system, titled
/// `title`; `null` if the user cancelled the dialog.
#[tauri::command]
#[specta::specta]
pub async fn pick_folder(window: Window, title: String) -> Option<PathBuf> {
    // Async, so the dialog waits for the user outside the main thread.
    folder_dialog::pick_folder(&window, &title)
}

/// „Attribute ändern“: creates, changes and deletes entries of the CAD Attributes of the open
/// project as `edits` say, all in one change, the Undo Step `step_name` (#174, e.g. „Layer
/// ändern“ from the Ebenen-Panel), without one (left out or `null`) „Attribute ändern“. A new
/// entry gets its ID from the Project Kernel. A change that would give the project a Validation
/// Error (e.g. deleting a Layer a wall is on) is `blocked`, nothing is written, and `message`
/// reads „Die Attribute wurden nicht geändert: …“. An error means there is no open project, the
/// kernel refuses the change as invalid („invalid change: …“: an unknown ID or key, a value of
/// the wrong kind), or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn change_cad_attributes(
    backend: State<'_, BackendThread>,
    edits: Vec<CadAttributeEdit>,
    step_name: Option<String>,
) -> Answer<Result<ChangeResult, ErrorMessage>> {
    // By hand: the step name picks one of two operations.
    Answer::queued(
        &backend,
        "change_cad_attributes",
        move |orchestrator| {
            match step_name {
                Some(step_name) => orchestrator.change_cad_attributes_named(&edits, &step_name),
                None => orchestrator.change_cad_attributes(&edits),
            }
            .map_err(ErrorMessage::from)
        },
        reply_of_result,
    )
}

/// The version of Formwerk, e.g. „0.1.0“: that of the app's crate, the only place that names
/// it.
#[tauri::command]
#[specta::specta]
pub fn app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// The newer version of Formwerk the newest release on GitHub offers (#529); `null` without
/// one. A debug build never asks, unless the test variable `FORMWERK_E2E_UPDATE_SOURCE` names
/// a source. An error means there is no connection, the update information is invalid or the
/// build never asks; the check at start says nothing about it.
#[tauri::command]
#[specta::specta]
pub async fn check_for_update<R: Runtime>(
    app: AppHandle<R>,
    overrides: State<'_, TestOverrides>,
) -> Result<Option<AvailableUpdate>, ErrorMessage> {
    // Async and without the backend thread: it needs nothing of the orchestrator, so it does
    // not stand behind a project that takes long to open (#614).
    let source = UpdateSource::of(Build::CURRENT, &overrides);
    updates::check_for_update(&app, &source)
        .await
        .map_err(ErrorMessage::from)
}

/// *Installieren und neu starten* (#530): loads the new version, checks its signature, installs
/// it and restarts Formwerk, so a success answers nothing the UI could still read. It waits
/// for what writes: every command sent before, an exchange with GitHub and an order to the AI.
/// An error means the installed version stays: the package is not signed by Formwerk, there is
/// no connection, one of those does not end, or the installing failed.
#[tauri::command]
#[specta::specta]
pub fn install_update(
    app: AppHandle,
    backend: State<'_, BackendThread>,
    overrides: State<'_, TestOverrides>,
) -> Answer<Result<(), ErrorMessage>> {
    // By hand: it begins in its turn in the queue and runs beside it. Not behind `OffTheLock`:
    // it waits for that itself.
    let source = UpdateSource::of(Build::CURRENT, &overrides);
    Answer::beside(
        &backend,
        move |_| {
            block_on(updates::install_update(&app, &source, |update, package| {
                // Under Windows this starts the installer and ends the process.
                update.install(package)
            }))?;
            app.request_restart();
            Ok(())
        },
        || {
            Err(ErrorMessage {
                message: "Das Installieren ist abgebrochen.".to_string(),
            })
        },
        reply_of_result,
    )
}

/// The geometry of the display meshes `keys` (Mesh Keys of `SceneMesh`) in the binary format of
/// [`FoundMeshes::to_bytes`](application_orchestrator::FoundMeshes::to_bytes) (#619); a key the
/// Mesh-Store does not hold any more is no error, the answer names it as missing.
///
/// By hand and not in [`all`]: tauri-specta has no type for raw bytes, so `BackendClient` writes
/// the method out and `TauriBackendClient.ts` reads the bytes. It is no job of the queue either:
/// the Mesh-Store is read at once, on a thread of the async runtime, also while a long command
/// runs. So it answers with [`Response`] instead of an [`Answer`], and its order among the other
/// commands does not matter, for the store holds the meshes of every state that was answered.
#[tauri::command(async)]
pub fn meshes(backend: State<'_, BackendThread>, keys: Vec<String>) -> Response {
    let store = backend.mesh_store();
    Response::new(profile_log::beside(
        "meshes",
        || store.meshes(&keys),
        |found| found.to_bytes(),
    ))
}

/// The invoke handler of the app: [`meshes`], and `others` for every other command.
pub fn with_meshes<R: Runtime>(
    others: impl Fn(Invoke<R>) -> bool + Send + Sync + 'static,
) -> impl Fn(Invoke<R>) -> bool + Send + Sync + 'static {
    let raw: fn(Invoke<R>) -> bool = tauri::generate_handler![meshes];
    move |invoke| {
        if invoke.message.command() == "meshes" {
            raw(invoke)
        } else {
            others(invoke)
        }
    }
}
