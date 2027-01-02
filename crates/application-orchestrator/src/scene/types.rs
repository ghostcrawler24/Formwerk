//! The data types of the scene as the UI gets them (`BackendClient`): the scene of a
//! Storey and of all Storeys, its meshes, walls and Surfaces, the floor plan's cut
//! polygons, outlines and lines with the tables of the Hatch Patterns, pens and Line Types
//! they are drawn with, and the geometry hints.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ai::AiProposed;
use crate::{AiAccess, OutlinePoint, WallSide};

/// The display meshes of the walls whose Base Storey is one Storey, and the Surfaces they
/// use.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreyScene {
    /// ID of the Storey.
    pub storey_id: String,
    /// Every component the floor plan shows (#667), in the order it draws them: to select them, for
    /// their locks and the lists, also where the floor plan or the bodies are not computed yet. A
    /// component the engine is known to reject is missing, like its meshes, except a window or door.
    pub parts: Vec<ScenePart>,
    /// One display mesh per layer of each wall of the Storey with typed wall parameters,
    /// in the order of the project's 3D Objects and then of the layers. A wall the engine
    /// rejects is missing here and stands in the geometry hints instead.
    pub meshes: Vec<SceneMesh>,
    /// The data of each wall of the Storey with typed wall parameters that the tools and
    /// the hotspots of the viewport (body, end points of the axis, long edges) work with,
    /// e.g. to snap to a wall end, in the order of the project's 3D Objects; also of a wall
    /// the engine rejects.
    pub walls: Vec<SceneWall>,
    /// The Surfaces the meshes and their groups name, each once, in the order of their
    /// first mesh.
    pub surfaces: Vec<SceneSurface>,
    /// The floor plan's cut areas that have a fill: those of the walls with a mesh that the
    /// cut plane, 1.10 m above the Storey's elevation, cuts and whose Building Material has
    /// a cut fill, in the order of the walls and of their areas. An area without Building
    /// Material has only its outline.
    pub cut_polygons: Vec<SceneCutPolygon>,
    /// The floor plan's outlines: of every cut area of a wall with a mesh (`cut`) and of
    /// every wall with a mesh below the cut plane (`view`), in the order of the walls. A wall
    /// above the cut plane has none.
    pub outlines: Vec<SceneOutline>,
    /// The Hatch Patterns the cut polygons name, each once, in the order of first use.
    pub hatch_patterns: Vec<SceneHatchPattern>,
    /// The pens the cut polygons and outlines name that the Pen Set has, by number.
    pub pens: Vec<ScenePen>,
    /// The floor plan's lines, each with its kind: of every wall with outlines its contour,
    /// the boundaries between its layers and the ends of its layers at a free end, or its
    /// view line, in the order of the walls. They run along the outlines and draw the same.
    pub lines: Vec<SceneLine>,
    /// The Line Types the lines name, each once, in the order of first use (#178).
    pub line_types: Vec<SceneLineType>,
    /// ID of the Pen Set whose pens `pens` are: the one the view of the floor plan
    /// is shown with, else the first of the project (#185); `null` without a Pen Set and for own
    /// values of a Saved View (#594). Optional in
    /// TypeScript, so that a scene without it is drawn with the first.
    #[specta(optional)]
    pub pen_set_id: Option<String>,
    /// The data of each slab of the Storey with typed slab parameters (#303), in the order
    /// of the project's 3D Objects; also of a slab the engine rejects. Their meshes stand in
    /// `meshes`, their contours in `outlines` and `lines`. Optional in TypeScript, so that a
    /// scene without it has no slabs; the core always sends it.
    #[specta(optional)]
    pub slabs: Option<Vec<SceneSlab>>,
    /// The colour and the fill of each component of the Storey that is not drawn in the colour of
    /// its pens or whose cut is filled: from a Pen Set that colours by the Renovation Status
    /// (#327, „Umbau“), from the Umbau-Filter (#587) and from the Override-Regeln (#590), see
    /// `scene/appearance.rs`. The floor plan draws the contour, the
    /// lines and the foreground of the hatch of such a component in that colour (widths and
    /// Line Types stay). Another pen or Line Type of a component stands in its pieces
    /// themselves. Optional in TypeScript; left out (`None`) when there is no such component.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub appearances: Option<Vec<SceneAppearance>>,
    /// The windows and doors of the Storey with typed opening parameters (#331), those
    /// whose wall stands on it, in the order of the project's 3D Objects. Their holes stand
    /// in the meshes and the floor plan of their walls, also of one on a hidden Layer, which
    /// is missing here. Optional in TypeScript, so that a scene without it has no openings;
    /// the core always sends it.
    #[specta(optional)]
    pub openings: Option<Vec<SceneOpening>>,
    /// The stairs that stand on the Storey with typed stair parameters (#609), in the order of
    /// the project's 3D Objects. Their meshes stand in `meshes`, their runs and landings in
    /// `outlines`. Optional in TypeScript, so that a scene without it has no stairs; the core
    /// always sends it.
    #[specta(optional)]
    pub stairs: Option<Vec<SceneStair>>,
    /// The Plan Key of each component the floor plan shows (#624), in the order it draws them,
    /// also of one without pieces, e.g. a wall above the cut plane. Optional in TypeScript, so
    /// that a scene without it is drawn anew each time; the core always sends it.
    #[specta(optional)]
    pub plan_keys: Option<Vec<ScenePlanKey>>,
}

impl StoreyScene {
    /// The scene of the Storey `storey_id` with nothing on it.
    pub(crate) fn empty(storey_id: &str) -> Self {
        Self {
            storey_id: storey_id.to_string(),
            parts: Vec::new(),
            meshes: Vec::new(),
            walls: Vec::new(),
            surfaces: Vec::new(),
            cut_polygons: Vec::new(),
            outlines: Vec::new(),
            hatch_patterns: Vec::new(),
            pens: Vec::new(),
            lines: Vec::new(),
            line_types: Vec::new(),
            pen_set_id: None,
            slabs: None,
            appearances: None,
            openings: None,
            stairs: None,
            plan_keys: None,
        }
    }
}

/// A component a floor plan shows, whether its body is built yet or not (#667).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScenePart {
    /// ID of the component's 3D Object.
    pub entity_id: String,
    /// Whether its Layer is locked (#171).
    pub locked: bool,
    /// Whether the AI may change it (#225).
    pub ai_access: AiAccess,
}

/// The Plan Key of a component in the floor plan of a Storey (#624).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScenePlanKey {
    /// ID of the component's 3D Object.
    pub entity_id: String,
    /// The same key means the same floor plan of the component, in every scene, form and
    /// Darstellung (#666, ADR 0024) together: its cut polygons, outlines and lines, the entries of
    /// the Hatch Patterns, pens and Line Types they name, and the colour and the fill the scene
    /// gives it in `appearances`. It changes with any of them and with nothing else; no two
    /// components share one.
    pub plan_key: String,
    /// The same key means the same `cutPolygons`, `outlines` and `lines` of the component,
    /// whatever the pens, Hatch Patterns and Line Types they name look like (#666): a
    /// [`DisplayChange`](crate::DisplayChange) names pieces the UI has already by it. Optional in
    /// TypeScript, like `geometryKey`.
    #[specta(optional)]
    pub pieces_key: Option<String>,
    /// The Plan-Geometrie-Schlüssel (#662, ADR 0024): the same key means the same form, whatever
    /// pens, Hatch Patterns, Line Types and colours draw it. `BackendClient.meshes` gives under it
    /// the triangles of the component's `cutPolygons` and `outlines`. Optional in TypeScript, for
    /// a scene that names none; the core always sends it.
    #[specta(optional)]
    pub geometry_key: Option<String>,
}

/// The scene of an open Saved View (#583): the Storey of its View, drawn as it is shown.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ViewScene {
    /// ID of the Saved View, e.g. `saved-view-001`.
    pub view_id: String,
    pub scene: StoreyScene,
    /// The scene of the Storey directly below it as this view shows its own, e.g. with its Pen
    /// Set, the Layers of its Layer Combination (#599) and its Umbau-Filter (#593), without the
    /// View Overrides of the Storey below (#591), for what shows through; left out where that is
    /// the one of `scenes`, and for the lowest Storey.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub scene_below: Option<StoreyScene>,
}

/// What shows through the floor plan of a Storey: the Storey directly below it, as that floor plan
/// shows its own.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneBelow {
    /// ID of the Storey whose floor plan it shows through.
    pub storey_id: String,
    /// The scene of the Storey below.
    pub scene: StoreyScene,
}

/// Which kind of opening: a window or a door.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OpeningKind {
    Window,
    Door,
}

/// A direction in which an opening reaches beyond its wall (ADR 0018): above its top, below
/// its bottom, before the start or past the end of its axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum Protrusion {
    Top,
    Bottom,
    Start,
    End,
}

impl From<project_kernel::Protrusion> for Protrusion {
    fn from(direction: project_kernel::Protrusion) -> Self {
        match direction {
            project_kernel::Protrusion::Top => Self::Top,
            project_kernel::Protrusion::Bottom => Self::Bottom,
            project_kernel::Protrusion::Start => Self::Start,
            project_kernel::Protrusion::End => Self::End,
        }
    }
}

/// A window or door of a Storey's scene (#331): where it sits in its wall, as the tools work
/// with it, e.g. to refuse a window over another one.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneOpening {
    /// ID of the opening's 3D Object.
    pub entity_id: String,
    /// ID of the wall that hosts it.
    pub host_id: String,
    pub kind: OpeningKind,
    /// Distance of its centre along the axis of the wall from its start (metres).
    pub center_distance: f64,
    /// Width of the rough opening (metres).
    pub width: f64,
    /// Height of its bottom above the floor of the wall, the z of its axis (metres).
    pub bottom: f64,
    /// Height of its top above the floor of the wall (metres).
    pub top: f64,
    /// Its two ends on the axis of the wall in plan, `[x, y]`, the one nearer the start
    /// first; in an arc wall on the arc, the opening flat on their chord.
    pub ends: [[f64; 2]; 2],
    /// The side of the wall that faces outside, of a window; `null` for a door.
    pub exterior_side: Option<WallSide>,
    /// The edge with the hinge of a door (#335): `left` the one nearer the start of the axis,
    /// `right` the one nearer its end. Left out for a window.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub hinge_side: Option<WallSide>,
    /// The side of the wall the leaf of a door opens to (#335). Left out for a window.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub swing_side: Option<WallSide>,
    /// The directions in which its rough opening reaches beyond its wall, in the order top,
    /// bottom, start, end (ADR 0018): a derived value, no Validation Error or Warning, which
    /// the settings dialog notes. Left out (`None`) while it lies whole in its wall.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub protrudes: Option<Vec<Protrusion>>,
    /// Whether its Layer is locked (#171).
    pub locked: bool,
    /// Whether the AI may change it (#225).
    pub ai_access: AiAccess,
    /// Its reveal (#343); left out (`None`) for a straight one without rebate and wrapped
    /// layer, so that an opening without it has a straight reveal.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub reveal: Option<SceneReveal>,
    /// The corner of a corner window (#440): its partner wall and its second leg there. Left
    /// out (`None`) for any other window and a door, and for a corner window without its L
    /// corner (a Validation Error).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub corner: Option<SceneCorner>,
    /// The shape of an arched or round window (#439): `segmentalArch`, `roundArch` or
    /// `round`. Left out (`None`) for a rectangle; `top` is the crown of its arch.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub shape: Option<String>,
    /// How far the arch of an arched window rises above its springline (metres): `archRise`
    /// of a segmental arch, half the width of a round arch. Left out for any other shape.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub arch_rise: Option<f64>,
}

/// The corner of a corner window of the scene (#440), for its tool and its settings: the
/// partner wall, computed from the L corner at `end`, and the second leg in it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneCorner {
    /// ID of the partner wall.
    pub partner_id: String,
    /// The end of the axis of the window's wall at which the corner lies (`corner.end`).
    pub end: WallEnd,
    /// Width of the second leg along the axis of the partner wall (metres).
    pub leg_width: f64,
    /// The two ends of the second leg on the axis of the partner wall in plan, `[x, y]`, the
    /// one nearer its start first; one of them is the crossing of the axes.
    pub leg_ends: [[f64; 2]; 2],
    /// Width of the corner post (Eckpfosten); left out for a corner all of glass.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub post_width: Option<f64>,
}

/// The reveal of a [`SceneOpening`] (#343), with the values of `parameters.reveal`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneReveal {
    /// Angle of the sides inside the middle of the wall (degrees).
    pub interior_angle: f64,
    /// Angle of the sides outside the middle of the wall (degrees).
    pub exterior_angle: f64,
    /// Angle of the head inside the middle of the wall (degrees).
    pub head_angle: f64,
    /// Angle of the sill inside the middle of the wall (degrees).
    pub sill_angle: f64,
    /// How far the outer layer stands into the hole (metres).
    pub rebate_depth: f64,
    /// The layer wrapped round into the reveal, from 1 at the left face as in the record;
    /// `null` for none.
    pub wrap_layer: Option<u32>,
}

impl SceneOpening {
    /// This opening, locked if its ID is among `locked`.
    pub(super) fn with_lock(self, locked: &BTreeSet<String>) -> Self {
        Self {
            locked: locked.contains(&self.entity_id),
            ..self
        }
    }

    /// This opening, locked for the AI if its ID is among `locked_for_ai` (#225).
    pub(super) fn with_ai_access(self, locked_for_ai: &BTreeSet<String>) -> Self {
        Self {
            ai_access: AiAccess::locked_if(locked_for_ai.contains(&self.entity_id)),
            ..self
        }
    }
}

/// How the floor plan draws a component beside what its pieces say (#587).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneAppearance {
    /// ID of the component's 3D Object.
    pub entity_id: String,
    /// Colour as `#rrggbb`; left out, the colours are those of the pens.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub color: Option<String>,
    /// Colour as `#rrggbb` that fills the areas of the component's `cutPolygons` in the place of
    /// their hatch (#590); left out, they are hatched.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub fill: Option<String>,
}

/// A slab of a Storey's scene (#303): its outline and its heights, as the tools and, later,
/// the hotspots of the viewport work with them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneSlab {
    /// ID of the slab's 3D Object.
    pub entity_id: String,
    /// The outline in plan, a closed ring of points with the bulge of the piece to the next
    /// one (ADR 0013).
    pub outline: Vec<OutlinePoint>,
    /// The cut-outs (#307), rings like the outline inside it, each a hole through all layers;
    /// left out (`None`) when there are none, so that a slab without it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub cutouts: Option<Vec<Vec<OutlinePoint>>>,
    /// Total thickness (metres).
    pub thickness: f64,
    /// Height of the top face (metres): the elevation of the Base Storey plus the slab's
    /// offset, as the Project Kernel derives it.
    pub top: f64,
    /// Whether the slab's Layer is locked (#171). Optional in TypeScript, so that a slab
    /// without it is open.
    #[specta(optional)]
    pub locked: bool,
    /// Whether the AI may change the slab (#225). Optional in TypeScript, so that a slab
    /// without it is free.
    #[specta(optional)]
    pub ai_access: AiAccess,
    /// The slope arrows (#314), in the order of `parameters.slopes`, as far as the slab may
    /// have them; left out (`None`) when there are none, so that a slab without it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub slopes: Option<Vec<SceneSlope>>,
    /// The slope dividers (#315), in the order of `parameters.slopeDividers`; left out
    /// (`None`) when there are none, so that a slab without it has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub slope_dividers: Option<Vec<SceneSlopeDivider>>,
}

/// A slope divider of a slab (#315), a ridge or a valley between two slope areas, as the
/// floor plan shows it and the Edit Actions at the line change it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneSlopeDivider {
    /// One end in plan, `[x, y]` in metres.
    pub from: [f64; 2],
    /// The other end in plan, `[x, y]` in metres.
    pub to: [f64; 2],
}

/// A slope arrow of a slab (#314), as the floor plan shows it and the Edit Actions at the
/// arrow change it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneSlope {
    /// Start of the arrow in plan, `[x, y]` in metres.
    pub start: [f64; 2],
    /// The way the slab falls, of unit length.
    pub direction: [f64; 2],
    /// The slope as a ratio of height to length (0.02 is 2 %).
    pub slope: f64,
    /// The number of the layer in slope from the top (1 the topmost); left out for the whole
    /// slab.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub layer: Option<u32>,
}

impl SceneSlab {
    /// This slab, locked if its ID is among `locked`.
    pub(super) fn with_lock(self, locked: &BTreeSet<String>) -> Self {
        Self {
            locked: locked.contains(&self.entity_id),
            ..self
        }
    }

    /// This slab, locked for the AI if its ID is among `locked_for_ai` (#225).
    pub(super) fn with_ai_access(self, locked_for_ai: &BTreeSet<String>) -> Self {
        Self {
            ai_access: AiAccess::locked_if(locked_for_ai.contains(&self.entity_id)),
            ..self
        }
    }
}

/// What the layout of a stair is made from beside its Walking Line (#610), as the kernel reads it
/// from the parameters and the Storeys of the stair (`StairShape`); lengths in metres.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneStairShape {
    /// Its form (`parameters.form`), e.g. `landing`.
    pub form: String,
    /// How a spiral stair turns, `null` of any other form (#611).
    pub spiral: Option<SceneStairSpiral>,
    /// Where the Walking Line lies in the run, seen upwards: `center`, `left` or `right`.
    pub walking_line_side: String,
    /// The width of its runs and landings.
    pub width: f64,
    /// The heights above the project zero at which it begins and ends.
    pub base: f64,
    pub top: f64,
    /// The length of its landings, `null` for that of the standard.
    pub landing_length: Option<f64>,
    pub rise: SceneStairRise,
    /// Its number of risers where it overrides the computed one, else `null`.
    pub riser_count: Option<u32>,
    /// Its going where it overrides the computed one, else `null`.
    pub going: Option<f64>,
}

/// How a spiral stair turns round its column (`parameters.spiral`).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneStairSpiral {
    /// Its way seen upwards: `left` or `right`.
    pub turn: String,
    /// From the first to the last riser, in degrees.
    pub angle: f64,
}

/// What the number of risers of a stair follows from: a target riser or the step rule, with its
/// length in metres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SceneStairRise {
    TargetRiser { length: f64 },
    StepRule { length: f64 },
}

/// A stair of a Storey's scene (#609), as the tools work with it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneStair {
    /// ID of the stair's 3D Object.
    pub entity_id: String,
    /// The Walking Line in plan as drawn (`placement.walkingLine`), `[x, y]` in metres: from the
    /// Antritt at the bottom to the Austritt at the top; of a spiral stair the Antritt and the
    /// centre.
    pub walking_line: Vec<[f64; 2]>,
    /// What decides its layout beside the Walking Line, for the preview while the Pet Palette
    /// changes the line or the width (#610).
    pub shape: SceneStairShape,
    /// Whether the stair's Layer is locked (#171). Optional in TypeScript, so that a stair
    /// without it is open.
    #[specta(optional)]
    pub locked: bool,
    /// Whether the AI may change the stair (#225). Optional in TypeScript, so that a stair
    /// without it is free.
    #[specta(optional)]
    pub ai_access: AiAccess,
}

impl SceneStair {
    /// This stair, locked if its ID is among `locked`.
    pub(super) fn with_lock(self, locked: &BTreeSet<String>) -> Self {
        Self {
            locked: locked.contains(&self.entity_id),
            ..self
        }
    }

    /// This stair, locked for the AI if its ID is among `locked_for_ai` (#225).
    pub(super) fn with_ai_access(self, locked_for_ai: &BTreeSet<String>) -> Self {
        Self {
            ai_access: AiAccess::locked_if(locked_for_ai.contains(&self.entity_id)),
            ..self
        }
    }
}

/// A line of the floor plan, drawn with a pen.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneLine {
    /// ID of the 3D Object of the wall or slab.
    pub entity_id: String,
    /// The polyline, `[x, y]` in metres, from its first point to its last; arcs split into
    /// chords no farther than 1 mm from them. A closed line repeats its first point at the
    /// end.
    pub points: Vec<[f64; 2]>,
    /// Pen number: the `cutContourPen` of the wall or slab (#471), 1 without one (see `pens`)
    /// and for the slope arrows and slope dividers of a slab; for a boundary or
    /// an end line that of its layer (#180), the wall's `boundaryPen` or the layer's
    /// `boundaryPen` or `endPen` in the Assembly, else the contour pen.
    pub pen: u32,
    /// What the line shows of the wall.
    pub kind: LineKind,
    /// Index of the layer, counted from 0 at the wall's left face: for a boundary the layer
    /// before it, for an end line its layer; `null` for contour and view lines.
    pub layer: Option<u32>,
    /// ID of the Line Type (see `lineTypes`): for contour and view lines the
    /// `cutContourLineTypeRef` of the wall (#178) or slab (#471, not for its slope arrows and
    /// slope dividers), for a boundary the wall's or its layer's
    /// `boundaryLineTypeRef`, for an end line its layer's `endLineTypeRef` (#180); `null` for
    /// a solid line, also for one whose Line Type does not exist or is unreadable.
    pub line_type: Option<String>,
}

/// A Line Type (CAD Attribute) as the floor plan draws it (#178).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneLineType {
    /// ID of the Line Type.
    pub id: String,
    /// Solid or dashed.
    pub kind: LineTypeKind,
    /// The dashes, each with the gap after it, repeated along the line; none for a solid
    /// line.
    pub dashes: Vec<SceneDash>,
    /// Whether the lengths are millimetres on paper or metres in the model.
    pub scale: LineTypeScale,
}

/// Whether a Line Type draws a solid line or one of dashes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LineTypeKind {
    /// An unbroken line.
    Solid,
    /// Dashes and gaps, repeated along the line from its first point.
    Dashed,
}

/// What the lengths of a Line Type are measured in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LineTypeScale {
    /// Millimetres on paper at the scale of the floor plan.
    Paper,
    /// Metres in the model: the dashes have their true length.
    Model,
}

/// A dash of a Line Type and the gap after it, in the Line Type's scale.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneDash {
    pub dash: f64,
    pub gap: f64,
}

/// What a line of the floor plan shows of a wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum LineKind {
    /// A piece of the outline of the cut wall, at its faces and at its joints (Kontur).
    Contour,
    /// The boundary between a layer and the next one where both are cut (Schichtlinie);
    /// none between neighbouring layers of the same Building Material.
    Boundary,
    /// The end of a layer at a free end of the wall (Endlinie); none at an end cut against
    /// an L corner or a T joint.
    End,
    /// The outline of a wall below the cut plane, seen from above (Ansichtslinie).
    View,
    /// A line of the symbol of a component, neither cut nor seen (Symbollinie): the opened
    /// leaf of a door and its swing arc (#335).
    Symbol,
}

/// A cut area of a wall in the floor plan with its fill: one layer, or neighbouring layers
/// of the same Building Material, which show without a line between them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneCutPolygon {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// Indices of the layers, counted from 0 at the wall's left face.
    pub layers: Vec<u32>,
    /// The closed polygon, `[x, y]` in metres, its corners without repeating the first;
    /// arcs split into chords no farther than 1 mm from them.
    pub points: Vec<[f64; 2]>,
    /// ID of the Hatch Pattern of the Building Material's cut (see `hatchPatterns`).
    pub hatch_pattern_id: String,
    /// Pen number of the pattern's lines or solid fill (see `pens`).
    pub foreground_pen: u32,
    /// Pen number of the fill behind the pattern; `null` for a transparent background.
    pub background_pen: Option<u32>,
    /// How the pattern lies in plan: the wall's `hatchOrientation` (#182), at a wall with
    /// Assembly that of its (first) layer in the Assembly (#195).
    pub hatch_orientation: SceneHatchOrientation,
}

/// The orientation of a hatch in plan: the origin and the axes of the pattern's own
/// coordinates, in which its angles, spacings and offsets are measured. A point at `(u, v)`
/// of the pattern lies at `origin + u · xAxis + v · yAxis`. Globally the project origin with
/// x and y; at the element the start of the wall's axis, `xAxis` along the axis (for an arc
/// along its chord) and `yAxis` to the left of it, both 1 long. Other axes, e.g. distorted
/// ones, draw the same way.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneHatchOrientation {
    /// The pattern's origin, `[x, y]` in metres.
    pub origin: [f64; 2],
    /// Where the pattern's x runs, `[x, y]` per unit of it.
    pub x_axis: [f64; 2],
    /// Where the pattern's y runs, `[x, y]` per unit of it.
    pub y_axis: [f64; 2],
}

/// A closed outline in the floor plan, drawn with a pen.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneOutline {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// The closed outline, `[x, y]` in metres, its corners without repeating the first.
    pub points: Vec<[f64; 2]>,
    /// Pen number: the `cutContourPen` of the wall or slab (#471), 1 without one (see `pens`).
    pub pen: u32,
    /// Whether it is the outline of a cut area or a view line of a wall below the cut plane.
    pub kind: OutlineKind,
}

/// What an outline of the floor plan shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum OutlineKind {
    /// The outline of a cut area.
    Cut,
    /// The outline of a wall below the cut plane, seen from above.
    View,
}

/// A Hatch Pattern (CAD Attribute) as the floor plan draws it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneHatchPattern {
    /// ID of the Hatch Pattern.
    pub id: String,
    /// Solid fill or line families.
    pub kind: HatchKind,
    /// The line families; none for a solid fill.
    pub lines: Vec<SceneHatchLine>,
    /// Whether the spacings are millimetres on paper or metres in the model.
    pub scale: HatchScale,
    /// Opacity of the foreground from 0 to 100 (Mischschraffur).
    pub opacity: f64,
}

/// Whether a Hatch Pattern is a solid fill or made of line families.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum HatchKind {
    /// The area is filled with the foreground pen.
    Solid,
    /// Families of parallel lines in the foreground pen.
    Lines,
}

/// What the spacings of a Hatch Pattern are measured in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum HatchScale {
    /// Millimetres on paper: the pattern looks equally dense at every zoom.
    Paper,
    /// Metres in the model: the pattern has its true size.
    Model,
}

/// One family of parallel lines of a Hatch Pattern.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneHatchLine {
    /// Direction in degrees, counter-clockwise from the x axis of the cut polygon's
    /// `hatchOrientation` (globally the project's).
    pub angle: f64,
    /// Distance between neighbouring lines, in the pattern's scale.
    pub spacing: f64,
    /// Shift of the lines across their direction from the origin of the cut polygon's
    /// `hatchOrientation` (globally the project origin), in the pattern's scale.
    pub offset: f64,
}

/// A pen of the Pen Set.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ScenePen {
    /// Pen number, 1 to 255.
    pub number: u32,
    /// Colour as `#rrggbb`.
    pub color: String,
    /// Width in millimetres on paper; the floor plan draws it at the scale 1:100.
    pub width: f64,
}

/// The scene of all Storeys for the 3D view: the display meshes of every wall whose Base
/// Storey is a Storey of the project, each at its height, and the Surfaces they use.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AllStoreysScene {
    /// Every component 3D shows (#667), in the order of the project's 3D Objects, as
    /// [`StoreyScene::parts`]: complete also while bodies are missing.
    pub parts: Vec<ScenePart>,
    /// One display mesh per layer of each wall, in the order of the project's 3D Objects
    /// and then of the layers; the meshes of the Storeys' scenes, of all of them together. A
    /// wall the engine rejects is missing here and stands in the geometry hints instead.
    pub meshes: Vec<SceneMesh>,
    /// The Surfaces the meshes and their groups name, each once, in the order of their
    /// first mesh.
    pub surfaces: Vec<SceneSurface>,
    /// The slabs among them that no Storey's scene has, since an Override-Regel hides them in
    /// the floor plan (#590): their settings are open from 3D. Left out without any.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[specta(optional)]
    pub plan_hidden_slabs: Vec<SceneSlab>,
    /// The windows and doors that no Storey's scene has, likewise.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[specta(optional)]
    pub plan_hidden_openings: Vec<SceneOpening>,
}

/// A Surface (CAD Attribute): how the layers of a Building Material look in 3D.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneSurface {
    /// ID of the Surface.
    pub id: String,
    /// Name of the Surface.
    pub name: String,
    /// Colour as `#rrggbb`.
    pub color: String,
    /// Supplied texture as `builtin:<name>`; `null` without one.
    pub texture: Option<String>,
    /// Width and height one repetition of the texture covers, in metres.
    pub texture_size: [f64; 2],
    /// Roughness from 0 to 1.
    pub roughness: f64,
    /// Metalness from 0 to 1.
    pub metalness: f64,
    /// Transparency from 0 (opaque) to 1.
    pub transparency: f64,
    /// Whether the alpha of the texture makes its pixels transparent (`textureAlpha`).
    pub texture_alpha: bool,
    /// How the Surface glows; `null` without emission.
    pub emission: Option<SceneEmission>,
}

/// The glow of a Surface (`emission`, #188): a colour and its strength; with a strength of
/// 0 it does not glow.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneEmission {
    /// Colour as `#rrggbb`.
    pub color: String,
    /// Strength, at least 0.
    pub strength: f64,
}

impl From<&project_kernel::Surface> for SceneSurface {
    fn from(surface: &project_kernel::Surface) -> Self {
        Self {
            id: surface.id().to_string(),
            name: surface.name().to_string(),
            color: surface.color().to_string(),
            texture: surface.texture().map(str::to_string),
            texture_size: surface.texture_size(),
            roughness: surface.roughness(),
            metalness: surface.metalness(),
            transparency: surface.transparency(),
            texture_alpha: surface.texture_alpha(),
            emission: surface.emission().map(|emission| SceneEmission {
                color: emission.color().to_string(),
                strength: emission.strength(),
            }),
        }
    }
}

/// A wall of a Storey's scene, from the Project Kernel's typed wall parameters (ADR 0004).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneWall {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// Start and end point of the axis, the reference line, in plan, `[x, y]` in metres.
    pub axis: [[f64; 2]; 2],
    /// Central angle of the arc the axis runs on between its two points, in degrees:
    /// positive bulges to the left, seen from the start to the end point, negative to the
    /// right; 0 for a straight wall.
    pub arc_angle: f64,
    /// Total thickness across the axis (metres).
    pub thickness: f64,
    /// Resolved height above the axis (metres): the wall's own height, or, with a top bound
    /// to a Storey, the elevation of that Storey plus the top offset minus the height of the
    /// axis, as the Project Kernel derives it.
    pub height: f64,
    /// Height of the floor of the wall (metres, project coordinates): the z of its axis, where its
    /// body stands, known from the parameters before the body is built (#667).
    pub floor: f64,
    /// Where the axis, the reference line, lies in the body: its distance from the left long
    /// face across the axis (metres), from 0 to `thickness`, looking from the start to the
    /// end point of the axis. The Project Kernel resolves every Reference Side to it.
    pub reference_offset: f64,
    /// The wall ends each end of the axis is connected to (Verknüpfung), the walls on whose
    /// body its ends lie and the wall ends on its body (T).
    pub connections: WallConnections,
    /// Whether the wall's Layer is locked (#171): it is shown, but neither selected nor
    /// changed. Optional in TypeScript, so that a wall without it is open.
    #[specta(optional)]
    pub locked: bool,
    /// Whether the AI may change the wall (#225). It comes from the record as it is now and
    /// is not part of the wall's cache key. Optional in TypeScript, so that a wall without it
    /// is free.
    #[specta(optional)]
    pub ai_access: AiAccess,
    /// Only in the preview of an open AI Change Set (#223): what its entries do to the wall.
    /// Left out in the scenes of the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub proposed: Option<AiProposed>,
}

/// One end of a wall's axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum WallEnd {
    /// The first point of the axis.
    Start,
    /// The last point of the axis.
    End,
}

/// An end of a wall, as a connection names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallEndRef {
    /// ID of the wall.
    pub wall_id: String,
    /// Which end of its axis.
    pub end: WallEnd,
}

/// Per end of a wall's axis, the wall ends it is connected to (L) and the walls on whose
/// body it lies (T), and the wall ends on the wall's own body (T); an end without
/// connection has empty lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct WallConnections {
    /// The wall ends the start of the axis is connected to.
    pub start: Vec<WallEndRef>,
    /// The wall ends the end of the axis is connected to.
    pub end: Vec<WallEndRef>,
    /// IDs of the walls on whose body (reference line) the start lies, as T.
    #[serde(default)]
    pub start_on_body: Vec<String>,
    /// IDs of the walls on whose body (reference line) the end lies, as T.
    #[serde(default)]
    pub end_on_body: Vec<String>,
    /// The ends of other walls that lie on the body of this one, as T.
    #[serde(default)]
    pub body: Vec<WallEndRef>,
}

impl From<&project_kernel::WallConnections> for WallConnections {
    fn from(connections: &project_kernel::WallConnections) -> Self {
        let ends = |ends: &[project_kernel::WallEndRef]| {
            ends.iter()
                .map(|end| WallEndRef {
                    wall_id: end.wall_id.clone(),
                    end: match end.end {
                        project_kernel::WallEnd::Start => WallEnd::Start,
                        project_kernel::WallEnd::End => WallEnd::End,
                    },
                })
                .collect()
        };
        Self {
            start: ends(&connections.start),
            end: ends(&connections.end),
            start_on_body: connections.start_on_body.clone(),
            end_on_body: connections.end_on_body.clone(),
            body: ends(&connections.body),
        }
    }
}

impl From<&WallEndRef> for project_kernel::WallEndRef {
    fn from(end: &WallEndRef) -> Self {
        Self {
            wall_id: end.wall_id.clone(),
            end: match end.end {
                WallEnd::Start => project_kernel::WallEnd::Start,
                WallEnd::End => project_kernel::WallEnd::End,
            },
        }
    }
}

impl From<&WallConnections> for project_kernel::WallConnections {
    fn from(connections: &WallConnections) -> Self {
        let ends = |ends: &[WallEndRef]| ends.iter().map(Into::into).collect();
        Self {
            start: ends(&connections.start),
            end: ends(&connections.end),
            start_on_body: connections.start_on_body.clone(),
            end_on_body: connections.end_on_body.clone(),
            body: ends(&connections.body),
        }
    }
}

impl SceneWall {
    /// This wall, locked if its ID is among `locked`.
    pub(super) fn with_lock(self, locked: &BTreeSet<String>) -> Self {
        Self {
            locked: locked.contains(&self.entity_id),
            ..self
        }
    }

    /// This wall, locked for the AI if its ID is among `locked_for_ai` (#225).
    pub(super) fn with_ai_access(self, locked_for_ai: &BTreeSet<String>) -> Self {
        Self {
            ai_access: AiAccess::locked_if(locked_for_ai.contains(&self.entity_id)),
            ..self
        }
    }
}

/// Display mesh of one layer of a 3D Object: names its geometry, which `meshes(keys)` gives
/// (#623), and carries what does not depend on it. A 3D Object has one mesh per layer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneMesh {
    /// ID of the 3D Object (a Project Entity ID).
    pub entity_id: String,
    /// The Mesh Key (#618): names the geometry of this 3D Object and layer
    /// ([`MeshGeometry`](super::MeshGeometry)), the triangles with the Surfaces of their faces
    /// and the model edges. The same key is the same geometry, in every scene; what the Layer
    /// or the AI Access say now (`wireframe`, `locked`, `aiAccess`) and `proposed` leave it as
    /// it is.
    pub mesh_key: String,
    /// Index of the layer the mesh shows, counted from 0 at the wall's left face (seen from
    /// the start to the end of its axis).
    pub layer_index: u32,
    /// ID of the Surface of the layer's Building Material (see the Storey's `surfaces`);
    /// `null` for a layer without one.
    pub surface_id: Option<String>,
    /// Whether the 3D Object lies on a Layer shown as wireframe („3D als Drahtmodell“): the
    /// 3D view then draws only the mesh's edges. The floor plan does not use it. It comes
    /// from the Layer as it is now and is not part of the wall's cache key.
    pub wireframe: bool,
    /// Whether the Layer of the 3D Object is locked (#171), as [`SceneWall::locked`]; the
    /// 3D view, which has no walls, selects by it. Optional in TypeScript, so that a mesh
    /// without it is open.
    #[specta(optional)]
    pub locked: bool,
    /// Whether the AI may change the 3D Object (#225), as [`SceneWall::ai_access`].
    #[specta(optional)]
    pub ai_access: AiAccess,
    /// Only in the preview of an open AI Change Set (#223), as [`SceneWall::proposed`].
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub proposed: Option<AiProposed>,
}

/// The triangles of a [`MeshGeometry`](super::MeshGeometry) on the faces of one name, with
/// their Surface. It travels in the header of the binary answer of `meshes` (`mesh_bytes.rs`),
/// which `MeshBytes.ts` reads, so the generated bindings do not have it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SceneFaceGroup {
    /// Name of the faces: a side of the wall (`left`, `right`, `start`, `end`, `top`,
    /// `bottom`) or of the slab (`top`, `bottom`, `edge-<n>`, `cutout-<k>-edge-<n>`), or a face
    /// inside it (`boundary-<n>` between layer n and n + 1, `notch`, `slope-divider`).
    pub name: String,
    /// Position of the group's first index in `indices`.
    pub start: u32,
    /// Number of the group's indices, three per triangle.
    pub count: u32,
    /// ID of the Surface the faces show (see the Storey's `surfaces`): the one
    /// `parameters.sideSurfaces` gives their side (#187, #478), else the one of all sides, else
    /// that of the layer's Building Material; `null` for none.
    pub surface_id: Option<String>,
}

/// Geometry hint: a wall the geometry engine could not turn into a display mesh. It
/// stands next to the kernel's diagnostics, and the other walls still appear.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct GeometryHint {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// Message of the engine (English in M1).
    pub message: String,
}

impl From<&project_kernel::LineType> for SceneLineType {
    fn from(line_type: &project_kernel::LineType) -> Self {
        Self {
            id: line_type.id().to_string(),
            kind: match line_type.kind() {
                project_kernel::LineTypeKind::Solid => LineTypeKind::Solid,
                project_kernel::LineTypeKind::Dashed => LineTypeKind::Dashed,
            },
            dashes: line_type
                .dashes()
                .iter()
                .map(|dash| SceneDash {
                    dash: dash.dash,
                    gap: dash.gap,
                })
                .collect(),
            scale: match line_type.scale() {
                project_kernel::LineTypeScale::Paper => LineTypeScale::Paper,
                project_kernel::LineTypeScale::Model => LineTypeScale::Model,
            },
        }
    }
}

impl From<&project_kernel::HatchPattern> for SceneHatchPattern {
    fn from(pattern: &project_kernel::HatchPattern) -> Self {
        Self {
            id: pattern.id().to_string(),
            kind: match pattern.kind() {
                project_kernel::HatchKind::Solid => HatchKind::Solid,
                project_kernel::HatchKind::Lines => HatchKind::Lines,
            },
            lines: pattern
                .lines()
                .iter()
                .map(|line| SceneHatchLine {
                    angle: line.angle,
                    spacing: line.spacing,
                    offset: line.offset,
                })
                .collect(),
            scale: match pattern.scale() {
                project_kernel::HatchScale::Paper => HatchScale::Paper,
                project_kernel::HatchScale::Model => HatchScale::Model,
            },
            opacity: pattern.opacity(),
        }
    }
}
