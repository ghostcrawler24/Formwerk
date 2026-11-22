//! „Änderung vorschlagen“ (#222): the tool with which the AI proposes a change to the
//! project, offered in Approval and Full Access. A proposal is one of the changes the user
//! makes with a command, with the same input types the UI sends; its JSON Schema comes from
//! those serde/specta types ([`super::schema`]). Nothing else: not AI Access, which only the
//! user changes, nor Wiederherstellen, CAD-Attribute ergänzen, Attribute ändern and the
//! Project Settings.

use ai_provider::AiTool;
use project_kernel::{ProjectChange, ProjectSnapshot};
use serde::Deserialize;
use serde_json::Value;

use super::schema::json_schema;
use crate::{
    CornerMove, NewSlab, NewSlabCutout, NewWall, NewWindow, ObjectTransform, ParameterSetting,
    SlabFromWalls, SlabOutlineEdit, SlabSlopeEdit, StoreyEntry, WallAdjust, WallChain, WallCurve,
    WallSplit, WallTrim,
};

/// The name of the tool „Änderung vorschlagen“.
pub(crate) const PROPOSE_CHANGE: &str = "propose_change";

/// A change the AI proposes, by its `type`; lengths in metres, angles in degrees.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ProposedChange {
    /// „Wand anlegen“: a new straight wall standing on a Storey. Parameters by the keys of
    /// the wall's parameter list (read_component shows them), e.g. height, thickness,
    /// referenceSide, layerRef. Blocked when the new wall breaks a rule of the wall, e.g. a
    /// height or thickness not greater than zero, an axis of length zero or a Storey or
    /// Layer the project lacks.
    CreateWall(NewWall),
    /// „Wände anlegen“: several straight walls in one change, in their order, chained as
    /// `chain` says. Blocked when one of them breaks a rule of the wall, as with
    /// createWall, or a closed chain has fewer than three walls.
    CreateWalls {
        walls: Vec<NewWall>,
        chain: WallChain,
    },
    /// „Verschieben“: the components `entityIds` move by `offset`, `[dx, dy]` in plan;
    /// their windows and doors go along. Blocked when an ID is unknown, a window or door is
    /// moved without its wall or a component has no axis to move.
    #[serde(rename_all = "camelCase")]
    MoveObjects {
        entity_ids: Vec<String>,
        offset: [f64; 2],
    },
    /// „Ecke verschieben“: one end of a wall's axis goes to a target point in plan. Blocked
    /// when the ID is no wall, the wall gets a length of zero, a window or door no longer
    /// touches it or a wall end to connect to does not lie at the target; a window or door
    /// reaching beyond it is allowed.
    MoveCorner(CornerMove),
    /// „Wand teilen“: a new corner on a wall's axis. Blocked when the ID is no straight
    /// wall, the distance is not between its ends, the target lies on the line of the axis,
    /// an opening no longer touches its half or a wall end to connect to does not lie at
    /// the target.
    SplitWall(WallSplit),
    /// „Löschen“: the components `entityIds` with everything hosted in them; walls connected
    /// to a deleted wall lose that connection. Blocked when no ID is given or an ID is no
    /// component of the project.
    #[serde(rename_all = "camelCase")]
    DeleteObjects { entity_ids: Vec<String> },
    /// „Einstellungen ändern“: the components `entityIds` get the values of `settings`, by
    /// the keys of their parameter list, e.g. thickness, height, referenceSide. Blocked when
    /// a component has no parameter list, a key is unknown, a value is of the wrong kind or
    /// outside the bounds of its parameter, or a parameter does not apply afterwards (its
    /// condition, e.g. thickness only without an Assembly).
    #[serde(rename_all = "camelCase")]
    ChangeObjectParameters {
        entity_ids: Vec<String>,
        settings: Vec<ParameterSetting>,
    },
    /// „Schnittpunkt“: the two walls `wallIds` go up to the intersection of their axes and
    /// are connected there. Blocked when they are not exactly two different straight walls
    /// or their axes are parallel.
    #[serde(rename_all = "camelCase")]
    JoinCorners { wall_ids: Vec<String> },
    /// „Bezugsseite umschalten“: each wall goes to its next Reference Side. Blocked when no
    /// wall is given, an ID is no wall or a wall has an axis of length zero.
    #[serde(rename_all = "camelCase")]
    SwitchReferenceSides { wall_ids: Vec<String> },
    /// „Versetzen“: the wall `wallId` goes `distance` metres across its axis, positive to
    /// its left seen from start to end. Blocked when the ID is no wall, the distance is not
    /// finite, the axis has a length of zero or an arc would be offset onto its centre.
    #[serde(rename_all = "camelCase")]
    OffsetWall { wall_id: String, distance: f64 },
    /// „Auf Geschoss verschieben“ (`copy` false, exactly one Storey) or „Auf Geschoss
    /// kopieren“ (`copy` true, one copy per Storey) of the components `entityIds`. Blocked
    /// when an ID or Storey is unknown, a window or door goes without its wall, moving names
    /// not exactly one Storey or a Top Storey has no Storey to go to.
    #[serde(rename_all = "camelCase")]
    MoveToStoreys {
        entity_ids: Vec<String>,
        storeys: Vec<String>,
        copy: bool,
    },
    /// „Transformieren“: move, rotate, raise or mirror components, or copies of them.
    /// Blocked when an ID is unknown, a window or door goes without its wall, a component
    /// has no axis or more than one mirrored copy is asked for.
    TransformObjects(ObjectTransform),
    /// „Stutzen“: the part of a straight wall around a point on it is cut off up to the
    /// nearest crossing walls. Blocked when the ID is no straight wall, the point is not
    /// between its ends, no wall crosses it or a window or door lies in the part cut off.
    TrimWall(WallTrim),
    /// „Teilen“: the walls `entityIds` are split where the line through the two points of
    /// `line` crosses them. Blocked when no ID is given, an ID is no wall, the two points
    /// are the same, the line crosses none of the walls or an opening no longer touches
    /// its part.
    #[serde(rename_all = "camelCase")]
    SplitObjects {
        entity_ids: Vec<String>,
        line: [[f64; 2]; 2],
    },
    /// „Kante krümmen“: the wall runs on the arc through its ends and a point. Blocked when
    /// the ID is no wall, its axis has a length of zero, the point lies on the line of the
    /// axis outside its ends or an opening no longer touches its wall.
    CurveWall(WallCurve),
    /// „Anpassen“: straight walls are lengthened or shortened up to a target wall. Blocked
    /// when no wall is given, the target is among them, an ID is no straight wall or a
    /// window or door no longer touches its wall.
    AdjustWalls(WallAdjust),
    /// „Geschosse ändern“: the complete new list of Storeys; one without ID is new, one
    /// missing is deleted. Blocked when an ID names no Storey, the list is empty, a name is
    /// blank, a height is not greater than zero or a deleted Storey is still the Base or Top
    /// Storey of a component.
    ChangeStoreys { storeys: Vec<StoreyEntry> },
    /// „Fenster anlegen“: a new window in the wall `hostRef`, its point `anchor` (its edge
    /// nearer the start of the axis, its centre or its edge nearer the end) `distance` metres
    /// along the axis from its start. `exteriorSide` is the side of the wall that faces
    /// outside, left or right seen from the start of the axis to its end; in a closed chain
    /// of walls it is the side away from the enclosed area, right where the chain runs
    /// counter-clockwise. Parameters by the keys of the window's parameter list
    /// (describe_type window), e.g. width, height, sillHeight, layerRef and typeRef, a Window
    /// Type of the project; a type the project lacks gives none, a Layer it lacks the first
    /// Layer. Blocked when the host is no wall, a parameter is unknown, of the wrong kind or
    /// outside its bounds, or the window overlaps another opening of the wall or breaks
    /// another rule of the window.
    CreateWindow(NewWindow),
    /// „Decke anlegen“: a new slab on `baseStorey` with the outline `outline`. Parameters by
    /// the keys of the slab's parameter list (read_component shows them), e.g. thickness or
    /// assemblyRef, referenceSide, baseOffset, layerRef; a Layer or Assembly the project lacks
    /// falls back as in the UI. Blocked when the Storey is unknown or the slab breaks a rule
    /// of the slab, e.g. an outline that crosses itself, of fewer than three points or
    /// without area, or a thickness not greater than zero.
    CreateSlab(NewSlab),
    /// „Decke aus Wänden“ (Zauberstab): a new slab on the area round `point` that the walls
    /// of `baseStorey` enclose, its outline along their inside, axes or outside (`edge`);
    /// with `slabId` the area is cut out of that slab instead („Aussparung aus Wänden“).
    /// Parameters as with createSlab, falling back the same. Blocked when the Storey is
    /// unknown, the point lies in a wall or in no area the walls enclose, or the slab breaks
    /// a rule of the slab.
    CreateSlabFromWalls(SlabFromWalls),
    /// „Aussparung anlegen“: the ring of `ring` ([x, y] and bulge per point, in the format of
    /// the outline) is cut out of the slab `slabId`; a ring that overlaps or touches other
    /// cut-outs is merged with them, one that touches the outline becomes an indentation of
    /// it. Blocked when the slab is unknown, the ring lies outside the slab or reaches beyond
    /// its outline, or is no ring the slab may have, e.g. one that crosses itself.
    CreateSlabCutout(NewSlabCutout),
    /// „Umriss bearbeiten“: one operation on the outline or a cut-out of the slab `slabId`
    /// (`ring`: kind outline, or cutout with its `index` from 0), by the `kind` of the
    /// `operation`: insertPoint, movePoint, deletePoint (named after them „Punkt einfügen“,
    /// „Punkt verschieben“, „Punkt löschen“), addPolygon, subtractPolygon, offsetEdge, offsetAll,
    /// curveEdge, setEdgeAngle, setEdgeAngles. Points and edges are counted from 0. Blocked
    /// when the slab lacks the ring, point or edge, the ring would cross itself or lose one of
    /// its last three points.
    EditSlabOutline(SlabOutlineEdit),
    /// „Gefälle setzen“ and its kin: one operation on the slope arrows or the slope dividers
    /// of the slab `slabId`, by the `kind` of the `operation`: set, move, turn, delete (arrows,
    /// `index` counts `slopes` from 0), setDivider, moveDivider, turnDivider, deleteDivider
    /// (Teilungslinien). A slope is a ratio (0.02 is 2 %). Blocked when the slab is unknown,
    /// the index names nothing, the direction has no length, the slope is negative, or the
    /// slopes break a rule of the slab, e.g. slope areas that do not meet. A small slope is a
    /// warning, not a reason to repair.
    EditSlabSlope(SlabSlopeEdit),
}

/// The input of the tool „Änderung vorschlagen“.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProposalInput {
    /// The proposed change.
    pub(crate) change: ProposedChange,
    /// Only for an AI Repair Attempt: the number of the invalid entry this change replaces,
    /// as the result of its proposal named it.
    #[serde(default)]
    pub(crate) replaces: Option<u32>,
}

/// The tool „Änderung vorschlagen“ with its schema.
pub(crate) fn tool() -> AiTool {
    AiTool {
        name: PROPOSE_CHANGE.to_string(),
        description: "Schlägt eine Änderung am Modell vor, wie sie der Nutzer mit einem Befehl \
                      macht; jeder Aufruf ist ein Eintrag des Change Sets. Formwerk prüft den \
                      Eintrag sofort auf dem Stand nach den vorigen gültigen Einträgen und \
                      antwortet mit seiner Nummer und dem Ergebnis. Ist er ungültig, darfst du \
                      genau einmal einen Ersatz vorschlagen (replaces = seine Nummer). \
                      Warnungen sind erlaubt, repariere sie nicht."
            .to_string(),
        input_schema: json_schema::<ProposalInput>(),
    }
}

/// Reads the input of a call of „Änderung vorschlagen“; an error says for the AI what is
/// wrong with it.
pub(crate) fn read(arguments: &Value) -> Result<ProposalInput, String> {
    ProposalInput::deserialize(arguments)
        .map_err(|error| format!("Die Änderung ist nicht lesbar: {error}"))
}

impl ProposedChange {
    /// The change of the Project Kernel for it on the project `snapshot`. The parameters of
    /// a new wall fall back like those of „Wand anlegen“ where `snapshot` lacks a reference.
    /// Its name for the user is the title of the kernel's description of that change
    /// ([`ProjectChange::describe`]), the name of its command, e.g. „Wand anlegen“.
    pub(crate) fn kernel_change(&self, snapshot: &ProjectSnapshot) -> ProjectChange {
        let ids = <[String]>::to_vec;
        match self {
            Self::CreateWall(wall) => ProjectChange::CreateWall(wall.for_kernel(snapshot).0),
            Self::CreateWalls { walls, chain } => ProjectChange::CreateWalls {
                walls: walls
                    .iter()
                    .map(|wall| wall.for_kernel(snapshot).0)
                    .collect(),
                chain: (*chain).into(),
            },
            Self::MoveObjects { entity_ids, offset } => ProjectChange::MoveObjects {
                entity_ids: ids(entity_ids),
                offset: *offset,
            },
            Self::MoveCorner(corner_move) => ProjectChange::MoveCorner(corner_move.into()),
            Self::SplitWall(split) => ProjectChange::SplitWall(split.into()),
            Self::DeleteObjects { entity_ids } => ProjectChange::DeleteObjects(ids(entity_ids)),
            Self::ChangeObjectParameters {
                entity_ids,
                settings,
            } => ProjectChange::ChangeObjectParameters {
                entity_ids: ids(entity_ids),
                settings: settings.iter().cloned().map(Into::into).collect(),
            },
            Self::JoinCorners { wall_ids } => ProjectChange::JoinCorners(ids(wall_ids)),
            Self::SwitchReferenceSides { wall_ids } => {
                ProjectChange::SwitchReferenceSides(ids(wall_ids))
            }
            Self::OffsetWall { wall_id, distance } => ProjectChange::OffsetWall {
                wall_id: wall_id.clone(),
                distance: *distance,
            },
            Self::MoveToStoreys {
                entity_ids,
                storeys,
                copy,
            } => ProjectChange::MoveToStoreys {
                entity_ids: ids(entity_ids),
                storeys: ids(storeys),
                copy: *copy,
            },
            Self::TransformObjects(transform) => ProjectChange::TransformObjects(transform.into()),
            Self::TrimWall(trim) => ProjectChange::TrimWall(trim.into()),
            Self::SplitObjects { entity_ids, line } => ProjectChange::SplitObjects {
                entity_ids: ids(entity_ids),
                line: *line,
            },
            Self::CurveWall(curve) => ProjectChange::CurveWall(curve.into()),
            Self::AdjustWalls(adjust) => ProjectChange::AdjustWalls(adjust.into()),
            Self::ChangeStoreys { storeys } => {
                ProjectChange::ChangeStoreys(storeys.iter().map(Into::into).collect())
            }
            Self::CreateWindow(window) => {
                ProjectChange::CreateWindow(window.for_kernel(snapshot).0)
            }
            Self::CreateSlab(slab) => ProjectChange::CreateSlab(slab.for_kernel(snapshot).0),
            Self::CreateSlabFromWalls(wand) => {
                ProjectChange::CreateSlabFromWalls(wand.for_kernel(snapshot).0)
            }
            Self::CreateSlabCutout(cutout) => ProjectChange::CreateSlabCutout(cutout.for_kernel()),
            Self::EditSlabOutline(edit) => ProjectChange::EditSlabOutline(edit.for_kernel()),
            Self::EditSlabSlope(edit) => ProjectChange::EditSlabSlope(edit.for_kernel()),
        }
    }
}
