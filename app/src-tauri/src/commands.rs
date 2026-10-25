//! Commands of `BackendClient`: each one forwards to one operation of the
//! [`Orchestrator`] (or to the folder dialog) and returns its result, without logic of its
//! own, so everything worth testing lies at the orchestrator's seam (ADR 0001, Seam B).
//! The documentation of a command ends up in the TypeScript bindings.
//!
//! Most commands only lock the orchestrator, call one of its operations and turn its error
//! into an [`ErrorMessage`]; they come from the macro `backend_commands!`, one line each.
//! The few with logic of their own are written by hand: here [`pick_folder`] and
//! [`change_cad_attributes`], the orders to the AI and *Prüfen* in [`crate::ai_commands`].
//! [`all`] lists every command, in the order of the bindings.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use application_orchestrator::ai::{
    AiAccount, AiChatRecord, AiDecision, AiLockAnswer, AiOpenSet, AiPriceList, AiProviderInfo,
    AiUsage,
};
use application_orchestrator::{
    AiAccess, CadAttributeEdit, CadAttributeList, ChangeResult, ComponentEntry, CornerMove,
    Criterion, ErrorMessage, ModelCommit, NewWall, ObjectParameter, ObjectTransform, Orchestrator,
    ParameterDefinition, ParameterSetting, ProjectSettings, ProjectState, RecentProject,
    StoreyEntry, WallAdjust, WallChain, WallCurve, WallSplit, WallTrim,
};
use tauri::{State, Window};

use crate::{ai_commands, folder_dialog};

/// Defines the commands of `BackendClient` that only forward to the orchestrator, and
/// [`all`], the list of every command for tauri-specta. One entry per command, its doc
/// comment first (it goes into the bindings):
///
/// - `fn name(argument: Type, …) -> Answer => operation(input, …);` is the command `name`
///   with the arguments of the UI: it locks the orchestrator and answers with
///   `operation(input, …)` of it, where an input may use the arguments (`&argument`,
///   `argument.as_deref()`). With the answer `Result<T, ErrorMessage>` the error of the
///   operation becomes the [`ErrorMessage`]; without an answer the command answers nothing.
/// - `use path;` puts a command written by hand into the list.
///
/// The order of the entries is the order of the commands in the bindings. Each entry is
/// expanded on its own by `backend_command!`, so the list may grow without reaching the
/// recursion limit of the compiler.
macro_rules! backend_commands {
    ($(
        $(use $($segment:ident)::+)?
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

        /// Every command of `BackendClient`, for the app and for the bindings.
        pub fn all() -> tauri_specta::Commands<tauri::Wry> {
            tauri_specta::collect_commands![$($($($segment)::+)? $($name)?),*]
        }
    };
}

/// One command of `backend_commands!`: with the answer `Result` the error of the operation
/// becomes the error of the answer.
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
            orchestrator: State<'_, Mutex<Orchestrator>>,
            $($argument: $type),*
        ) -> Result<$answer, $error> {
            lock(&orchestrator)
                .$operation($($input),*)
                .map_err(<$error>::from)
        }
    };
    (
        $(#[$($doc:tt)*])*
        fn $name:ident($($argument:ident: $type:ty),*) $(-> $answer:ty)?
            => $operation:ident($($input:expr),*)
    ) => {
        $(#[$($doc)*])*
        #[tauri::command]
        #[specta::specta]
        pub fn $name(
            orchestrator: State<'_, Mutex<Orchestrator>>,
            $($argument: $type),*
        ) $(-> $answer)? {
            lock(&orchestrator).$operation($($input),*)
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
    /// of each Storey. An error if no project is open.
    fn project_state() -> Result<ProjectState, ErrorMessage> => project_state();

    /// Creates a straight wall with the parameters `wall.parameters` (e.g. the
    /// Werkzeug-Voreinstellungen) in the open project („Wand anlegen“): the Project Kernel
    /// applies and validates the change and writes it unless it is blocked; the result holds
    /// the state of the project afterwards. A reference the project lacks falls back (Layer:
    /// the first; Assembly: thickness 0.24 m without Building Material), and `notice` says so. A blocked wall is a result with the kernel's
    /// message, not an error; an error means there is no open project or the project folder
    /// could not be read or written.
    fn create_wall(wall: NewWall) -> Result<ChangeResult, ErrorMessage> => create_wall(&wall);

    /// Moves the components `entity_ids` of the open project by `offset`, `[dx, dy]` in metres
    /// in plan („Verschieben“, the Undo Step of that name): the Project Kernel adds it to the
    /// axis of each wall, whose windows and doors move with it, validates the result and
    /// writes it unless it is blocked; the result holds the state of the project afterwards.
    /// A blocked move is a result with the kernel's message, not an error; an error means
    /// there is no open project, the kernel cannot move what `entity_ids` names (none, an
    /// unknown ID, a window or door without its wall, a component without an axis), or the
    /// project folder could not be read or written.
    fn move_objects(entity_ids: Vec<String>, offset: [f64; 2]) -> Result<ChangeResult, ErrorMessage>
        => move_objects(&entity_ids, offset);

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
    fn move_corner(corner_move: CornerMove) -> Result<ChangeResult, ErrorMessage>
        => move_corner(&corner_move);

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
    fn split_wall(wall_split: WallSplit) -> Result<ChangeResult, ErrorMessage>
        => split_wall(&wall_split);

    /// The parameter list of the Main Node of the tool `tool` (e.g. `wall`): per parameter its
    /// key, label, group, kind, bounds and the condition under which its field applies, with
    /// the CAD Attributes and Storeys of the open project as the options of the fields that
    /// reference them. The settings dialog is built from it. An error without an open project
    /// or for a tool without a list.
    fn parameter_list(tool: String) -> Result<Vec<ParameterDefinition>, ErrorMessage>
        => parameter_list(&tool);

    /// The values of the components `entity_ids` of the open project, per parameter: the value
    /// they all have, or `varied` („verschieden“) where they differ. An error without an open
    /// project, for an ID that is no 3D Object or a component without a parameter list.
    fn object_parameters(entity_ids: Vec<String>) -> Result<Vec<ObjectParameter>, ErrorMessage>
        => object_parameters(&entity_ids);

    /// „Einstellungen ändern“: gives the components `entity_ids` of the open project the values
    /// of `settings` and nothing else, in one change, the Undo Step „Einstellungen ändern“. A new
    /// Reference Side keeps the body where it is; a thickness or an Assembly replaces the other.
    /// A change the Project Kernel blocks (e.g. a thickness of zero) is a result with its message
    /// („Die Einstellungen wurden nicht geändert: …“), not an error; an error means there is no
    /// open project, the kernel refuses the change as invalid (no ID, an unknown one, an unknown
    /// key, a value of the wrong kind, a field whose condition does not hold), or the project
    /// folder could not be read or written.
    fn change_object_parameters(entity_ids: Vec<String>, settings: Vec<ParameterSetting>)
        -> Result<ChangeResult, ErrorMessage> => change_object_parameters(&entity_ids, &settings);

    /// The Project Settings of the open project for the dialog „Projekt-Einstellungen“: the
    /// parameter list (project name, project info, units, reference elevation) with the value
    /// of each parameter. An error without an open project.
    fn project_settings() -> Result<ProjectSettings, ErrorMessage> => project_settings();

    /// „Projekt-Einstellungen ändern“: gives `project.json` of the open project the values of
    /// `settings` and nothing else, in one change, the Undo Step „Projekt-Einstellungen ändern“.
    /// No component changes, whatever the units. A change the Project Kernel blocks (e.g. 9
    /// decimals) is a result with its message („Die Projekt-Einstellungen wurden nicht geändert:
    /// …“), not an error; an error means there is no open project, the kernel refuses the change
    /// as invalid (an unknown key, a value of the wrong kind, an empty project name), or the
    /// project folder could not be read or written.
    fn change_project_settings(settings: Vec<ParameterSetting>)
        -> Result<ChangeResult, ErrorMessage> => change_project_settings(&settings);

    /// The Werkzeug-Voreinstellungen of the tool `tool` (e.g. `wall`), per user in the
    /// user-local folder: a value for each parameter of its Main Node's list, as saved, else the
    /// standard value. A reference the open project lacks is given as saved; „Wand anlegen“
    /// replaces it. An error without an open project or for a tool without a list.
    fn tool_presets(tool: String) -> Result<Vec<ParameterSetting>, ErrorMessage>
        => tool_presets(&tool);

    /// Saves `settings` as the Werkzeug-Voreinstellungen of the tool `tool`; the other values
    /// stay. No change to the project and no Undo Step. An error for a tool without a list, an
    /// unknown key or a value of the wrong kind („invalid change: …“), or if the file in the
    /// user-local folder could not be written.
    fn save_tool_presets(tool: String, settings: Vec<ParameterSetting>) -> Result<(), ErrorMessage>
        => save_tool_presets(&tool, &settings);

    /// The CAD Attributes of the open project for the attribute editors, one list per kind
    /// (Layer, Pen Set, Hatch Pattern, Surface, Building Material, Assembly): the parameter list
    /// of an entry, the values a new entry starts with, and each entry with its values and how
    /// many components and other entries use it. An error without an open project.
    fn cad_attributes() -> Result<Vec<CadAttributeList>, ErrorMessage> => cad_attributes();

    use change_cad_attributes;

    /// Rückgängig: takes back the latest change of the open project, its Undo Step (named in
    /// `ProjectState.undo`), through the Project Kernel, which restores the files the change
    /// changed and validates the result like every change. A blocked Rückgängig keeps its step
    /// and is a result with the kernel's message; a file changed outside Formwerk blocks it as
    /// well, the message names the file, and Rückgängig and Wiederholen are empty afterwards.
    /// Without a step, an error.
    fn undo() -> Result<ChangeResult, ErrorMessage> => undo();

    /// Wiederholen: applies the latest Undo Step taken back again (named in
    /// `ProjectState.redo`), like `undo` the other way round. Every new change empties
    /// Wiederholen. Without a step, an error.
    fn redo() -> Result<ChangeResult, ErrorMessage> => redo();

    /// Löschen: deletes the 3D Objects with the given IDs from the open project in one change,
    /// together with everything that sits in them through `hostRef` (windows and doors in a
    /// wall). The Project Kernel validates it and writes it unless it is blocked; the result
    /// holds the state of the project afterwards, and an accepted deletion is the Undo Step
    /// „Löschen“. A blocked deletion is a result with the kernel's message; no ID, an unknown
    /// one or one that is no 3D Object is an error, and nothing is written.
    fn delete_objects(entity_ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => delete_objects(&entity_ids);

    /// „Schnittpunkt“: lengthens or shortens the two walls `wall_ids` of the open project up
    /// to the intersection of their axes, each at its nearer end, and connects them there, in
    /// one change, the Undo Step „Schnittpunkt“. The Project Kernel validates
    /// it: a wall without length or an opening that no longer fits is `blocked`. Not exactly
    /// two walls, an ID that is no wall and parallel axes are an error, and nothing is written.
    fn join_corners(wall_ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => join_corners(&wall_ids);

    /// Makes a Model Commit of the open project with the user's `message`: it records
    /// everything in the project folder that `.gitignore` does not exclude, with the author
    /// from the Git configuration. Nothing is committed if the message is empty, the project
    /// has Validation Errors, nothing changed since the last Model Commit („Keine Änderungen“)
    /// or the author is missing; the message says which.
    fn model_commit(message: String) -> Result<ModelCommit, ErrorMessage> => model_commit(&message);

    /// „Geschosse ändern“: gives the open project the Storeys `storeys`, its complete new
    /// list. An entry without ID is a new Storey and gets its ID from the Project Kernel, a
    /// Storey missing from the list is deleted, and the walls of a Storey with a new elevation
    /// move with it. The kernel validates the change and writes it unless it is blocked, e.g.
    /// for a deleted Storey that a wall still stands on; the result holds the state of the
    /// project afterwards. An error means there is no open project, an ID names no Storey, or
    /// the project folder could not be read or written.
    fn change_storeys(storeys: Vec<StoreyEntry>) -> Result<ChangeResult, ErrorMessage>
        => change_storeys(&storeys);

    /// „Bezugsseite umschalten“: gives each of the walls `wall_ids` the next Reference Side
    /// (`left`, `center`, `right`, then `left` again) in one change; the body of each wall stays
    /// where it is, its axis jumps to the new reference line. The Project Kernel validates the
    /// change and writes it unless it is blocked; the result holds the state of the project
    /// afterwards, and an accepted change is the Undo Step „Bezugsseite ändern“. An error means
    /// there is no open project, no ID or one that names no wall, or the project folder could
    /// not be read or written.
    fn switch_reference_sides(wall_ids: Vec<String>) -> Result<ChangeResult, ErrorMessage>
        => switch_reference_sides(&wall_ids);

    /// „Versetzen“: the wall `wall_id` of the open project goes `distance` metres across its
    /// axis, positive to its left seen from its start to its end, in parallel or, on an arc,
    /// concentrically. Straight neighbours at its corners follow to the new intersection and
    /// stay connected; T joints whose end leaves the reference line dissolve. An accepted
    /// change is the Undo Step „Versetzen“; a distance of 0 changes nothing and is none. An
    /// error means there is no open project, the ID names no wall, the distance is not finite
    /// or an arc would be offset onto its centre.
    fn offset_wall(wall_id: String, distance: f64) -> Result<ChangeResult, ErrorMessage>
        => offset_wall(&wall_id, distance);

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
    fn move_to_storeys(entity_ids: Vec<String>, storeys: Vec<String>, copy: bool)
        -> Result<ChangeResult, ErrorMessage> => move_to_storeys(&entity_ids, &storeys, copy);

    /// „Spritze“: gives the wall `entity_id` of the open project the Werkzeug-Voreinstellungen of
    /// the wall, without its axis, arc and Storeys; the Undo Step „Spritze“. A change the kernel
    /// blocks is a result with the status `blocked` („Die Voreinstellung wurde nicht übertragen:
    /// …“); an error means there is no open project, the ID names no wall, or the project folder
    /// could not be read or written.
    fn spray_tool_presets(entity_id: String) -> Result<ChangeResult, ErrorMessage>
        => spray_tool_presets(&entity_id);

    /// „Nach Kriterien auswählen“: the IDs of the components of the open project that all of
    /// `criteria` hit (`{field, operator, value}`, as in `cad/criteria.json`), in the order of
    /// the project, none hitting every component; with `storey`, only those whose Base Storey it
    /// is. It changes nothing, is no Undo Step and writes no Provenance Log entry. An error
    /// without an open project, or for invalid criteria with the Project Kernel's reason
    /// („invalid criteria: criterion 2: …“).
    fn select_by_criteria(criteria: Vec<Criterion>, storey: Option<String>)
        -> Result<Vec<String>, ErrorMessage> => select_by_criteria(&criteria, storey.as_deref());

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
    fn transform_objects(transform: ObjectTransform) -> Result<ChangeResult, ErrorMessage>
        => transform_objects(&transform);

    /// „Wände anlegen“: creates the straight walls `walls` (at least one) of a Polywand or
    /// Rechteck in one change, each like `create_wall`, connected end to start as `chain` says
    /// (`open`, `closed` with the last to the first, or `unchained`) and as each wall names.
    /// The Project Kernel validates them and writes them unless they are blocked; the result
    /// holds the state of the project afterwards, and accepted walls are the one Undo Step
    /// „Wände anlegen“. An error means there is no open project, no wall, a closed chain of
    /// fewer than three walls, or the project folder could not be read or written.
    fn create_walls(walls: Vec<NewWall>, chain: WallChain) -> Result<ChangeResult, ErrorMessage>
        => create_walls(&walls, chain);

    /// „Stutzen“: cuts off the part of the straight wall `wallTrim.wallId` around the clicked
    /// point `wallTrim.point`, `[x, y]` in metres in plan, between the nearest crossings of its
    /// reference line with those of other walls of its Storey, or from the nearest crossing up to
    /// its end (the Undo Step „Stutzen“). A middle piece leaves two walls; a new end strictly
    /// between the ends of the crossing wall is connected to it as a T. The Project Kernel
    /// validates the result and writes it unless it is blocked (a window or door in the part cut
    /// off: „Die Wand wurde nicht gestutzt: …“). An error means there is no open project, the ID
    /// names no straight wall, the point does not lie between its ends, no other wall crosses
    /// it, or the project folder could not be read or written.
    fn trim_wall(wall_trim: WallTrim) -> Result<ChangeResult, ErrorMessage>
        => trim_wall(&wall_trim);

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
    fn split_objects(entity_ids: Vec<String>, line: [[f64; 2]; 2])
        -> Result<ChangeResult, ErrorMessage> => split_objects(&entity_ids, line);

    /// „Kante krümmen“: bends the wall `wallCurve.wallId` so that it runs on the arc through the
    /// ends of its axis and `wallCurve.through`, `[x, y]` in metres in plan (the Undo Step „Kante
    /// krümmen“); a point on the chord makes it straight. The ends and their connections stay; a
    /// T joint on its body whose end leaves the reference line dissolves. The Project Kernel
    /// validates the result and writes it unless it is blocked (e.g. an opening that no longer
    /// fits: „Die Kante wurde nicht gekrümmt: …“); the result holds the state of the project
    /// afterwards. An error means there is no open project, the ID names no wall, the point lies
    /// on the line of the axis outside the wall, or the project folder could not be read or
    /// written.
    fn curve_wall(wall_curve: WallCurve) -> Result<ChangeResult, ErrorMessage>
        => curve_wall(&wall_curve);

    /// „Anpassen“: lengthens or shortens each of the straight walls `wallAdjust.wallIds` at its
    /// end nearer to the straight wall `wallAdjust.targetWall`, up to the line through its
    /// reference line, and connects that end to it as a T strictly between its ends or as a
    /// corner on one of its ends (the Undo Step „Anpassen“). Walls parallel to the target stay
    /// as they are; the notice of the result names them. The Project Kernel validates the result
    /// and writes it unless it is blocked („Die Wände wurden nicht angepasst: …“). An error means
    /// there is no open project, there are no walls, the target is among them, an ID names no
    /// wall, a wall is an arc wall, or the project folder could not be read or written.
    fn adjust_walls(wall_adjust: WallAdjust) -> Result<ChangeResult, ErrorMessage>
        => adjust_walls(&wall_adjust);

    /// „Multiplizieren“: a row of `transform.copies` copies of the components
    /// `transform.entityIds` in one change, copy `i` with `transform.transformation` applied `i`
    /// times (the step of the row, which the UI works out from Abstand, Verteilen or Füllen),
    /// each with a new ID and connected among the copies of its round like the originals. The
    /// Project Kernel validates the row and writes it unless it is blocked („Die Bauteile wurden
    /// nicht multipliziert: …“); accepted, it is the one Undo Step „Multiplizieren“ with a
    /// Change Entry „created“ per copy. An error means there is no open project, no copies are
    /// asked for, an ID names no component with an axis, more than one mirrored copy is asked
    /// for, or the project folder could not be read or written.
    fn multiply_objects(transform: ObjectTransform) -> Result<ChangeResult, ErrorMessage>
        => multiply_objects(&transform);

    /// Draws the floor plan of the Storey `storey_id` with the Pen Set `pen_set_id`, with
    /// `null` with the first one again (#185): the state of the project with the scene of that
    /// Storey holding the pens of that Pen Set. Only for the session: nothing is written, there
    /// is no Undo Step and no wall goes to the engine. An error if no project is open.
    fn choose_plan_pen_set(storey_id: String, pen_set_id: Option<String>)
        -> Result<ProjectState, ErrorMessage>
        => choose_plan_pen_set(&storey_id, pen_set_id.as_deref());

    /// Whether presets of the tool `tool` are saved in the user-local folder, e.g. by an earlier
    /// session; without, `tool_presets` gives the standard values. An error for a tool without a
    /// list.
    fn has_saved_tool_presets(tool: String) -> Result<bool, ErrorMessage>
        => has_saved_tool_presets(&tool);

    /// The Bauteil-Liste: every 3D Object of the open project with its ID, type, name, Base
    /// Storey and, for a Subblock like a window, its host, in the order of the project. It
    /// changes nothing and is no Undo Step. An error without an open project.
    fn component_list() -> Result<Vec<ComponentEntry>, ErrorMessage> => component_list();

    /// „AI Access ändern“ (#225): the components `entity_ids` of the open project get the AI
    /// Access `access` (`locked`: the AI may change them in no way; `free`), as one Undo Step
    /// „Für KI sperren“ or „Für KI freigeben“; the result holds the state of the project
    /// afterwards. For the user nothing else changes. An error means there is no open project,
    /// no ID or one that names no component, or the project folder could not be read or
    /// written.
    fn change_ai_access(entity_ids: Vec<String>, access: AiAccess)
        -> Result<ChangeResult, ErrorMessage> => change_ai_access(&entity_ids, access);

    use ai_commands::send_ai_order;
    use ai_commands::cancel_ai_order;

    /// The accounts with the AI providers that take an API key: per provider whether a key is
    /// set and its last four characters, never the key itself. An error if the keychain of the
    /// operating system cannot be read.
    fn ai_accounts() -> Result<Vec<AiAccount>, ErrorMessage> => ai_accounts();

    /// Sets `key` as the API key of the provider `provider` in the keychain of the operating
    /// system, in place of the one before, and answers with its account (without the key).
    fn set_ai_key(provider: String, key: String) -> Result<AiAccount, ErrorMessage>
        => set_ai_key(&provider, &key);

    /// Removes the API key of the provider `provider` from the keychain and answers with its
    /// account.
    fn remove_ai_key(provider: String) -> Result<AiAccount, ErrorMessage>
        => remove_ai_key(&provider);

    use ai_commands::check_ai_key;

    /// The open AI Change Set of the project (Approval Mode): the text of its order, its
    /// entries not yet decided (open or blocked, each with whether it is acceptable now and the
    /// entries it depends on) and the preview of the open ones, the scenes after them with only
    /// the components they create, change or delete, each marked `proposed`. `null` without
    /// one. It changes nothing.
    fn ai_open_set() -> Option<AiOpenSet> => ai_open_set();

    /// Accepts (`accept`) or rejects (`reject`) the entries `numbers` of the open AI Change Set.
    /// Accepting applies them as one Undo Step „KI: <Auftrag gekürzt>“; rejecting takes them
    /// out of the set with the entries that depend on them and changes no file. The result
    /// holds the state of the project afterwards; a decision that cannot be made (e.g. an entry
    /// whose dependency is still open) is `blocked` with a message and changes nothing. An error
    /// means there is no open project or the project folder could not be read or written.
    fn decide_ai_entries(numbers: Vec<u32>, decision: AiDecision)
        -> Result<ChangeResult, ErrorMessage> => decide_ai_entries(&numbers, decision);

    /// The AI providers with the models their adapters ship and their standard model (#220),
    /// for the head of the chat and *Konten*.
    fn ai_providers() -> Vec<AiProviderInfo> => ai_providers();

    /// Sets the standard model of the provider `provider` (#220), any model name; without a
    /// name (`null`) the standard model of the adapter counts again. It lies in the user-local
    /// folder, never in the project. Answers with the provider.
    fn set_default_model(provider: String, model: Option<String>)
        -> Result<AiProviderInfo, ErrorMessage> => set_default_model(&provider, model.as_deref());

    /// The saved chat of the open project (#220), empty if there is none. It lies in the
    /// user-local folder, never in the project.
    fn ai_chat() -> Result<AiChatRecord, ErrorMessage> => ai_chat();

    /// Saves `chat` as the chat of the open project, in place of the one before (#220); an
    /// empty one is *Neuer Chat*.
    fn save_ai_chat(chat: AiChatRecord) -> Result<(), ErrorMessage> => save_ai_chat(&chat);

    /// Sets the address and the model name of the local server `provider` (#219), kept in the
    /// user-local folder and never in the project, and answers with its account. An error for
    /// a provider with a fixed address or an address that is no `http://` or `https://` one.
    fn set_ai_server(provider: String, address: String, model: String)
        -> Result<AiAccount, ErrorMessage> => set_ai_server(&provider, &address, &model);

    /// Nachfrage bei Sperren (#226): answers the question about the lock of the entry `number`
    /// of the open AI Change Set, *Einmalig erlauben* (`allowOnce`, for this order only) or
    /// *Sperre aufheben* (`unlock`, the AI Access of the components becomes `free` as its own
    /// Undo Step), then checks the entry again: in Full Access it is applied at once, in
    /// Approval it becomes acceptable. An answer that cannot be given (e.g. `unlock` for a
    /// locked Layer) or an entry still blocked is `blocked` with a message. An error means there
    /// is no open project or the project folder could not be read or written.
    fn answer_ai_lock(number: u32, answer: AiLockAnswer) -> Result<ChangeResult, ErrorMessage>
        => answer_ai_lock(number, answer);

    /// The tokens and estimated costs of every order so far, by day and by month, for each
    /// provider (#231). They lie in the user-local folder, never in the project.
    fn ai_usage() -> AiUsage => ai_usage();

    /// The price list of the models (#231): USD for a million tokens in and out, the shipped
    /// prices with the day they were checked and the ones the user changed.
    fn ai_prices() -> AiPriceList => ai_prices();

    /// Sets the price of the model `model` (USD for a million tokens in and out) and answers
    /// with the list. An error for a price below 0 or that is no number.
    fn set_ai_price(model: String, input: f64, output: f64) -> Result<AiPriceList, ErrorMessage>
        => set_ai_price(&model, input, output);

    /// Takes every change of the user back, so the shipped prices count again; answers with the
    /// list.
    fn reset_ai_prices() -> Result<AiPriceList, ErrorMessage> => reset_ai_prices();
}

/// Asks the user for a folder with the native dialog of the operating system, titled
/// `title`; `null` if the user cancelled the dialog.
#[tauri::command]
#[specta::specta]
pub async fn pick_folder(window: Window, title: String) -> Option<PathBuf> {
    // Async, so the dialog waits for the user outside the main thread.
    folder_dialog::pick_folder(&window, &title)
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
    // By hand: the step name picks one of two operations.
    let mut orchestrator = lock(&orchestrator);
    match step_name {
        Some(step_name) => orchestrator.change_cad_attributes_named(&edits, &step_name),
        None => orchestrator.change_cad_attributes(&edits),
    }
    .map_err(ErrorMessage::from)
}

/// The orchestrator for one command. A command that panicked while holding it leaves its
/// state as it was at the panic; the next command still gets it.
fn lock(orchestrator: &Mutex<Orchestrator>) -> MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
