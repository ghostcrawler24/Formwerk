//! „Änderung vorschlagen“ (#222): the tool with which the AI proposes a change to the
//! project, offered in Approval and Full Access. A proposal is one of the changes the user
//! makes with a command, with the same input types the UI sends; its JSON Schema comes from
//! those serde/specta types ([`super::schema`]). A field without a command it changes with an
//! AI Patch (`patch.rs`, #513). Nothing else here: not AI Access, which only the
//! user changes, nor Wiederherstellen, CAD-Attribute ergänzen, Attribute ändern (but of
//! Window and Door Types, `changeOpeningTypes`, #434) and the Project Settings.

use ai_provider::AiTool;
use project_kernel::{ProjectChange, ProjectSnapshot};
use serde::Deserialize;
use serde_json::Value;

use super::change_set::{EntryProposal, Proposal};
use super::registry::RegisteredAiTool;
use super::saved_views::{ProposedSavedView, ProposedSavedViewEdit, floor_plan_view_refusal};
use super::schema::json_schema;
use super::view_overrides::{ProposedViewOverride, ProposedViewOverrideReset};
use crate::{
    CadAttributeEdit, CornerMove, MoveIntoBlock, MultiplyOpening, NewDoor, NewSlab, NewSlabCutout,
    NewStair, NewWall, NewWindow, ObjectTransform, OpeningFlip, OpeningMove, OpeningRehost,
    OpeningTypeSave, OpeningTypeValue, ParameterSetting, PartPromotion, SlabFromWalls,
    SlabOutlineEdit, SlabSlopeEdit, StoreyEntry, WalkingLineEdit, WallAdjust, WallChain, WallCurve,
    WallSplit, WallTrim,
};

/// The name of the tool „Änderung vorschlagen“.
const PROPOSE_CHANGE: &str = "propose_change";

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
    /// the keys of their parameter list, e.g. thickness, height, referenceSide. With it a
    /// component goes to another Base Storey (`baseStorey`, the ID of a Storey) and a window
    /// or door to another type (`typeRef`, a Window or Door Type of the project, `null` for
    /// none, keeping the values it had); a value of its type that it is given is overridden
    /// (read_component names its values from the type and those it overrides). Blocked when
    /// a component has no parameter list, a key is unknown, a value is of the wrong kind or
    /// outside the bounds of its parameter, a parameter does not apply afterwards (its
    /// condition, e.g. thickness only without an Assembly) or a component breaks a rule
    /// afterwards, e.g. a window or door that no longer touches its wall; reaching beyond it
    /// is allowed (ADR 0018).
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
    /// between its ends, no wall crosses it or a window or door in the part cut off no
    /// longer touches the wall; reaching beyond it is allowed (ADR 0018).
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
    /// Layer. With `typeRef` every value of the type comes from the type, also one given
    /// beside it; to override one, change it afterwards (changeObjectParameters). The shapes
    /// come by the same parameters: shape segmentalArch with archRise, roundArch or round for
    /// an arched or round window; a corner window with corner true, corner.end (start or end
    /// of the axis, at an L corner) and corner.legWidth, its own leg ending at the crossing of
    /// the axes. Blocked when the host is no wall, a parameter is unknown, of the wrong kind
    /// or outside its bounds, or the window does not touch the wall, overlaps another opening
    /// of it or breaks another rule of the window; reaching beyond the wall is allowed
    /// (ADR 0018).
    CreateWindow(NewWindow),
    /// „Decke anlegen“: a new slab on `baseStorey` with the outline `outline`. Parameters by
    /// the keys of the slab's parameter list (read_component shows them), e.g. thickness or
    /// assemblyRef, referenceSide, baseOffset, layerRef, the pen and Line Type of its contour
    /// (cutContourPen, cutContourLineTypeRef) and its Surfaces (surface for all sides, or
    /// sideSurfaces.top, sideSurfaces.bottom and sideSurfaces.edge); a Layer or Assembly the
    /// project lacks falls back as in the UI. Blocked when the Storey is unknown or the slab breaks a rule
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
    /// „Tür anlegen“: a new door in the wall `hostRef`, its point `anchor` `distance` metres
    /// along the axis from its start, as with createWindow. `hingeSide` is the edge with the
    /// hinge, left the one nearer the start of the axis; `swingSide` the side of the wall the
    /// leaf opens to, left or right seen from the start of the axis to its end, in a closed
    /// chain of walls counter-clockwise right to the outside; the overview names it as
    /// swingDirection and the outside of the wall as exteriorDirection. The door stands on
    /// the top of the slab below it (heightReference slabTop, thresholdHeight 0) as with the
    /// tool; a slab over the room, its top at or above the top of the wall, is none, and
    /// without one the door stands on the foot of the wall. Parameters by the keys of the
    /// door's parameter list (describe_type door), e.g. width, height,
    /// doorKind, leaf.kind, layerRef and typeRef, a Door Type of the project, from which then
    /// every value of the type comes; a type the project lacks gives none, a Layer it lacks
    /// the first Layer. A sliding door has doorKind sliding with slidingKind surface (in front
    /// of the wall, on the side swingSide) or pocket (into the wall, without a swing side, so
    /// its `swingSide` does not count), and no hinge: its `hingeSide` is the direction it
    /// slides to (slideTo). A leaf with panels has leaf.kind panelled. Blocked when the host is no wall, a parameter is unknown, of the wrong kind
    /// or outside its bounds, or the door does not touch the wall, overlaps another opening of
    /// it or breaks another rule of the door; reaching beyond the wall is allowed (ADR 0018).
    CreateDoor(NewDoor),
    /// „Öffnung verschieben“: each window or door of `moves` gets a new centre along its
    /// wall, `centerDistance` metres from the start of the axis; nothing else changes.
    /// Blocked when an ID is no window or door, a centre is not finite or an opening no
    /// longer touches its wall or overlaps another one afterwards; reaching beyond the wall
    /// is allowed (ADR 0018).
    MoveOpenings { moves: Vec<OpeningMove> },
    /// „Öffnung multiplizieren“: `count` copies of the window or door `entityId` along its
    /// wall, each `distance` metres after the one before (negative towards the start of the
    /// axis), each with a new ID. Blocked when the ID is no window or door, there is no copy,
    /// the distance is not finite or a copy does not touch the wall, overlaps another
    /// opening or breaks another rule; reaching beyond the wall is allowed (ADR 0018).
    MultiplyOpening(MultiplyOpening),
    /// „Öffnung in andere Wand verschieben“: the window or door `entityId` goes into the
    /// wall `hostRef` with its centre `centerDistance` metres along its axis and keeps its ID
    /// and values; if the new wall runs against the old one (their axes point apart by more
    /// than a right angle), exteriorSide, hingeSide and swingSide swap. Into the opposite wall
    /// of a room that swaps outside to inside: set the side again with changeObjectParameters.
    /// Blocked when the ID is no window or door, the host no wall, the centre not finite or
    /// the opening does not touch the new wall or overlaps another one of it; reaching beyond
    /// the wall is allowed (ADR 0018).
    RehostOpening(OpeningRehost),
    /// „In Wand einpassen“, only on the user's wish: the windows and doors `entityIds` that
    /// reach beyond their wall are brought into it, the centre shifted into the wall, width
    /// and height shrunk only where shifting does not reach; one that fits stays. Blocked
    /// when no ID is given, an ID is no window or door or an opening overlaps another one
    /// afterwards.
    #[serde(rename_all = "camelCase")]
    FitOpenings { entity_ids: Vec<String> },
    /// „Links/rechts spiegeln“ (`flip` hinge: a door swaps its hinge side, a window mirrors
    /// its division) or „Aufschlag wechseln“ (`flip` swing: a door opens to the other side of
    /// the wall) of the windows and doors `entityIds`; the direction after DIN follows. The
    /// exterior side of a window changes with changeObjectParameters (exteriorSide). Blocked
    /// when an ID is no window or door or the swing of a window is asked for.
    FlipOpenings(OpeningFlip),
    /// „Auf Typ zurücksetzen“: the window or door `entityId` no longer overrides the value
    /// `key` of its type and reads it from the type again. Blocked when the ID is no window
    /// or door, it has no type or the key is no value of a type.
    ResetToType(OpeningTypeValue),
    /// „In Typ übernehmen“: the value `key` of the window or door `entityId` goes into its
    /// type, and every window or door of the type that does not override the value gets it.
    /// Blocked when the ID is no window or door, it has no type, the key is no value of a
    /// type or the value does not apply to the type.
    TakeIntoType(OpeningTypeValue),
    /// „Als Typ speichern“: a new Window or Door Type named `name` with the next code, of the
    /// values of the window or door `entityId`, which then names it and looks as before.
    /// Blocked when the ID is no window or door.
    SaveAsType(OpeningTypeSave),
    /// „Attribute ändern“ of Window and Door Types only (describe_type windowType,
    /// doorType): each edit creates a type (`action` create, `kind` windowType or doorType),
    /// changes values of one by its ID (change) or deletes one (delete; its windows and doors
    /// keep the values they had). A changed value of a type changes every window or door of
    /// the type that does not override it; only the file of the types changes. Blocked when
    /// an edit concerns another kind of CAD Attribute, an ID or key is unknown, a value is of
    /// the wrong kind or outside its bounds, or deleting a type changes a window or door
    /// that is locked.
    ChangeOpeningTypes { edits: Vec<CadAttributeEdit> },
    /// „In Block aufnehmen“ (`hostRef` names the host) or „Aus Block lösen“ (`hostRef` null) of
    /// the Freiformen and Objekte `entityIds`, each with all that sits in it. The host is a
    /// component of any kind, a Block or a Subblock. They become Subblocks without a Storey of
    /// their own, or Blocks on that of their topmost Block; IDs and values stay, the files go
    /// into the folder of the topmost Block or into their own. A window or door goes into
    /// another wall with rehostOpening. Blocked when no ID is given, an ID is no freeform or
    /// genericObject, the host is unknown, is the component itself or sits in it, a component
    /// to take out sits in none, or a host they go into or leave is locked, though its file does
    /// not change.
    MoveIntoBlock(MoveIntoBlock),
    /// „Saved View anlegen“: a new Saved View `name` of the View `viewId` (the overview names the
    /// Views, one per Storey) at the scale 1:`scale`. `settings` gives it a Pen Set, a
    /// Layer-Kombination, an Umbau-Filter or Modellansichtsoptionen (setting combination, by the
    /// ID of the entry in the catalogues), Override-Regeln, a region, a style or own values that
    /// only it has (setting own: the values that change, by the keys of describe_type for the
    /// kind; the others come from what it is shown with); what is left out has the standard. It
    /// shows the model and changes no component. Blocked when the View or an entry is unknown,
    /// the name is blank, the scale is not greater than zero or a value is of the wrong kind.
    CreateSavedView(ProposedSavedView),
    /// „Saved View ändern“: the Saved View `savedViewId` gets the values of `settings`, as with
    /// createSavedView, and keeps every other; its scale is the setting scale, `null` as the `id`
    /// of a combination is the standard again. What is set is saved at once. Blocked when the
    /// Saved View or an entry is unknown, a value is of the wrong kind or it has all of them
    /// already.
    ChangeSavedView(ProposedSavedViewEdit),
    /// „Grundriss-View anlegen“: the floor plan View of the Storey `storeyId`, named after it. A
    /// new Storey gets its View with changeStoreys, so this is only for a Storey the overview
    /// names no View of. Blocked when the Storey is unknown or has its View already.
    #[serde(rename_all = "camelCase")]
    CreateFloorPlanView { storey_id: String },
    /// „Darstellung in View ändern“: draws the components `entityIds` differently in the View
    /// `viewId` and all its Saved Views, in no other View: each gets a View Override with
    /// `settings`, or its own one changes. Only the drawing: visibility, pen, color, fill and
    /// lineTypeRef. A geometry only in one View does not exist; change the component itself, which
    /// every View shows. For all components of a kind take an Override-Regel in a Saved View
    /// instead. Blocked when the View, a component or the Line Type is unknown, a component is on
    /// another Storey than the View shows, a field is another one or its value of the wrong kind,
    /// or a component is locked for the AI or on a locked Layer.
    SetViewOverride(ProposedViewOverride),
    /// „Darstellung in View zurücksetzen“: removes the View Overrides of the components
    /// `entityIds` in the View `viewId` (the overview names them there), which are then drawn as
    /// in every other View. To remove only one field, use setViewOverride with `null` as its value.
    /// Blocked when the View or an ID is unknown, none of the components has a View Override there,
    /// or a component is locked for the AI or on a locked Layer.
    ResetViewOverrides(ProposedViewOverrideReset),
    /// „Treppe anlegen“: a new stair from `baseStorey` up to the higher Storey `topStorey` along
    /// `walkingLine`, its points [x, y] from the Antritt at the bottom to the Austritt at the top;
    /// every corner of it is a landing. The kernel computes the risers from the height between
    /// the Storeys and the going from the length of the line: 2.8 m up need 16 risers of 0.175 m
    /// and so 15 treads, with the usual 0.28 m a straight line of 4.2 m. Parameters by the keys of
    /// the stair's parameter list (describe_type stair), e.g. width, walkingLineSide, riserMode,
    /// construction, tread.materialRef, handrail.enabled or layerRef; what you leave out gets its
    /// usual value. One that applies only with another needs that one too, e.g. stepRule
    /// riserMode stepRule and stringer.height construction stringer. A Layer the project lacks
    /// gives the first Layer, a Building Material it lacks none. Blocked when a Storey is unknown
    /// or topStorey not higher, a parameter is unknown, computed, of the wrong kind or outside
    /// its bounds, or the line has no room for the landings and treads. The hole in the slab above is a command of its own
    /// (createSlabCutout).
    CreateStair(NewStair),
    /// „Lauflinie bearbeiten“: one operation on the Walking Line of the stair `stairId`, by the
    /// `kind` of the `operation`: insertPoint (a new corner at `point` on the piece `segment`),
    /// movePoint (point `index` goes to `to`) and deletePoint (point `index` goes), named after
    /// them „Knick einfügen“, „Punkt der Lauflinie verschieben“, „Knick löschen“. Points and
    /// pieces are counted from 0 from the Antritt; piece i runs from point i to point i + 1. The
    /// width and the other values stay (changeObjectParameters changes them), risers, going and
    /// landings follow. Blocked when it is no stair, the line lacks the point or piece or would
    /// lose one of its last two points, or it then has no room for the landings and treads.
    EditWalkingLine(WalkingLineEdit),
    /// „Detail fördern“ (Promotion): the detail `part` of the window or door `entityId` becomes
    /// a Subblock of the kind part with an ID and a file of its own; the answer names the ID,
    /// e.g. part-001, for the entries after it. It looks the same. Only to name the detail or
    /// to put something into it: its values change with changeObjectParameters anyway. Blocked
    /// when the ID is no window or door, it has no such detail (e.g. a sill that is off), the
    /// detail is promoted already or the window or door is locked.
    PromotePart(PartPromotion),
    /// „Detail zurücknehmen“: the part `entityId` (its ID, e.g. part-001) goes back into its
    /// window or door with its values; its ID never comes back. Blocked when the ID is no part,
    /// a component still sits in it or its window or door is locked.
    #[serde(rename_all = "camelCase")]
    DemotePart { entity_id: String },
}

/// The input of the tool „Änderung vorschlagen“.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProposalInput {
    /// The proposed change.
    pub(crate) change: ProposedChange,
    /// Only for an AI Repair Attempt: the number of the invalid or locked entry this change
    /// replaces, as the result of its proposal named it.
    #[serde(default)]
    pub(crate) replaces: Option<u32>,
}

/// „Änderung vorschlagen“ for the AI Command Registry: each call is an entry of the AI Change
/// Set of the order, whose summary stands for it in the chat.
pub(super) fn registered() -> RegisteredAiTool {
    RegisteredAiTool::own_writing(tool(), |writes, orchestrator, call| {
        (writes.set.propose(orchestrator, call, read), None)
    })
}

/// The tool „Änderung vorschlagen“ with its schema.
fn tool() -> AiTool {
    AiTool {
        name: PROPOSE_CHANGE.to_string(),
        description: "Schlägt eine Änderung am Modell vor, wie sie der Nutzer mit einem Befehl \
                      macht; jeder Aufruf ist ein Eintrag des Change Sets. Formwerk prüft den \
                      Eintrag sofort auf dem Stand nach den vorigen gültigen Einträgen und \
                      antwortet mit seiner Nummer und dem Ergebnis. Ist er ungültig, darfst du \
                      genau einmal einen Ersatz vorschlagen (replaces = seine Nummer). \
                      Ist er blockiert, weil Bauteile für die KI gesperrt sind, darf der eine \
                      Ersatz nur dieselbe Änderung für dieselben Bauteile ohne die gesperrten \
                      sein; die Antwort sagt, ob er möglich ist. Warnungen sind erlaubt, \
                      repariere sie nicht."
            .to_string(),
        input_schema: json_schema::<ProposalInput>(),
    }
}

/// Reads the input of a call of „Änderung vorschlagen“; an error says for the AI what is
/// wrong with it.
pub(crate) fn read(arguments: &Value) -> Result<Proposal, String> {
    let input = ProposalInput::deserialize(arguments)
        .map_err(|error| format!("Die Änderung ist nicht lesbar: {error}"))?;
    Ok(Proposal {
        proposal: EntryProposal::Command {
            change: Box::new(input.change),
            input: arguments["change"].clone(),
        },
        replaces: input.replaces,
    })
}

impl ProposedChange {
    /// The notice of the parameters of a new component that fell back where the project
    /// `snapshot` lacks a reference (e.g. a Layer), as the UI gives it after the same command;
    /// of several walls the first, once. `None` for the other changes.
    pub(crate) fn notice(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        match self {
            Self::CreateWall(wall) => wall.for_kernel(snapshot).1,
            Self::CreateWalls { walls, .. } => {
                walls.iter().find_map(|wall| wall.for_kernel(snapshot).1)
            }
            Self::CreateWindow(window) => window.for_kernel(snapshot).1,
            Self::CreateSlab(slab) => slab.for_kernel(snapshot).1,
            Self::CreateSlabFromWalls(slab_from_walls) => slab_from_walls.for_kernel(snapshot).1,
            Self::CreateDoor(door) => door.for_kernel(snapshot).1,
            Self::CreateStair(stair) => stair.for_kernel(snapshot).1,
            _ => None,
        }
    }

    /// Why the project `snapshot` cannot have it, in German and with the entries there are, for
    /// what is refused before the kernel checks it; `None` leaves it to the kernel.
    pub(crate) fn refusal(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        match self {
            Self::CreateSavedView(saved_view) => saved_view.refusal(snapshot),
            Self::ChangeSavedView(edit) => edit.refusal(snapshot),
            Self::CreateFloorPlanView { storey_id } => floor_plan_view_refusal(snapshot, storey_id),
            Self::SetViewOverride(setting) => setting.refusal(snapshot),
            Self::ResetViewOverrides(reset) => reset.refusal(snapshot),
            _ => None,
        }
    }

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
            Self::CreateSlabFromWalls(slab_from_walls) => {
                ProjectChange::CreateSlabFromWalls(slab_from_walls.for_kernel(snapshot).0)
            }
            Self::CreateSlabCutout(cutout) => ProjectChange::CreateSlabCutout(cutout.for_kernel()),
            Self::EditSlabOutline(edit) => ProjectChange::EditSlabOutline(edit.for_kernel()),
            Self::EditSlabSlope(edit) => ProjectChange::EditSlabSlope(edit.for_kernel()),
            Self::CreateDoor(door) => ProjectChange::CreateDoor(door.for_kernel(snapshot).0),
            Self::MoveOpenings { moves } => {
                ProjectChange::MoveOpenings(moves.iter().map(Into::into).collect())
            }
            Self::MultiplyOpening(multiply) => ProjectChange::MultiplyOpening(multiply.into()),
            Self::RehostOpening(rehost) => ProjectChange::RehostOpening(rehost.into()),
            Self::FitOpenings { entity_ids } => ProjectChange::FitOpenings(ids(entity_ids)),
            Self::FlipOpenings(flip) => ProjectChange::FlipOpenings(flip.into()),
            Self::ResetToType(value) => ProjectChange::ResetToType(value.into()),
            Self::TakeIntoType(value) => ProjectChange::TakeIntoType(value.into()),
            Self::SaveAsType(save) => ProjectChange::SaveAsType(save.into()),
            Self::ChangeOpeningTypes { edits } => {
                ProjectChange::ChangeOpeningTypes(edits.iter().map(Into::into).collect())
            }
            Self::MoveIntoBlock(change) => ProjectChange::MoveIntoBlock(change.into()),
            Self::CreateSavedView(saved_view) => saved_view.for_kernel(snapshot),
            Self::ChangeSavedView(edit) => edit.for_kernel(snapshot),
            Self::CreateFloorPlanView { storey_id } => {
                ProjectChange::CreateFloorPlanView(storey_id.clone())
            }
            Self::SetViewOverride(setting) => setting.for_kernel(),
            Self::ResetViewOverrides(reset) => reset.for_kernel(),
            Self::CreateStair(stair) => ProjectChange::CreateStair(stair.for_kernel(snapshot).0),
            Self::EditWalkingLine(edit) => ProjectChange::EditWalkingLine(edit.for_kernel()),
            Self::PromotePart(promotion) => ProjectChange::PromotePart(promotion.into()),
            Self::DemotePart { entity_id } => ProjectChange::DemotePart(entity_id.clone()),
        }
    }
}
