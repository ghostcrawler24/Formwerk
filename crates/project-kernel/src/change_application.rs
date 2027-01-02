//! Applying a change: the one writing operation on an existing project.
//!
//! A change becomes a new project state in memory, built like a loaded project, and is
//! validated there. Only a state without Validation Error is written, all of its records or
//! none; a blocked change leaves every file unchanged. An already invalid project therefore
//! accepts no change until its errors are fixed. Validation Warnings never block.
//!
//! Checking a change (Prüfen ohne Anwenden) is the same up to writing: it works on a state in
//! memory and gives the state after it, on which the next change can be checked. What each
//! kind of change does there, and what blocks it, is its description
//! ([`ProjectChange::describe`], `change_description.rs`).

use std::cell::OnceCell;
use std::path::{Path, PathBuf};

use crate::ai_access::{AiAccess, LockedForAi, locked_for_ai};
use crate::cad_attribute_change::CadAttributeEdit;
use crate::change_description::{ChangeDescription, ChangeWork};
use crate::change_summary::{ChangeEntry, change_summary};
use crate::component::slab::outline::OutlinePoint;
use crate::connection::WallConnections;
use crate::corner_move::CornerMove;
use crate::id_scheme::IdScheme;
use crate::layer_lock::locked_object_error;
use crate::object_parameters::ParameterSetting;
use crate::opening_flip::OpeningFlip;
use crate::opening_move::OpeningMove;
use crate::opening_multiply::MultiplyOpening;
use crate::opening_rehost::OpeningRehost;
use crate::restoration::undo_and_redo;
use crate::slab_cutout::NewSlabCutout;
use crate::slab_edit::SlabOutlineEdit;
use crate::slab_from_walls::SlabFromWalls;
use crate::storey_change::StoreyEntry;
use crate::transform::ObjectTransform;
use crate::wall_adjust::WallAdjust;
use crate::wall_creation::WallChain;
use crate::wall_curve::WallCurve;
use crate::wall_split::WallSplit;
use crate::wall_trim::WallTrim;
use crate::writing::write_changed_records;
use crate::{
    ProjectKernelError, ProjectSnapshot, RecordReplacement, RecordRestoration, ValidationReport,
    ValidationRuns, format_project_record_path, load_project,
};

/// A change to a project, one variant per kind of change.
#[derive(Debug, Clone, PartialEq)]
pub enum ProjectChange {
    /// „Wand anlegen“: a new straight wall standing on a Storey.
    CreateWall(NewWall),
    /// „Verschieben“: the 3D Objects `entity_ids` (at least one) move by `offset`, `[dx, dy]`
    /// in metres in plan. Movable are components with an axis in the project's coordinate
    /// frame, i.e. walls; their Subblocks move with them, unchanged. A Subblock alone, a
    /// component without an axis or an unknown ID is an invalid change.
    MoveObjects {
        entity_ids: Vec<String>,
        offset: [f64; 2],
    },
    /// „Ecke verschieben“ (Strecken): one end of a wall's axis goes to a target point in
    /// plan, the other end and z stay; windows and doors keep their distance from the start
    /// of the axis. The wall ends connected to the moved end go along and stay connected; at
    /// the target the moved ends are connected to the wall ends the change names. An ID that
    /// is no wall is an invalid change; a wall of length zero
    /// or a wall end to connect to that does not lie at the target is blocked.
    MoveCorner(CornerMove),
    /// „Wand teilen“: a new point on the axis of a wall, at a distance from its start between
    /// its ends, goes to a target point beside the line of the axis. The wall keeps its ID
    /// and runs from its start to the target; a new wall with the same record runs from the
    /// target to the old end. Both are connected at the target, the connections of the old
    /// end go over to the new wall, and at the target both are connected to the wall ends
    /// the change names. Windows and doors whose centre lies beyond the new point go into
    /// the new wall. An ID that is no wall, an arc wall (comes later), a distance not between
    /// the ends and a target on the line of the axis (no new corner) are an invalid change; a
    /// wall end to connect to that does not lie at the target is blocked. An opening that no
    /// longer touches its half stays and is a Validation Error that blocks it, one that
    /// reaches beyond it is allowed (ADR 0018).
    SplitWall(WallSplit),
    /// „Löschen“: the 3D Objects with these IDs, together with every 3D Object that sits
    /// in one of them through `references.hostRef`, at any depth.
    DeleteObjects(Vec<String>),
    /// „Einstellungen ändern“: the components `entity_ids` (at least one) get the values of
    /// `settings` for those parameters of their parameter list (see
    /// [`crate::parameter_list`]) and keep every other field, unknown ones and their order
    /// included. A new Reference Side keeps the body where it is: the axis moves across to
    /// the new reference line, as with „Bezugsseite umschalten“. A thickness or an Assembly
    /// replaces the other; a new thickness keeps the axis, and so the Subblocks stay. A value
    /// the project may not have (e.g. a thickness of zero) is a Validation Error; an unknown
    /// ID, a component without a parameter list, an unknown key, a value of the wrong kind
    /// and a parameter whose condition does not hold afterwards are an invalid change.
    ChangeObjectParameters {
        entity_ids: Vec<String>,
        settings: Vec<ParameterSetting>,
    },
    /// „Projekt-Einstellungen ändern“: `project.json` gets the values of these parameters of
    /// the Project Settings (see [`crate::project_settings_parameter_list`]) and keeps every
    /// other field. No component record changes, whatever the units. A value the project
    /// may not have (e.g. 9 decimals) is a Validation Error; an unknown key, a value of the
    /// wrong kind or an option the list does not have, and an empty project name are an
    /// invalid change.
    ChangeProjectSettings(Vec<ParameterSetting>),
    /// „Attribute ändern“: the edits, in their order, of entries of the CAD Attributes under
    /// `cad/`, of any kinds, as one change over every file it touches (see
    /// [`crate::cad_attribute_parameter_list`]). A new entry gets the next ID of its kind,
    /// in [`ChangeOutcome::new_entity_ids`]. Deleting an entry that is still used is
    /// blocked by the reference that no longer resolves. An unknown ID, an unknown key and
    /// a value of the wrong kind are an invalid change.
    ChangeCadAttributes(Vec<CadAttributeEdit>),
    /// „Schnittpunkt“: the two walls with these IDs, whose axes are not parallel in plan,
    /// are lengthened or shortened up to the intersection of their axes, each at its end
    /// nearer to it, and connected there. Not exactly two walls, an ID that is no wall,
    /// an arc wall (comes later) and parallel axes are an invalid change.
    JoinCorners(Vec<String>),
    /// „Geschosse ändern“: the complete new list of Storeys, in any order. An entry without
    /// ID is a new Storey, a Storey missing from the list is deleted; the 3D Objects on a
    /// Storey with a new elevation follow it. The floor plan View of a Storey (#577) comes and
    /// goes with it.
    ChangeStoreys(Vec<StoreyEntry>),
    /// „Bezugsseite umschalten“: each of these walls (at least one) goes to the next
    /// Reference Side, `left`, `center`, `right`, then `left` again, and its axis to the new
    /// reference line, so that its body stays where it is. Its L corners and T joints stay:
    /// the connected ends go along their axes to where the reference lines cross now. An ID that is no wall, or a wall
    /// without readable parameters or with an axis of length zero, is an invalid change.
    SwitchReferenceSides(Vec<String>),
    /// „Versetzen“: the wall `wall_id` goes `distance` metres across its axis, positive to
    /// its left (seen from its start to its end), in parallel or, on an arc, concentrically
    /// with the same arc angle; z and the thickness stay. Straight neighbours connected at
    /// its corners that are not parallel follow to the new intersection and stay connected;
    /// other connections whose ends part and T joints whose end leaves the reference line
    /// dissolve. A distance of 0 changes nothing. A distance that is not finite, an ID that
    /// is no wall, an axis of length zero and an arc offset onto its centre are an invalid
    /// change.
    OffsetWall { wall_id: String, distance: f64 },
    /// „Auf Geschoss verschieben“ (`copy` false) of the 3D Objects `entity_ids` (at least
    /// one) to the one Storey in `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each
    /// Storey in `storeys` (at least one). The plan stays; `references.baseStorey` names the
    /// new Storey, the z of the axis is its elevation plus `parameters.baseOffset`, and a
    /// `references.topStorey` goes up or down by as many Storeys in the order of
    /// `storeys.json`. Subblocks go with their host. Moving dissolves the connections to
    /// walls that do not go along, and a component on that Storey already stays as it is.
    /// Copies get new IDs, in [`ChangeOutcome::new_entity_ids`], and the copies on one Storey
    /// are connected among themselves as their originals are. An unknown ID or Storey, a
    /// Subblock without its host, not exactly one Storey to move to and a Top Storey that
    /// has no Storey to go to are an invalid change.
    MoveToStoreys {
        entity_ids: Vec<String>,
        storeys: Vec<String>,
        copy: bool,
    },
    /// „Transformieren“: the 3D Objects `entity_ids` (at least one) go through one
    /// transformation in plan, e.g. „Drehen“ about a centre by an angle in degrees
    /// counter-clockwise (see [`crate::Transformation`]). As with „Verschieben“, only x and y
    /// of their axes change, rounded to 1e-9 m, the arc angle stays, their Subblocks go
    /// along unchanged, but for the windows and doors of a mirrored wall, which are mirrored
    /// too, and a connection to a wall not transformed dissolves in both walls.
    /// A rotation by a multiple of 360° changes no record. With `copies` ≥ 1 the components
    /// stay and that many copies are written, copy `i` transformed `i` times, with new IDs
    /// and connected among themselves like the originals (see `transform.rs`). A Subblock
    /// alone, a component without an axis, an unknown ID and more than one mirrored copy
    /// are an invalid change.
    TransformObjects(ObjectTransform),
    /// „Stutzen“: the part of a straight wall around a point on it is cut off, between the
    /// nearest crossings of its reference line with the reference lines of other straight
    /// walls of its Base Storey, or from the nearest crossing up to its end (see
    /// `wall_trim.rs`). A middle piece leaves two walls, the second with a new ID, which
    /// takes over the connections of the old end and the windows and doors beyond it. A new
    /// end strictly between the ends of the crossing wall is connected to it as a T, one on
    /// an end of it as a corner. An ID that is no wall, an arc wall (comes later), a point
    /// not between the ends and no crossing wall are an invalid change; a window or door in
    /// the part cut off stays, and one that no longer touches the wall is a Validation Error
    /// that blocks it, one that reaches beyond it is allowed (ADR 0018).
    TrimWall(WallTrim),
    /// „Teilen“: each wall of `entity_ids` (at least one) whose reference line the infinite
    /// line through the two points `line` (`[[x, y]; 2]` in metres) crosses, strictly
    /// between its ends, is split at each crossing; an arc wall where the line crosses its
    /// arc, each part with its share of the arc angle. The wall keeps its ID up to the first
    /// cut, each further part is a new wall with the same record. The rules at each cut are
    /// those of [`ProjectChange::SplitWall`]: the parts are connected there, the connections
    /// of the old end go over to the last part, windows and doors go into the part in which
    /// their centre lies. A wall the line does not cross stays. No ID, an ID that is no wall,
    /// a line of two same points and a line that crosses none of the walls are an invalid
    /// change; an opening that no longer touches its part is a Validation Error that blocks
    /// it, one that reaches beyond it is allowed (ADR 0018).
    SplitObjects {
        entity_ids: Vec<String>,
        line: [[f64; 2]; 2],
    },
    /// „Kante krümmen“: the wall runs on the arc through the two points of its axis and the
    /// point the change names; `placement.arcAngle` follows from the three, and a point on
    /// the chord makes the wall straight (the field goes). The axis points and the
    /// connections at its ends stay; a T joint on its body whose end no longer lies on the
    /// reference line dissolves. An ID that is no wall, an axis of length zero and a point on
    /// the line of the axis outside its ends are an invalid change; an opening that no longer
    /// touches its wall stays and is a Validation Error that blocks it, one that reaches
    /// beyond it is allowed (ADR 0018).
    CurveWall(WallCurve),
    /// „Wiederherstellen“, for Rückgängig and Wiederholen: each record gets its target text
    /// back, once every file on disk has the expected text. Every accepted change comes with
    /// both of its own ([`ChangeOutcome::undo`], [`ChangeOutcome::redo`]).
    RestoreRecords(Vec<RecordRestoration>),
    /// „CAD-Attribute ergänzen“ for a project from M1 or M2: without any file under `cad/`
    /// it gets the standard set of a new project, and every 3D Object without `layerRef`
    /// gets the Layer „Wand“ (else the first Layer); every slab in the old format
    /// (`parameters.size`, US 78) is written as an outline. A project that has all of it
    /// stays as it is.
    /// It mends errors and makes none: other Validation Errors the project has already do
    /// not block it, only one it would add.
    CompleteCadAttributes,
    /// „Wände anlegen“: the new straight walls `walls` (at least one) in one change, in
    /// their order, each as with „Wand anlegen“ and with the connections it names. In an
    /// [`WallChain::Open`] or [`WallChain::Closed`] chain each wall's end is connected to the
    /// next one's start, closed the last one's end to the first one's start as well; ends
    /// that do not meet are a Validation Error. A closed chain of fewer than three walls is
    /// an invalid change. The method that drew them (Polywand, Rechteck) is not stored.
    CreateWalls {
        walls: Vec<NewWall>,
        chain: WallChain,
    },
    /// „Anpassen“: the straight walls `wall_ids` (at least one) are lengthened or shortened
    /// up to the line through the reference line of the straight wall `target_wall`, each at
    /// its end nearer to it, which is connected to the target as a T strictly between its
    /// ends, as a corner on one of its ends, else not at all (see `wall_adjust.rs`). A moved
    /// end leaves its connections. Walls parallel to the target stay as they are
    /// ([`crate::parallel_to_target`] names them). No wall, the target among them, an ID that
    /// is no wall and an arc wall (comes later) are an invalid change.
    AdjustWalls(WallAdjust),
    /// „AI Access ändern“ (#225): the 3D Objects `entity_ids` (at least one) get the AI
    /// Access `access`; see `ai_access.rs`. The AI cannot propose it.
    ChangeAiAccess {
        entity_ids: Vec<String>,
        access: AiAccess,
    },
    /// „Records ersetzen“ (#289, for the AI Patch): each record gets the whole text
    /// the change names; see `record_replacement.rs`. Unlike „Wiederherstellen“ the locks
    /// apply, and only a Validation Error the project lacks before blocks it. A path
    /// without a record and `id-counters.json` are an invalid change.
    ReplaceRecords(Vec<RecordReplacement>),
    /// „Decke anlegen“ (#303): a new slab with its outline standing on a Storey (see
    /// [`NewSlab`]), with a new ID, in [`ChangeOutcome::new_entity_ids`]. An outline with
    /// fewer than three points, without area or crossing itself, and a Base Storey the
    /// project lacks are Validation Errors that block it; an unknown key or a value of the
    /// wrong kind is an invalid change.
    CreateSlab(NewSlab),
    /// „Aussparung anlegen“ (#307): a ring becomes a cut-out of a slab, through all its
    /// layers, written into its record only (see [`NewSlabCutout`]). A ring that overlaps or
    /// touches cut-outs merges with them; one that touches the outline becomes an
    /// indentation of it. A ring outside the slab or reaching beyond its outline is an
    /// invalid change.
    CreateSlabCutout(NewSlabCutout),
    /// „Umriss bearbeiten“ (#309): an operation on the outline or a cut-out of a slab (see
    /// [`SlabOutlineEdit`]), written into its record only; the Undo Step is named after the
    /// operation, e.g. „Punkt einfügen“. The result is normalised like a new cut-out: a
    /// cut-out the edit brings onto or beyond the outline becomes an indentation of it. A
    /// point, edge or cut-out the slab lacks, a ring that would cross itself and deleting one
    /// of the last three points are an invalid change.
    EditSlabOutline(SlabOutlineEdit),
    /// „Decke aus Wänden“ (#317, Zauberstab): a new slab whose outline is the smallest area
    /// round a point that the walls of a Storey enclose, along their inner faces, outer faces
    /// or axes; with a slab as target a cut-out of it instead (see [`SlabFromWalls`]). A
    /// point in a wall or in no enclosed area is an invalid change; the outline is checked as
    /// with „Decke anlegen“ and „Aussparung anlegen“.
    CreateSlabFromWalls(SlabFromWalls),
    /// „Gefälle setzen“, „Gefälle verschieben“, „Gefälle drehen“, „Gefälle löschen“ (#314):
    /// the operation on the slope arrows of a slab (see [`crate::SlopeOperation`]), in
    /// `parameters.slopes` of its record; see `slab_slope.rs`. A layer the slab lacks and a
    /// second slope without slope dividers are Validation Errors that block it; an ID that is
    /// no slab, an index without a slope, a direction without length and a negative slope
    /// are an invalid change.
    EditSlabSlope(crate::SlabSlopeEdit),
    /// „Einfügen“ (#325): copies of the components of the Zwischenablage `clipboard` (see
    /// [`crate::Clipboard`]), as they were when copied, on the Storey `storey`, as with „Auf
    /// Geschoss kopieren“ to that one Storey: the same place in plan, the same offset from the
    /// Storey, new IDs in [`ChangeOutcome::new_entity_ids`], connected among themselves as their
    /// originals were and to nothing else. On the Storey they were copied from they lie on
    /// their originals. An unknown Storey and a Base Storey or Top Storey the project no
    /// longer has are an invalid change.
    Paste {
        clipboard: crate::Clipboard,
        storey: String,
    },
    /// „Fenster anlegen“ (#331): a new window in a wall, at the distance of its anchor point
    /// along the axis, with its exterior side and the values of the presets (see
    /// [`crate::NewWindow`]), in one file in the folder of the wall, with a new ID in
    /// [`ChangeOutcome::new_entity_ids`]. A host that is no wall, an unknown key or a value of
    /// the wrong kind is an invalid change; an overlap with another opening of the wall is a
    /// Validation Error that blocks it, and so is a window that does not touch the wall; one
    /// reaching beyond it is allowed (ADR 0018).
    CreateWindow(crate::NewWindow),
    /// „Öffnung verschieben“ (#337): the windows and doors of the moves get a new centre along
    /// their wall, in one change; only `parameters.opening.centerDistanceAlongHost` of their
    /// files changes. An ID that is no window or door, a centre that is not finite and no move
    /// at all are an invalid change; a new Validation Error blocks it, an opening that no
    /// longer touches its wall or overlaps another opening; one that reaches beyond it is
    /// allowed (ADR 0018). An error the project already has does not, so that an opening that
    /// does not touch its wall can be moved back into it.
    MoveOpenings(Vec<OpeningMove>),
    /// „Öffnung multiplizieren“ (#339): `count` copies of a window or door along its wall at
    /// `distance` from each other, each a file of its own with a new ID in the folder of the
    /// wall (in [`ChangeOutcome::new_entity_ids`]); only the centre differs from the original,
    /// and what sits in it at any depth is copied into each copy.
    /// An ID that is no window or door, no copy at all and a distance that is not finite are
    /// an invalid change; a copy that does not touch the wall or overlaps another opening is a
    /// Validation Error that blocks the whole change, one that reaches beyond it is allowed
    /// (ADR 0018).
    MultiplyOpening(MultiplyOpening),
    /// „In andere Wand verschieben“ (#338): a window or door goes into another wall and keeps
    /// its ID and values. `references.hostRef` names the new wall, its file goes into the
    /// folder of that wall (the old file is gone), with those of all that sits in it at any
    /// depth, and its centre along the new wall is given.
    /// A wall running the other way swaps the sides, so that the side in the room stays. An ID
    /// that is no window or door, a host that is no wall and a centre that is not finite are an
    /// invalid change; a new Validation Error blocks it, an opening not touching the new wall
    /// or overlapping another opening of it; one reaching beyond it is allowed (ADR 0018).
    RehostOpening(OpeningRehost),
    /// „Tür anlegen“ (#335): a new door in a wall, at the distance of its anchor point along
    /// the axis, with its hinge side and swing side from the quadrant of the second click and
    /// the values of the presets (see [`crate::NewDoor`]), in one file in the folder of the
    /// wall, with a new ID in [`ChangeOutcome::new_entity_ids`]. A host that is no wall, an
    /// unknown key or a value of the wrong kind is an invalid change; an overlap with another
    /// opening of the wall is a Validation Error that blocks it, and so is a door that does not
    /// touch the wall; one reaching beyond it is allowed (ADR 0018).
    CreateDoor(crate::NewDoor),
    /// „In Wand einpassen“ (#347): the windows and doors with these IDs that reach beyond their
    /// wall (ADR 0018) or no longer touch it are brought into it, in one change: the centre is shifted into the wall, and the
    /// width or the height is shrunk only where the opening is wider or taller than the wall,
    /// the anchor stays. An opening that fits stays as it is. No ID and an ID that is no
    /// window or door are an invalid change; an overlap with another opening afterwards is a
    /// new Validation Error that blocks it (ADR 0016), the errors it mends do not.
    FitOpenings(Vec<String>),
    /// „Links/rechts spiegeln“ and „Aufschlag wechseln“ (#342): windows and doors change their
    /// settings under a title of their own (see [`OpeningFlip`]). A door swaps its hinge side or
    /// its swing side, a window mirrors its division with the hinge of every field. An ID that
    /// is no window or door and a swing of a window are an invalid change.
    FlipOpenings(OpeningFlip),
    /// „Auf Typ zurücksetzen“ (#345): the value `key` of a window or door with a type leaves
    /// its file, so that it reads the value of its type again; only its file changes, and none
    /// if it does not override the value. A key that is no value of a type, an ID that is no
    /// window or door and one without a type are an invalid change.
    ResetToType(crate::OpeningTypeValue),
    /// „In Typ übernehmen“ (#345): the value `key` of a window or door goes into its type and
    /// leaves its file, in one change of the file of the types and of the window; every window
    /// of the type that does not override the value gets it. None if the window does not
    /// override it. A key that is no value of a type, an ID that is no window or door, one
    /// without a type and a value that does not apply to the type are an invalid change.
    TakeIntoType(crate::OpeningTypeValue),
    /// „Als Typ speichern“ (#345): a new Window or Door Type of the values of a window or
    /// door, with the next ID (in [`ChangeOutcome::new_entity_ids`]) and the next code of its
    /// kind and the name given, at the end of the file of its kind; the window names it and
    /// loses the values, so that it looks as before. An ID that is no window or door is an
    /// invalid change.
    SaveAsType(crate::OpeningTypeSave),
    /// „Kommentar anlegen“ (#383): a new Comment Thread at 3D Objects with its first entry
    /// (see [`crate::NewComment`]), its own record `comments/<id>.json` with a new ID in
    /// [`ChangeOutcome::new_entity_ids`]; no other record changes but `id-counters.json`. No
    /// component, an ID that is no 3D Object and an empty text are an invalid change. It
    /// changes no component, so the locks leave it alone, and only an error it would add
    /// blocks it: a project with errors can be commented on.
    CreateComment(crate::NewComment),
    /// „Antworten“ (#387): a new entry of a Comment Thread (see [`crate::CommentReply`]),
    /// with a key of its own in `entries`; a key the thread has already, an ID that is no
    /// Comment Thread and an empty text are an invalid change. The thread may name
    /// components that are gone. Like [`ProjectChange::CreateComment`] it is no change of a
    /// component: the locks leave it alone, and only an error it would add blocks it.
    ReplyToComment(crate::CommentReply),
    /// „Erledigt“ and „Wieder öffnen“ (#387): `resolved` of a Comment Thread (see
    /// [`crate::CommentResolution`]); an ID that is no Comment Thread is an invalid change.
    /// Locks and blocking as [`ProjectChange::ReplyToComment`].
    ResolveComment(crate::CommentResolution),
    /// „Mit Issue verknüpfen“ and „Verknüpfung lösen“ (#414): the field `issue` of a Comment
    /// Thread (see [`crate::CommentIssueLink`]) is set, replaced or, without an issue,
    /// removed; an ID that is no Comment Thread is an invalid change. Locks and blocking as
    /// [`ProjectChange::ReplyToComment`].
    LinkCommentToIssue(crate::CommentIssueLink),
    /// „Notiz anlegen“ (#384): a new Note `notes/<id>.json` (see [`crate::NewNote`]) with a
    /// new ID in [`ChangeOutcome::new_entity_ids`]; no other record changes but
    /// `id-counters.json`. A title of only spaces is an invalid change. Like a comment it
    /// changes no component, so the locks leave it alone, and only an error it would add
    /// blocks it.
    CreateNote(crate::NewNote),
    /// „Notiz ändern“ (#384): the title and text of a Note, its author and creation stay. An
    /// ID that is no note and an empty title are an invalid change.
    ChangeNote(crate::NoteEdit),
    /// „Notiz löschen“ (#384): removes the record of the Note with this ID, which is not given
    /// out again. An ID that is no note is an invalid change.
    DeleteNote(String),
    /// „View Override setzen“ (#591): another look of components in one floor plan View (see
    /// [`crate::ViewOverrideSetting`]). Each has at most one override there, a Project Record
    /// `views/<view-id>/overrides/<id>.json`: the first setting makes it, with a new ID in
    /// [`ChangeOutcome::new_entity_ids`], the next ones change it, and removing its last field
    /// removes it. A field that is not about the drawing, e.g. `offset`, an unknown View or
    /// component, one on another Storey and no component are an invalid change. No component
    /// changes, so the Layer lock leaves it alone.
    SetViewOverride(crate::ViewOverrideSetting),
    /// „View Override zurücksetzen“ (#591): removes the overrides of components in one View,
    /// also those of a component that is missing (see [`crate::ViewOverrideReset`]); their IDs
    /// are not given out again. An unknown View or ID and no ID are an invalid change, and only
    /// an error it would add blocks it.
    ResetViewOverrides(crate::ViewOverrideReset),

    /// „Aus Branch übernehmen“ (#389): the components of a read-only view of another Model
    /// Branch come into the current one, with the state of that branch and the common state of
    /// both (see [`crate::TakeOver`] and `merge/take_over.rs`): a host with its subblocks, the
    /// same component replaced, a new one with its ID, one whose ID the current branch gave
    /// another component refused (ADR 0019, no renumbering), joins to walls the current branch lacks dropped and the counters at the
    /// highest of both. The IDs new in the current branch are in
    /// [`ChangeOutcome::new_entity_ids`]. No ID and an ID the other branch lacks are an invalid
    /// change; a subblock whose host the current branch lacks is refused with a message for
    /// the user („Wand wall-003 fehlt in main; übernimm sie mit“, see
    /// [`ProjectKernelError::Refused`]); any Validation Error afterwards blocks it.
    TakeOverFromBranch(Box<crate::TakeOver>),
    /// „Attribute ändern“ of Window and Door Types only (#434), the command of the AI for
    /// them: the edits as with [`ProjectChange::ChangeCadAttributes`], but an edit of an entry
    /// of another kind is an invalid change. Unlike „Attribute ändern“ the locks apply: a
    /// change of a type touches no 3D Object, deleting a type gives its values to the windows
    /// and doors that name it, and a locked one of them blocks it.
    ChangeOpeningTypes(Vec<CadAttributeEdit>),
    /// „In Block aufnehmen“ and „Aus Block lösen“ (#642): Freiformen and Objekte go into another
    /// component of any kind or out of theirs (see [`crate::MoveIntoBlock`]), each with all that
    /// sits in it at any depth: role, `references.hostRef`, Storey and the folder of the files.
    /// No component, one of another kind, an unknown host and taking out what sits in none are
    /// an invalid change; a host that is the component itself or sits in it, and a chain without
    /// a topmost Block are refused with a message for the user ([`ProjectKernelError::Refused`]).
    /// The host keeps its record, but the locks hold for it as if it changed: nothing goes into
    /// one on a locked Layer, and the AI puts nothing into one locked for it. Only an error it
    /// would add blocks it, so that it mends a Block that names a host.
    MoveIntoBlock(crate::MoveIntoBlock),
    /// „Detail fördern“ (#643, ADR 0022): a detail of a window or door, e.g. its frame, becomes
    /// a Subblock of the kind `part` (see [`crate::PartPromotion`]) with a new ID in
    /// [`ChangeOutcome::new_entity_ids`] and a file of its own in the folder of the topmost
    /// Block, into which its own values go; the opening looks as before. An ID that is no
    /// window or door, a detail it does not have and one promoted already are an invalid
    /// change.
    PromotePart(crate::PartPromotion),
    /// „Detail zurücknehmen“ (#643): the `part` with this ID goes back into its window or door,
    /// whose file is then as if it had never been promoted; its own file is gone and its ID is
    /// not given out again. An ID that is no `part` and one other components sit in are an
    /// invalid change. Only an error it would add blocks it, so that it mends a `part` its host
    /// cannot have.
    DemotePart(String),
    /// „Saved View anlegen“ (#580): a new Saved View `saved-views/<id>.json` (see
    /// [`crate::NewSavedView`]) with a new ID in [`ChangeOutcome::new_entity_ids`]; no other
    /// record changes but `id-counters.json`. A name of only spaces, an ID that is no View and
    /// a scale that is not above 0 are an invalid change. Locks and blocking as
    /// [`ProjectChange::CreateNote`].
    CreateSavedView(crate::NewSavedView),
    /// „Saved View speichern“ (#581): gives a Saved View the settings of
    /// [`crate::SavedViewEdit`]; only its record changes. An ID that is no Saved View, a value it
    /// cannot have and settings it has already are an invalid change. Locks and blocking as
    /// [`ProjectChange::CreateNote`].
    ChangeSavedView(crate::SavedViewEdit),
    /// „Als Kombination speichern…“ (#594): the own values a Saved View has of a kind become an
    /// entry of the project, the Override-Regeln one each, with their new IDs in
    /// [`ChangeOutcome::new_entity_ids`], and the Saved View names it instead. An ID that is no
    /// Saved View, one without own values of the kind and a name of only spaces are an invalid
    /// change. Locks and blocking as [`ProjectChange::CreateNote`].
    SaveAsCombination(crate::SavedViewCombination),
    /// „Saved View umbenennen“ (#582): gives the Saved View `id` the name `name`; only its record
    /// changes. An ID that is no Saved View, a name of only spaces and the name it has already
    /// are an invalid change. Locks and blocking as [`ProjectChange::CreateNote`].
    RenameSavedView { id: String, name: String },
    /// „Saved View duplizieren“ (#582): a new Saved View like the one with this ID as it is
    /// saved, with a new ID in [`ChangeOutcome::new_entity_ids`] and a name no other has, e.g.
    /// „Umbau Kopie“. An ID that is no Saved View and one whose View is missing are an invalid
    /// change. Locks and blocking as [`ProjectChange::CreateNote`].
    DuplicateSavedView(String),
    /// „Saved View löschen“ (#582): removes the record of the Saved View with this ID, which is
    /// not given out again; its View and the View Overrides there stay. An ID that is no Saved
    /// View, e.g. of a View itself, is an invalid change. Locks and blocking as
    /// [`ProjectChange::CreateNote`].
    DeleteSavedView(String),
    /// „Grundriss-View anlegen“ (#595): the floor plan View of the Storey with this ID, named
    /// after it, for one that lacks it, e.g. after a merge that took the Storey alone; otherwise
    /// the View comes with its Storey. An ID that is no Storey and a Storey that has its View are
    /// an invalid change. Locks and blocking as [`ProjectChange::CreateNote`].
    CreateFloorPlanView(String),
    /// „Treppe anlegen“ (#604): a new stair along its Walking Line from its Base Storey up to
    /// its Top Storey, with a new ID `stair-<n>` (see [`crate::NewStair`]). A Walking Line on
    /// which no stair can be built (e.g. fewer than two points, no room for a landing), a Top
    /// Storey that is not above the Base Storey and entries the project lacks are Validation
    /// Errors that block it.
    CreateStair(crate::NewStair),
    /// „Lauflinie bearbeiten“ (#610): an edit of the Walking Line of a stair, with the operation
    /// as data (see [`crate::WalkingLineOperation`]): „Knick einfügen“, „Punkt der Lauflinie
    /// verschieben“ or „Knick löschen“, which also names its Undo Step. A point the Walking Line
    /// lacks and one of the last two deleted are an invalid change; a Walking Line on which no
    /// stair can be built is a Validation Error that blocks it.
    EditWalkingLine(crate::WalkingLineEdit),
}

/// Input of „Wand anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewWall {
    /// ID of the Base Storey. Its elevation is the z coordinate of both axis points.
    pub base_storey: String,
    /// Start point of the axis in plan, `[x, y]`.
    pub start: [f64; 2],
    /// End point of the axis in plan, `[x, y]`.
    pub end: [f64; 2],
    /// The settings of the wall, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written in this order, e.g. `height` and `thickness`, or
    /// `structure` `assembly` with `assemblyRef`. Without `referenceSide` the axis is the
    /// centre line; without `layerRef` the wall goes on the Layer „Wand“, else on the first.
    /// An unknown key, a value of the wrong kind or a parameter whose condition does not
    /// hold is an invalid change; a value the project may not have is blocked.
    pub parameters: Vec<ParameterSetting>,
    /// The wall ends the new wall is connected to at its start and at its end, and the walls
    /// on whose body its ends lie (T). The kernel writes each connection into both walls; an
    /// end that does not meet its partner in plan, or does not lie on the reference line of
    /// the through wall between its ends, or a partner that is no wall, is a Validation
    /// Error.
    pub connections: WallConnections,
}

/// Input of „Decke anlegen“, in metres.
#[derive(Debug, Clone, PartialEq)]
pub struct NewSlab {
    /// ID of the Base Storey. The top of the slab lies on its elevation.
    pub base_storey: String,
    /// The outline in plan, a closed ring of points in the project's frame, the last one
    /// joined back to the first (`placement.outline`, ADR 0013).
    pub outline: Vec<OutlinePoint>,
    /// The settings of the slab, by the keys of its parameter list (see
    /// [`crate::parameter_list`]), written in this order, e.g. `thickness`, or `structure`
    /// `assembly` with `assemblyRef`. Without `layerRef` the slab goes on the Layer „Wand“,
    /// else on the first.
    pub parameters: Vec<ParameterSetting>,
}

/// Whether a change reached the project folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeStatus {
    /// The new state has no Validation Error and was written.
    Accepted,
    /// The new state has a Validation Error; no file was changed.
    Blocked,
}

/// A Project Record that a change creates, replaces or deletes, with its text before and
/// after the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedRecord {
    path: PathBuf,
    before: Option<String>,
    after: Option<String>,
}

impl ChangedRecord {
    /// The record at `path` (relative to the project folder) that a change gives the text
    /// `after`, `None` to delete it; its text before is the one on `snapshot`, `None` if it
    /// has no such record. The path is joined with `/` like that of a loaded record, also
    /// where [`Path::join`] used the separator of the platform.
    pub(crate) fn new(
        snapshot: &ProjectSnapshot,
        path: impl Into<PathBuf>,
        after: Option<String>,
    ) -> Self {
        let path = PathBuf::from(format_project_record_path(&path.into()));
        Self {
            before: snapshot
                .record(&path)
                .map(|record| record.text().to_string()),
            path,
            after,
        }
    }

    /// The change that gives the record its text from before back.
    pub(crate) fn reversed(&self) -> Self {
        Self {
            path: self.path.clone(),
            before: self.after.clone(),
            after: self.before.clone(),
        }
    }

    /// Path relative to the project folder, joined with `/`.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Text before the change; `None` for a new record.
    pub fn before(&self) -> Option<&str> {
        self.before.as_deref()
    }

    /// Text after the change; `None` for a deleted record.
    pub fn after(&self) -> Option<&str> {
        self.after.as_deref()
    }
}

/// Result of [`apply_change`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChangeOutcome {
    status: ChangeStatus,
    report: ValidationReport,
    changed_records: Vec<ChangedRecord>,
    new_entity_ids: Vec<String>,
    entries: Vec<ChangeEntry>,
    undo: Option<ProjectChange>,
    redo: Option<ProjectChange>,
    locked_for_ai: Vec<LockedForAi>,
}

impl ChangeOutcome {
    /// A blocked change with the validation `report`: nothing written, no Undo Step.
    fn blocked(report: ValidationReport) -> Self {
        Self {
            status: ChangeStatus::Blocked,
            report,
            changed_records: Vec::new(),
            new_entity_ids: Vec::new(),
            entries: Vec::new(),
            undo: None,
            redo: None,
            locked_for_ai: Vec::new(),
        }
    }

    pub fn status(&self) -> ChangeStatus {
        self.status
    }

    /// Validation of the project state with the change, whether accepted or blocked.
    pub fn report(&self) -> &ValidationReport {
        &self.report
    }

    /// Every Project Record the change created, replaced or deleted, with its text before
    /// and after; for „Wand anlegen“ the object record, then the records of the walls it is
    /// connected to, then `id-counters.json`; for „Wand teilen“ the wall, the new wall, the
    /// walls connected to them anew, the openings at their new place, their old records,
    /// then `id-counters.json`; for
    /// „Löschen“ the deleted records by path, then `id-counters.json` if a counter goes up.
    /// Empty when blocked.
    pub fn changed_records(&self) -> &[ChangedRecord] {
        &self.changed_records
    }

    /// IDs assigned to new Project Entities. Empty when blocked, because nothing was created.
    pub fn new_entity_ids(&self) -> &[String] {
        &self.new_entity_ids
    }

    /// Change Entries of an accepted change, as [`crate::summarize_project_change`] gives
    /// them for the project before and after it: one entry per Project Entity it created,
    /// updated or deleted, also for Rückgängig and Wiederholen. Empty when blocked.
    pub fn entries(&self) -> &[ChangeEntry] {
        &self.entries
    }

    /// Rückgängig of an accepted change: [`ProjectChange::RestoreRecords`], which expects
    /// every changed record with its text after the change and gives it its text from
    /// before, except `id-counters.json`, so no ID counter goes back. `None` when blocked.
    pub fn undo(&self) -> Option<&ProjectChange> {
        self.undo.as_ref()
    }

    /// Wiederholen of an accepted change after [`Self::undo`]: [`ProjectChange::RestoreRecords`]
    /// the other way round. `None` when blocked.
    pub fn redo(&self) -> Option<&ProjectChange> {
        self.redo.as_ref()
    }

    /// The 3D Objects a change of the AI would change though they are locked for it (AI
    /// Access `locked` or a locked Layer, #225), in the order of its Change Entries: the
    /// kind of error that blocked it, each also an error of the report. Empty for an
    /// accepted change, a change of the user and a change of the AI blocked otherwise.
    pub fn locked_for_ai(&self) -> &[LockedForAi] {
        &self.locked_for_ai
    }
}

/// Applies `change` to the project in the folder `project`, as it is on disk now, as a change
/// of the user ([`ChangeSource::User`]).
///
/// The returned report always describes the project state with the change. An `Err` means the
/// project could not be read, the change is invalid (and was not validated) or could not be
/// written, not that it was blocked.
pub fn apply_change(
    project: impl AsRef<Path>,
    change: &ProjectChange,
) -> Result<ChangeOutcome, ProjectKernelError> {
    apply_change_from(project, change, &ChangeSource::User)
}

/// [`apply_change`] with the Herkunft `source` of the change: checks it like
/// [`check_change`] on the project as it is on disk now and writes the state after it only
/// when it is accepted.
pub fn apply_change_from(
    project: impl AsRef<Path>,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeOutcome, ProjectKernelError> {
    let check = apply_change_to(&load_project(project)?, change, source)?;
    Ok(check.outcome)
}

/// [`apply_change_from`] in a state with the ID-Schema `scheme` (ADR 0019): with
/// [`IdScheme::Main`] it gives out Main IDs as without a scheme and checks for Branch IDs on
/// `main` (`branchIdOnMain`), in a branch the change gives out Branch IDs.
pub fn apply_change_with_scheme(
    project: impl AsRef<Path>,
    change: &ProjectChange,
    source: &ChangeSource,
    scheme: &IdScheme,
) -> Result<ChangeOutcome, ProjectKernelError> {
    let snapshot = load_project(project)?.with_id_scheme(scheme.clone());
    let check = apply_change_to(&snapshot, change, source)?;
    Ok(check.outcome)
}

/// [`apply_change_from`] for a caller that loaded the project itself: checks `change` on
/// `snapshot`, which must be the state on disk, with its ID-Schema, and writes the state after
/// it when it is accepted.
pub fn apply_change_to(
    snapshot: &ProjectSnapshot,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeCheck, ProjectKernelError> {
    apply_change_with_report(snapshot, None, change, source)
}

/// [`apply_change_to`] with the validation `known` of `snapshot` or of an earlier state of the
/// project, as [`check_change_with_report`] takes it.
pub fn apply_change_with_report(
    snapshot: &ProjectSnapshot,
    known: Option<&ValidationReport>,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeCheck, ProjectKernelError> {
    let check = check_change_with_report(snapshot, known, change, source)?;
    write_accepted(snapshot, &check)?;
    Ok(check)
}

/// [`ProjectChange::CompleteCadAttributes`] for a caller that loaded the project itself, as on
/// opening (#498): first looks at `snapshot`, which must be the state on disk, with its
/// ID-Schema, for what is missing. `None` if nothing is: then nothing is checked or written, and
/// `snapshot` stays the state of the project. Otherwise as [`apply_change_to`], with the state
/// after it and its validation.
pub fn complete_loaded_project(
    snapshot: &ProjectSnapshot,
) -> Result<Option<ChangeCheck>, ProjectKernelError> {
    let change = ProjectChange::CompleteCadAttributes;
    let description = change.describe();
    let work = description.check(snapshot)?;
    if work.changed_records.is_empty() {
        return Ok(None);
    }
    let check = check_work(snapshot, None, &description, work, &ChangeSource::User);
    write_accepted(snapshot, &check)?;
    Ok(Some(check))
}

/// Writes the changed records of `check`, made on `snapshot`, if it is accepted.
fn write_accepted(
    snapshot: &ProjectSnapshot,
    check: &ChangeCheck,
) -> Result<(), ProjectKernelError> {
    if check.outcome.status == ChangeStatus::Accepted {
        write_changed_records(snapshot.root(), &check.outcome.changed_records)?;
    }
    Ok(())
}

/// Where a change comes from: the Herkunft, which [`apply_change_from`] and [`check_change`]
/// take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeSource {
    /// The user, through the UI or any other way than the AI.
    User,
    /// The AI, with the IDs of the Project Entities the user allowed it to change once
    /// („einmalig erlauben“): neither their AI Access nor their locked Layer blocks it
    /// (`ai_access.rs`, #225).
    Ai { allowed_once: Vec<String> },
}

/// Result of [`check_change`]: the outcome [`apply_change`] would give, and the project
/// state after the change in memory when it is accepted.
#[derive(Debug, Clone)]
pub struct ChangeCheck {
    outcome: ChangeOutcome,
    after: Option<ProjectSnapshot>,
    validations: ValidationRuns,
}

impl ChangeCheck {
    /// A blocked change with the validation `report`, without a state after it.
    fn blocked(report: ValidationReport, validations: ValidationRuns) -> Self {
        Self {
            outcome: ChangeOutcome::blocked(report),
            after: None,
            validations,
        }
    }

    /// The same [`ChangeOutcome`] as [`apply_change`] on a project folder with this state,
    /// with status, report, changed records, Change Entries and Undo/Redo.
    pub fn outcome(&self) -> &ChangeOutcome {
        &self.outcome
    }

    /// The project state with the change, built in memory as if it had been loaded after
    /// applying it; `None` when blocked. The next change of a sequence is checked on it, a
    /// blocked one leaves the state before.
    pub fn after(&self) -> Option<&ProjectSnapshot> {
        self.after.as_ref()
    }

    /// The validations the check took.
    pub fn validations(&self) -> ValidationRuns {
        self.validations
    }

    pub fn into_parts(self) -> (ChangeOutcome, Option<ProjectSnapshot>) {
        (self.outcome, self.after)
    }
}

/// Prüfen ohne Anwenden: checks `change` with the Herkunft `source` on the project state
/// `snapshot` exactly as [`apply_change_from`] does, without writing anything.
///
/// An `Err` means the change is invalid (and was not validated), not that it was blocked.
pub fn check_change(
    snapshot: &ProjectSnapshot,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeCheck, ProjectKernelError> {
    check_change_with_report(snapshot, None, change, source)
}

/// [`check_change`], with the same outcome, for a caller that has a validation `known` of
/// `snapshot` or of an earlier state of the project: only the 3D Objects whose checks depend on
/// what is another since are checked again ([`ValidationReport::after`], #632).
pub fn check_change_with_report(
    snapshot: &ProjectSnapshot,
    known: Option<&ValidationReport>,
    change: &ProjectChange,
    source: &ChangeSource,
) -> Result<ChangeCheck, ProjectKernelError> {
    let description = change.describe();
    let work = description.check(snapshot)?;
    Ok(check_work(snapshot, known, &description, work, source))
}

/// Checks what the change `description` makes of `snapshot`, its `work`: the validation of the
/// state after it, from the validation `known` of an earlier state if there is one, whether it
/// is blocked, the locks and its Change Entries.
fn check_work(
    snapshot: &ProjectSnapshot,
    known: Option<&ValidationReport>,
    description: &ChangeDescription<'_>,
    work: ChangeWork,
    source: &ChangeSource,
) -> ChangeCheck {
    let ChangeWork {
        new_entity_ids,
        changed_records,
    } = work;

    let after = snapshot.with_changes(&changed_records);
    let mut validations = ValidationRuns::default();
    let report = validations.validate(&after, known);
    if description.blocks(snapshot, &report, &mut validations) {
        return ChangeCheck::blocked(report, validations);
    }

    let before_report = OnceCell::new();
    let entries =
        change_summary(snapshot, &before_report, &after, &report, &mut validations).into_entries();
    match source {
        ChangeSource::User => {
            if let Some(error) = locked_object_error(description, snapshot, &after, &entries) {
                return ChangeCheck::blocked(report.with_error(error), validations);
            }
        }
        ChangeSource::Ai { allowed_once } => {
            let locked = locked_for_ai(description, snapshot, &after, &entries, allowed_once);
            if !locked.is_empty() {
                let (locked, errors): (Vec<_>, Vec<_>) = locked.into_iter().unzip();
                let report = errors
                    .into_iter()
                    .fold(report, ValidationReport::with_error);
                let mut check = ChangeCheck::blocked(report, validations);
                check.outcome.locked_for_ai = locked;
                return check;
            }
        }
    }
    let (undo, redo) = undo_and_redo(&changed_records);
    ChangeCheck {
        outcome: ChangeOutcome {
            status: ChangeStatus::Accepted,
            report,
            changed_records,
            new_entity_ids,
            entries,
            undo: Some(undo),
            redo: Some(redo),
            locked_for_ai: Vec::new(),
        },
        after: Some(after),
        validations,
    }
}
