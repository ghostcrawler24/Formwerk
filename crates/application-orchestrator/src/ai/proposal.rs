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
use crate::tool_presets::new_wall_parameters;
use crate::{
    CornerMove, NewWall, ObjectTransform, ParameterSetting, StoreyEntry, WallAdjust, WallChain,
    WallCurve, WallSplit, WallTrim,
};

/// The name of the tool „Änderung vorschlagen“.
pub(crate) const PROPOSE_CHANGE: &str = "propose_change";

/// A change the AI proposes, by its `type`; lengths in metres, angles in degrees.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ProposedChange {
    /// „Wand anlegen“: a new straight wall standing on a Storey. Parameters by the keys of
    /// the wall's parameter list (read_component shows them), e.g. height, thickness,
    /// referenceSide, layerRef.
    CreateWall(NewWall),
    /// „Wände anlegen“: several straight walls in one change, in their order, chained as
    /// `chain` says.
    CreateWalls {
        walls: Vec<NewWall>,
        chain: WallChain,
    },
    /// „Verschieben“: the components `entityIds` move by `offset`, `[dx, dy]` in plan;
    /// their windows and doors go along.
    #[serde(rename_all = "camelCase")]
    MoveObjects {
        entity_ids: Vec<String>,
        offset: [f64; 2],
    },
    /// „Ecke verschieben“: one end of a wall's axis goes to a target point in plan.
    MoveCorner(CornerMove),
    /// „Wand teilen“: a new corner on a wall's axis.
    SplitWall(WallSplit),
    /// „Löschen“: the components `entityIds` with everything hosted in them.
    #[serde(rename_all = "camelCase")]
    DeleteObjects { entity_ids: Vec<String> },
    /// „Einstellungen ändern“: the components `entityIds` get the values of `settings`, by
    /// the keys of their parameter list, e.g. thickness, height, referenceSide.
    #[serde(rename_all = "camelCase")]
    ChangeObjectParameters {
        entity_ids: Vec<String>,
        settings: Vec<ParameterSetting>,
    },
    /// „Schnittpunkt“: the two walls `wallIds` go up to the intersection of their axes and
    /// are connected there.
    #[serde(rename_all = "camelCase")]
    JoinCorners { wall_ids: Vec<String> },
    /// „Bezugsseite umschalten“: each wall goes to its next Reference Side.
    #[serde(rename_all = "camelCase")]
    SwitchReferenceSides { wall_ids: Vec<String> },
    /// „Versetzen“: the wall `wallId` goes `distance` metres across its axis, positive to
    /// its left seen from start to end.
    #[serde(rename_all = "camelCase")]
    OffsetWall { wall_id: String, distance: f64 },
    /// „Auf Geschoss verschieben“ (`copy` false, exactly one Storey) or „Auf Geschoss
    /// kopieren“ (`copy` true, one copy per Storey) of the components `entityIds`.
    #[serde(rename_all = "camelCase")]
    MoveToStoreys {
        entity_ids: Vec<String>,
        storeys: Vec<String>,
        copy: bool,
    },
    /// „Transformieren“: move, rotate, raise or mirror components, or copies of them.
    TransformObjects(ObjectTransform),
    /// „Stutzen“: the part of a straight wall around a point on it is cut off up to the
    /// nearest crossing walls.
    TrimWall(WallTrim),
    /// „Teilen“: the walls `entityIds` are split where the line through the two points of
    /// `line` crosses them.
    #[serde(rename_all = "camelCase")]
    SplitObjects {
        entity_ids: Vec<String>,
        line: [[f64; 2]; 2],
    },
    /// „Kante krümmen“: the wall runs on the arc through its ends and a point.
    CurveWall(WallCurve),
    /// „Anpassen“: straight walls are lengthened or shortened up to a target wall.
    AdjustWalls(WallAdjust),
    /// „Geschosse ändern“: the complete new list of Storeys; one without ID is new, one
    /// missing is deleted.
    ChangeStoreys { storeys: Vec<StoreyEntry> },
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
    /// Its name for the user, the name of its command, e.g. „Wand anlegen“.
    pub(crate) fn title(&self) -> &'static str {
        match self {
            Self::CreateWall(_) => "Wand anlegen",
            Self::CreateWalls { .. } => "Wände anlegen",
            Self::MoveObjects { .. } => "Verschieben",
            Self::MoveCorner(_) => "Ecke verschieben",
            Self::SplitWall(_) => "Wand teilen",
            Self::DeleteObjects { .. } => "Löschen",
            Self::ChangeObjectParameters { .. } => "Einstellungen ändern",
            Self::JoinCorners { .. } => "Schnittpunkt",
            Self::SwitchReferenceSides { .. } => "Bezugsseite ändern",
            Self::OffsetWall { .. } => "Versetzen",
            Self::MoveToStoreys { copy: false, .. } => "Auf Geschoss verschieben",
            Self::MoveToStoreys { copy: true, .. } => "Auf Geschoss kopieren",
            Self::TransformObjects(transform) if transform.copies > 0 => "Kopieren",
            Self::TransformObjects(_) => "Transformieren",
            Self::TrimWall(_) => "Stutzen",
            Self::SplitObjects { .. } => "Teilen",
            Self::CurveWall(_) => "Kante krümmen",
            Self::AdjustWalls(_) => "Anpassen",
            Self::ChangeStoreys { .. } => "Geschosse ändern",
        }
    }

    /// The change of the Project Kernel for it on the project `snapshot`. The parameters of
    /// a new wall fall back like those of „Wand anlegen“ where `snapshot` lacks a reference.
    pub(crate) fn kernel_change(&self, snapshot: &ProjectSnapshot) -> ProjectChange {
        let ids = <[String]>::to_vec;
        match self {
            Self::CreateWall(wall) => ProjectChange::CreateWall(new_wall(snapshot, wall)),
            Self::CreateWalls { walls, chain } => ProjectChange::CreateWalls {
                walls: walls.iter().map(|wall| new_wall(snapshot, wall)).collect(),
                chain: (*chain).into(),
            },
            Self::MoveObjects { entity_ids, offset } => ProjectChange::MoveObjects {
                entity_ids: ids(entity_ids),
                offset: *offset,
            },
            Self::MoveCorner(corner_move) => {
                ProjectChange::MoveCorner(project_kernel::CornerMove {
                    corner: (&corner_move.corner).into(),
                    target: corner_move.target,
                    connections: corner_move.connections.iter().map(Into::into).collect(),
                    bodies: corner_move.bodies.clone(),
                    staying: corner_move.staying.clone(),
                })
            }
            Self::SplitWall(split) => ProjectChange::SplitWall(project_kernel::WallSplit {
                wall_id: split.wall_id.clone(),
                distance: split.distance,
                target: split.target,
                connections: split.connections.iter().map(Into::into).collect(),
            }),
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
            Self::TransformObjects(transform) => {
                ProjectChange::TransformObjects(project_kernel::ObjectTransform {
                    entity_ids: ids(&transform.entity_ids),
                    transformation: transform.transformation.into(),
                    copies: transform.copies,
                })
            }
            Self::TrimWall(trim) => ProjectChange::TrimWall(project_kernel::WallTrim {
                wall_id: trim.wall_id.clone(),
                point: trim.point,
            }),
            Self::SplitObjects { entity_ids, line } => ProjectChange::SplitObjects {
                entity_ids: ids(entity_ids),
                line: *line,
            },
            Self::CurveWall(curve) => ProjectChange::CurveWall(project_kernel::WallCurve {
                wall_id: curve.wall_id.clone(),
                through: curve.through,
            }),
            Self::AdjustWalls(adjust) => ProjectChange::AdjustWalls(project_kernel::WallAdjust {
                wall_ids: ids(&adjust.wall_ids),
                target_wall: adjust.target_wall.clone(),
            }),
            Self::ChangeStoreys { storeys } => ProjectChange::ChangeStoreys(
                storeys
                    .iter()
                    .map(|storey| project_kernel::StoreyEntry {
                        id: storey.id.clone(),
                        name: storey.name.clone(),
                        elevation: storey.elevation,
                        height: storey.height,
                    })
                    .collect(),
            ),
        }
    }
}

/// `wall` for the kernel, its parameters fallen back as for „Wand anlegen“.
fn new_wall(snapshot: &ProjectSnapshot, wall: &NewWall) -> project_kernel::NewWall {
    let (parameters, _) = new_wall_parameters(snapshot, &wall.parameters);
    project_kernel::NewWall {
        base_storey: wall.base_storey.clone(),
        start: wall.start,
        end: wall.end,
        parameters: parameters.into_iter().map(Into::into).collect(),
        connections: (&wall.connections).into(),
    }
}
