//! Commands of `BackendClient`: each one forwards to one operation of the
//! [`Orchestrator`] (or to the folder dialog) and returns its result, without logic of its
//! own, so everything worth testing lies at the orchestrator's seam (ADR 0001, Seam B).
//! The documentation of a command ends up in the TypeScript bindings.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::{
    CadAttributeEdit, CadAttributeList, ChangeResult, CornerMove, Criterion, ErrorMessage,
    ModelCommit, NewWall, ObjectParameter, Orchestrator, ParameterDefinition, ParameterSetting,
    ProjectSettings, ProjectState, RecentProject, WallAdjust, WallChain, WallSplit, WallTrim,
};
use tauri::{State, Window};

use crate::folder_dialog;

/// The recently used projects, the last opened first.
#[tauri::command]
#[specta::specta]
pub fn recent_projects(orchestrator: State<'_, Mutex<Orchestrator>>) -> Vec<RecentProject> {
    lock(&orchestrator).recent_projects()
}

/// Asks the user for a folder with the native dialog of the operating system, titled
/// `title`; `null` if the user cancelled the dialog.
#[tauri::command]
#[specta::specta]
pub async fn pick_folder(window: Window, title: String) -> Option<PathBuf> {
    // Async, so the dialog waits for the user outside the main thread.
    folder_dialog::pick_folder(&window, &title)
}

/// Creates a new project in the empty folder `folder`, named after the folder, and opens
/// it. A folder that is not empty stays as it is.
#[tauri::command]
#[specta::specta]
pub fn create_project(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    folder: PathBuf,
) -> Result<ProjectState, ErrorMessage> {
    lock(&orchestrator)
        .create_project(&folder)
        .map_err(ErrorMessage::from)
}

/// Opens the project in `folder`. A folder without `project.json` or `storeys.json` is no
/// Formwerk project and stays as it is; a folder that no longer exists leaves the recently
/// used projects.
#[tauri::command]
#[specta::specta]
pub fn open_project(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    folder: PathBuf,
) -> Result<ProjectState, ErrorMessage> {
    lock(&orchestrator)
        .open_project(&folder)
        .map_err(ErrorMessage::from)
}

/// Closes the open project, if there is one; it stays among the recently used projects.
#[tauri::command]
#[specta::specta]
pub fn close_project(orchestrator: State<'_, Mutex<Orchestrator>>) {
    lock(&orchestrator).close_project();
}

/// The state of the open project: name, Storeys, diagnostics, geometry hints and the scene
/// of each Storey. An error if no project is open.
#[tauri::command]
#[specta::specta]
pub fn project_state(
    orchestrator: State<'_, Mutex<Orchestrator>>,
) -> Result<ProjectState, ErrorMessage> {
    lock(&orchestrator)
        .project_state()
        .map_err(ErrorMessage::from)
}

/// Creates a straight wall with the parameters `wall.parameters` (e.g. the
/// Werkzeug-Voreinstellungen) in the open project („Wand anlegen“): the Project Kernel
/// applies and validates the change and writes it unless it is blocked; the result holds
/// the state of the project afterwards. A reference the project lacks falls back (Layer:
/// the first; Assembly: thickness 0.24 m without Building Material), and `notice` says so. A blocked wall is a result with the kernel's
/// message, not an error; an error means there is no open project or the project folder
/// could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn create_wall(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall: NewWall,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .create_wall(&wall)
        .map_err(ErrorMessage::from)
}

/// Moves the components `entity_ids` of the open project by `offset`, `[dx, dy]` in metres
/// in plan („Verschieben“, the Undo Step of that name): the Project Kernel adds it to the
/// axis of each wall, whose windows and doors move with it, validates the result and
/// writes it unless it is blocked; the result holds the state of the project afterwards.
/// A blocked move is a result with the kernel's message, not an error; an error means
/// there is no open project, the kernel cannot move what `entity_ids` names (none, an
/// unknown ID, a window or door without its wall, a component without an axis), or the
/// project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn move_objects(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
    offset: [f64; 2],
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .move_objects(&entity_ids, offset)
        .map_err(ErrorMessage::from)
}

/// „Ecke verschieben“ (Strecken): moves the end `cornerMove.corner` of a wall's axis to
/// `cornerMove.target`, `[x, y]` in metres in plan (the Undo Step „Ecke verschieben“). The
/// other end and the height stay, windows and doors keep their distance from the start of
/// the axis. The wall ends connected to the corner go along and stay connected, and at the
/// target it is connected to the wall ends `cornerMove.connections`. The Project Kernel
/// validates the result and writes it unless it is blocked (e.g. a wall of length zero, an
/// opening that no longer fits or a wall end to connect to that does not lie at the
/// target: „Die Ecke wurde nicht verschoben: …“); the result holds the state of the
/// project afterwards. An error means there is no open project, the ID names no wall, or
/// the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn move_corner(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    corner_move: CornerMove,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .move_corner(&corner_move)
        .map_err(ErrorMessage::from)
}

/// „Wand teilen“: splits the wall `wallSplit.wallId` at the new point `wallSplit.distance`
/// (metres from the start of its axis), which goes to `wallSplit.target`, `[x, y]` in metres
/// in plan (the Undo Step „Wand teilen“). The wall keeps its ID up to the target, a new wall
/// with its parameters runs from there to the old end; both are connected there and to the
/// wall ends `wallSplit.connections`, the connections of the old end go over to the new wall,
/// and windows and doors go into the half in which their centre lies. The Project Kernel
/// validates the result and writes it unless it is blocked (e.g. an opening that no longer
/// fits into its half: „Die Wand wurde nicht geteilt: …“); the result holds the state of the
/// project afterwards. An error means there is no open project, the ID names no wall, the
/// split point does not lie between the ends, the target lies on the line of the axis (no new
/// corner), or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn split_wall(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_split: WallSplit,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .split_wall(&wall_split)
        .map_err(ErrorMessage::from)
}

/// The parameter list of the Main Node of the tool `tool` (e.g. `wall`): per parameter its
/// key, label, group, kind, bounds and the condition under which its field applies, with
/// the CAD Attributes and Storeys of the open project as the options of the fields that
/// reference them. The settings dialog is built from it. An error without an open project
/// or for a tool without a list.
#[tauri::command]
#[specta::specta]
pub fn parameter_list(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    tool: String,
) -> Result<Vec<ParameterDefinition>, ErrorMessage> {
    lock(&orchestrator)
        .parameter_list(&tool)
        .map_err(ErrorMessage::from)
}

/// The values of the components `entity_ids` of the open project, per parameter: the value
/// they all have, or `varied` („verschieden“) where they differ. An error without an open
/// project, for an ID that is no 3D Object or a component without a parameter list.
#[tauri::command]
#[specta::specta]
pub fn object_parameters(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
) -> Result<Vec<ObjectParameter>, ErrorMessage> {
    lock(&orchestrator)
        .object_parameters(&entity_ids)
        .map_err(ErrorMessage::from)
}

/// „Einstellungen ändern“: gives the components `entity_ids` of the open project the values
/// of `settings` and nothing else, in one change, the Undo Step „Einstellungen ändern“. A new
/// Reference Side keeps the body where it is; a thickness or an Assembly replaces the other.
/// A change the Project Kernel blocks (e.g. a thickness of zero) is a result with its message
/// („Die Einstellungen wurden nicht geändert: …“), not an error; an error means there is no
/// open project, the kernel refuses the change as invalid (no ID, an unknown one, an unknown
/// key, a value of the wrong kind, a field whose condition does not hold), or the project
/// folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn change_object_parameters(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
    settings: Vec<ParameterSetting>,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .change_object_parameters(&entity_ids, &settings)
        .map_err(ErrorMessage::from)
}

/// The Project Settings of the open project for the dialog „Projekt-Einstellungen“: the
/// parameter list (project name, project info, units, reference elevation) with the value
/// of each parameter. An error without an open project.
#[tauri::command]
#[specta::specta]
pub fn project_settings(
    orchestrator: State<'_, Mutex<Orchestrator>>,
) -> Result<ProjectSettings, ErrorMessage> {
    lock(&orchestrator)
        .project_settings()
        .map_err(ErrorMessage::from)
}

/// „Projekt-Einstellungen ändern“: gives `project.json` of the open project the values of
/// `settings` and nothing else, in one change, the Undo Step „Projekt-Einstellungen ändern“.
/// No component changes, whatever the units. A change the Project Kernel blocks (e.g. 9
/// decimals) is a result with its message („Die Projekt-Einstellungen wurden nicht geändert:
/// …“), not an error; an error means there is no open project, the kernel refuses the change
/// as invalid (an unknown key, a value of the wrong kind, an empty project name), or the
/// project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn change_project_settings(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    settings: Vec<ParameterSetting>,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .change_project_settings(&settings)
        .map_err(ErrorMessage::from)
}

/// The Werkzeug-Voreinstellungen of the tool `tool` (e.g. `wall`), per user in the
/// user-local folder: a value for each parameter of its Main Node's list, as saved, else the
/// standard value. A reference the open project lacks is given as saved; „Wand anlegen“
/// replaces it. An error without an open project or for a tool without a list.
#[tauri::command]
#[specta::specta]
pub fn tool_presets(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    tool: String,
) -> Result<Vec<ParameterSetting>, ErrorMessage> {
    lock(&orchestrator)
        .tool_presets(&tool)
        .map_err(ErrorMessage::from)
}

/// Whether presets of the tool `tool` are saved in the user-local folder, e.g. by an earlier
/// session; without, `tool_presets` gives the standard values. An error for a tool without a
/// list.
#[tauri::command]
#[specta::specta]
pub fn has_saved_tool_presets(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    tool: String,
) -> Result<bool, ErrorMessage> {
    lock(&orchestrator)
        .has_saved_tool_presets(&tool)
        .map_err(ErrorMessage::from)
}

/// Saves `settings` as the Werkzeug-Voreinstellungen of the tool `tool`; the other values
/// stay. No change to the project and no Undo Step. An error for a tool without a list, an
/// unknown key or a value of the wrong kind („invalid change: …“), or if the file in the
/// user-local folder could not be written.
#[tauri::command]
#[specta::specta]
pub fn save_tool_presets(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    tool: String,
    settings: Vec<ParameterSetting>,
) -> Result<(), ErrorMessage> {
    lock(&orchestrator)
        .save_tool_presets(&tool, &settings)
        .map_err(ErrorMessage::from)
}

/// The CAD Attributes of the open project for the attribute editors, one list per kind
/// (Layer, Pen Set, Hatch Pattern, Surface, Building Material, Assembly): the parameter list
/// of an entry, the values a new entry starts with, and each entry with its values and how
/// many components and other entries use it. An error without an open project.
#[tauri::command]
#[specta::specta]
pub fn cad_attributes(
    orchestrator: State<'_, Mutex<Orchestrator>>,
) -> Result<Vec<CadAttributeList>, ErrorMessage> {
    lock(&orchestrator)
        .cad_attributes()
        .map_err(ErrorMessage::from)
}

/// „Attribute ändern“: creates, changes and deletes entries of the CAD Attributes of the
/// open project as `edits` say, all in one change, the Undo Step `step_name` (#174, e.g.
/// „Layer ändern“ from the Ebenen-Panel), without one „Attribute ändern“. A new entry gets
/// its ID from the Project Kernel. A change the kernel blocks (e.g. deleting a Layer a wall
/// is on) is a result with its message („Die Attribute wurden nicht geändert: …“), not an
/// error; an error means there is no open project, the kernel refuses the change as invalid
/// (an unknown ID or key, a value of the wrong kind), or the project folder could not be
/// read or written.
#[tauri::command]
#[specta::specta]
pub fn change_cad_attributes(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    edits: Vec<CadAttributeEdit>,
    step_name: Option<String>,
) -> Result<ChangeResult, ErrorMessage> {
    let mut orchestrator = lock(&orchestrator);
    match step_name {
        Some(step_name) => orchestrator.change_cad_attributes_named(&edits, &step_name),
        None => orchestrator.change_cad_attributes(&edits),
    }
    .map_err(ErrorMessage::from)
}

/// Rückgängig: takes back the latest change of the open project, its Undo Step (named in
/// `ProjectState.undo`), through the Project Kernel, which restores the files the change
/// changed and validates the result like every change. A blocked Rückgängig keeps its step
/// and is a result with the kernel's message; a file changed outside Formwerk blocks it as
/// well, the message names the file, and Rückgängig and Wiederholen are empty afterwards.
/// Without a step, an error.
#[tauri::command]
#[specta::specta]
pub fn undo(orchestrator: State<'_, Mutex<Orchestrator>>) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator).undo().map_err(ErrorMessage::from)
}

/// Wiederholen: applies the latest Undo Step taken back again (named in
/// `ProjectState.redo`), like `undo` the other way round. Every new change empties
/// Wiederholen. Without a step, an error.
#[tauri::command]
#[specta::specta]
pub fn redo(orchestrator: State<'_, Mutex<Orchestrator>>) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator).redo().map_err(ErrorMessage::from)
}

/// Löschen: deletes the 3D Objects with the given IDs from the open project in one change,
/// together with everything that sits in them through `hostRef` (windows and doors in a
/// wall). The Project Kernel validates it and writes it unless it is blocked; the result
/// holds the state of the project afterwards, and an accepted deletion is the Undo Step
/// „Löschen“. A blocked deletion is a result with the kernel's message; no ID, an unknown
/// one or one that is no 3D Object is an error, and nothing is written.
#[tauri::command]
#[specta::specta]
pub fn delete_objects(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .delete_objects(&entity_ids)
        .map_err(ErrorMessage::from)
}

/// „Schnittpunkt“: lengthens or shortens the two walls `wall_ids` of the open project up
/// to the intersection of their axes, each at its nearer end, and connects them there, in
/// one change, the Undo Step „Schnittpunkt“. The Project Kernel validates
/// it: a wall without length or an opening that no longer fits is `blocked`. Not exactly
/// two walls, an ID that is no wall and parallel axes are an error, and nothing is written.
#[tauri::command]
#[specta::specta]
pub fn join_corners(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_ids: Vec<String>,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .join_corners(&wall_ids)
        .map_err(ErrorMessage::from)
}

/// Makes a Model Commit of the open project with the user's `message`: it records
/// everything in the project folder that `.gitignore` does not exclude, with the author
/// from the Git configuration. Nothing is committed if the message is empty, the project
/// has Validation Errors, nothing changed since the last Model Commit („Keine Änderungen“)
/// or the author is missing; the message says which.
#[tauri::command]
#[specta::specta]
pub fn model_commit(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    message: String,
) -> Result<ModelCommit, ErrorMessage> {
    lock(&orchestrator)
        .model_commit(&message)
        .map_err(ErrorMessage::from)
}

/// „Geschosse ändern“: gives the open project the Storeys `storeys`, its complete new
/// list. An entry without ID is a new Storey and gets its ID from the Project Kernel, a
/// Storey missing from the list is deleted, and the walls of a Storey with a new elevation
/// move with it. The kernel validates the change and writes it unless it is blocked, e.g.
/// for a deleted Storey that a wall still stands on; the result holds the state of the
/// project afterwards. An error means there is no open project, an ID names no Storey, or
/// the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn change_storeys(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    storeys: Vec<application_orchestrator::StoreyEntry>,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .change_storeys(&storeys)
        .map_err(ErrorMessage::from)
}

/// „Bezugsseite umschalten“: gives each of the walls `wall_ids` the next Reference Side
/// (`left`, `center`, `right`, then `left` again) in one change; the body of each wall stays
/// where it is, its axis jumps to the new reference line. The Project Kernel validates the
/// change and writes it unless it is blocked; the result holds the state of the project
/// afterwards, and an accepted change is the Undo Step „Bezugsseite ändern“. An error means
/// there is no open project, no ID or one that names no wall, or the project folder could
/// not be read or written.
#[tauri::command]
#[specta::specta]
pub fn switch_reference_sides(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_ids: Vec<String>,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .switch_reference_sides(&wall_ids)
        .map_err(ErrorMessage::from)
}

/// „Versetzen“: the wall `wall_id` of the open project goes `distance` metres across its
/// axis, positive to its left seen from its start to its end, in parallel or, on an arc,
/// concentrically. Straight neighbours at its corners follow to the new intersection and
/// stay connected; T joints whose end leaves the reference line dissolve. An accepted
/// change is the Undo Step „Versetzen“; a distance of 0 changes nothing and is none. An
/// error means there is no open project, the ID names no wall, the distance is not finite
/// or an arc would be offset onto its centre.
#[tauri::command]
#[specta::specta]
pub fn offset_wall(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_id: String,
    distance: f64,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .offset_wall(&wall_id, distance)
        .map_err(ErrorMessage::from)
}

/// „Auf Geschoss verschieben“ (`copy` false) of the components `entity_ids` to the one
/// Storey in `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each Storey in
/// `storeys`: the plan and the offset from the Base Storey stay, z follows the new
/// elevation, a Top Storey goes along by as many Storeys, and windows and doors go with
/// their wall. Moving dissolves the connections to walls that stay behind; copies get new
/// IDs and are connected among themselves as their originals are. The Project Kernel
/// validates the change and writes it unless it is blocked; the result holds the state of
/// the project afterwards, and an accepted change is the Undo Step of that name (none for
/// moving to the own Storey). An error means there is no open project, the kernel cannot
/// take what `entity_ids` and `storeys` name (e.g. a Top Storey without a Storey to go to),
/// or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn move_to_storeys(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
    storeys: Vec<String>,
    copy: bool,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .move_to_storeys(&entity_ids, &storeys, copy)
        .map_err(ErrorMessage::from)
}

/// „Spritze“: gives the wall `entity_id` of the open project the Werkzeug-Voreinstellungen of
/// the wall, without its axis, arc and Storeys; the Undo Step „Spritze“. A change the kernel
/// blocks is a result with the status `blocked` („Die Voreinstellung wurde nicht übertragen:
/// …“); an error means there is no open project, the ID names no wall, or the project folder
/// could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn spray_tool_presets(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_id: String,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .spray_tool_presets(&entity_id)
        .map_err(ErrorMessage::from)
}

/// „Nach Kriterien auswählen“: the IDs of the components of the open project that all of
/// `criteria` hit (`{field, operator, value}`, as in `cad/criteria.json`), in the order of
/// the project, none hitting every component; with `storey`, only those whose Base Storey it
/// is. It changes nothing, is no Undo Step and writes no Provenance Log entry. An error
/// without an open project, or for invalid criteria with the Project Kernel's reason
/// („invalid criteria: criterion 2: …“).
#[tauri::command]
#[specta::specta]
pub fn select_by_criteria(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    criteria: Vec<Criterion>,
    storey: Option<String>,
) -> Result<Vec<String>, ErrorMessage> {
    lock(&orchestrator)
        .select_by_criteria(&criteria, storey.as_deref())
        .map_err(ErrorMessage::from)
}

/// „Transformieren“ of the components `transform.entityIds`, e.g. „Drehen“: turns their
/// axes about `transformation.centre` by `transformation.angle` degrees counter-clockwise in
/// plan (the Undo Step „Drehen“); the arc angle stays, Subblocks go along, and connections
/// to walls not turned dissolve. A rotation by 0° changes nothing and is no Undo Step. With
/// `copies` ≥ 1 the components stay and that many copies are made, the Undo Step
/// „Kopieren“. The Project Kernel validates the result and writes it unless it is blocked
/// („Die Bauteile wurden nicht gedreht: …“); the result holds the state of the project
/// afterwards. An error means there is no open project, an ID names no component with an
/// axis, more than one mirrored copy is asked for, or the project folder could not be read
/// or written.
#[tauri::command]
#[specta::specta]
pub fn transform_objects(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    transform: application_orchestrator::ObjectTransform,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .transform_objects(&transform)
        .map_err(ErrorMessage::from)
}

/// „Wände anlegen“: creates the straight walls `walls` (at least one) of a Polywand or
/// Rechteck in one change, each like `create_wall`, connected end to start as `chain` says
/// (`open`, `closed` with the last to the first, or `unchained`) and as each wall names.
/// The Project Kernel validates them and writes them unless they are blocked; the result
/// holds the state of the project afterwards, and accepted walls are the one Undo Step
/// „Wände anlegen“. An error means there is no open project, no wall, a closed chain of
/// fewer than three walls, or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn create_walls(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    walls: Vec<NewWall>,
    chain: WallChain,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .create_walls(&walls, chain)
        .map_err(ErrorMessage::from)
}

/// „Stutzen“: cuts off the part of the straight wall `wallTrim.wallId` around the clicked
/// point `wallTrim.point`, `[x, y]` in metres in plan, between the nearest crossings of its
/// reference line with those of other walls of its Storey, or from the nearest crossing up to
/// its end (the Undo Step „Stutzen“). A middle piece leaves two walls; a new end strictly
/// between the ends of the crossing wall is connected to it as a T. The Project Kernel
/// validates the result and writes it unless it is blocked (a window or door in the part cut
/// off: „Die Wand wurde nicht gestutzt: …“). An error means there is no open project, the ID
/// names no straight wall, the point does not lie between its ends, no other wall crosses
/// it, or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn trim_wall(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_trim: WallTrim,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .trim_wall(&wall_trim)
        .map_err(ErrorMessage::from)
}

/// „Teilen“: splits each of the walls `entityIds` that the infinite line through the two
/// points `line` (`[[x, y], [x, y]]` in metres in plan) crosses, at each crossing of its
/// reference line strictly between its ends; an arc wall where the line crosses its arc, each
/// part with its share of the arc angle (the Undo Step „Teilen“). Each wall keeps its ID up
/// to its first cut, each further part is a new wall; the parts are connected, the
/// connections of the old end go over to the last part, and windows and doors go into the
/// part in which their centre lies. The Project Kernel validates the result and writes it
/// unless it is blocked („Die Bauteile wurden nicht geteilt: …“); the result holds the state
/// of the project afterwards and a Change Entry per wall. An error means there is no open
/// project, no ID or one that names no wall, a line of two same points, a line that crosses
/// none of the walls, or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn split_objects(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    entity_ids: Vec<String>,
    line: [[f64; 2]; 2],
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .split_objects(&entity_ids, line)
        .map_err(ErrorMessage::from)
}

/// „Kante krümmen“: bends the wall `wallCurve.wallId` so that it runs on the arc through the
/// ends of its axis and `wallCurve.through`, `[x, y]` in metres in plan (the Undo Step „Kante
/// krümmen“); a point on the chord makes it straight. The ends and their connections stay; a
/// T joint on its body whose end leaves the reference line dissolves. The Project Kernel
/// validates the result and writes it unless it is blocked (e.g. an opening that no longer
/// fits: „Die Kante wurde nicht gekrümmt: …“); the result holds the state of the project
/// afterwards. An error means there is no open project, the ID names no wall, the point lies
/// on the line of the axis outside the wall, or the project folder could not be read or
/// written.
#[tauri::command]
#[specta::specta]
pub fn curve_wall(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_curve: application_orchestrator::WallCurve,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .curve_wall(&wall_curve)
        .map_err(ErrorMessage::from)
}

/// „Anpassen“: lengthens or shortens each of the straight walls `wallAdjust.wallIds` at its
/// end nearer to the straight wall `wallAdjust.targetWall`, up to the line through its
/// reference line, and connects that end to it as a T strictly between its ends or as a
/// corner on one of its ends (the Undo Step „Anpassen“). Walls parallel to the target stay
/// as they are; the notice of the result names them. The Project Kernel validates the result
/// and writes it unless it is blocked („Die Wände wurden nicht angepasst: …“). An error means
/// there is no open project, there are no walls, the target is among them, an ID names no
/// wall, a wall is an arc wall, or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn adjust_walls(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    wall_adjust: WallAdjust,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .adjust_walls(&wall_adjust)
        .map_err(ErrorMessage::from)
}

/// „Multiplizieren“: a row of `transform.copies` copies of the components
/// `transform.entityIds` in one change, copy `i` with `transform.transformation` applied `i`
/// times (the step of the row, which the UI works out from Abstand, Verteilen or Füllen),
/// each with a new ID and connected among the copies of its round like the originals. The
/// Project Kernel validates the row and writes it unless it is blocked („Die Bauteile wurden
/// nicht multipliziert: …“); accepted, it is the one Undo Step „Multiplizieren“ with a
/// Change Entry „created“ per copy. An error means there is no open project, no copies are
/// asked for, an ID names no component with an axis, more than one mirrored copy is asked
/// for, or the project folder could not be read or written.
#[tauri::command]
#[specta::specta]
pub fn multiply_objects(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    transform: application_orchestrator::ObjectTransform,
) -> Result<ChangeResult, ErrorMessage> {
    lock(&orchestrator)
        .multiply_objects(&transform)
        .map_err(ErrorMessage::from)
}

/// Draws the floor plan of the Storey `storey_id` with the Pen Set `pen_set_id`, with
/// `null` with the first one again (#185): the state of the project with the scene of that
/// Storey holding the pens of that Pen Set. Only for the session: nothing is written, there
/// is no Undo Step and no wall goes to the engine. An error if no project is open.
#[tauri::command]
#[specta::specta]
pub fn choose_plan_pen_set(
    orchestrator: State<'_, Mutex<Orchestrator>>,
    storey_id: String,
    pen_set_id: Option<String>,
) -> Result<ProjectState, ErrorMessage> {
    lock(&orchestrator)
        .choose_plan_pen_set(&storey_id, pen_set_id.as_deref())
        .map_err(ErrorMessage::from)
}

/// The orchestrator for one command. A command that panicked while holding it leaves its
/// state as it was at the panic; the next command still gets it.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
