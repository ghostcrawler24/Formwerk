//! Scene of each Storey: the display meshes of its walls, one per layer, built by the
//! [`GeometryEngine`] from the Project Kernel's typed wall parameters, the table of the
//! Surfaces they use, a geometry hint for every wall the engine rejects, and the data of
//! each wall the tools and the hotspots of the viewport work with (axis, thickness,
//! reference side, connections). For the floor plan it holds the walls' cut at the cut
//! plane and its lines by kind, with the tables of the Hatch Patterns and pens it is drawn
//! with. For the 3D view, the scene of all Storeys holds the meshes of every Storey together.
//! Components on a hidden Layer are left out of every scene. The meshes of components on a
//! Layer shown as wireframe say so; the 3D view draws only their edges. Those on a locked
//! Layer stay, their walls and meshes marked `locked` (#171). Walls and meshes carry the AI
//! Access of their 3D Object (#225).
//!
//! Only changed walls are built again (ADR 0004): the meshes stay in memory under the
//! kernel's cache key of the wall, and only a wall with a key the orchestrator does not
//! know yet goes to the engine. `.cache/` on disk comes later.

use std::collections::{BTreeSet, HashMap, HashSet};

use geometry::{CUT_PLANE_HEIGHT, DisplayMesh, GeometryEngine, PlanCut, PlanLineKind, WallBody};
use project_kernel::{
    ProjectSnapshot, WallParameters, derive_cut_fills, derive_hatch_patterns, derive_line_types,
    derive_pens, derive_surfaces, derive_wall_parameters, objects_locked_for_ai,
    objects_on_hidden_layers, objects_on_locked_layers, objects_on_wireframe_layers,
};
use serde::{Deserialize, Serialize};

use crate::AiAccess;
use crate::ai::AiProposed;
use crate::plan_pen_sets::PlanPenSets;

/// The display meshes of the walls whose Base Storey is one Storey, and the Surfaces they
/// use.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct StoreyScene {
    /// ID of the Storey.
    pub storey_id: String,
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
    /// ID of the Pen Set whose pens `pens` are: the one chosen for the floor plan of the
    /// Storey, else the first of the project (#185); `null` without a Pen Set. Optional in
    /// TypeScript, so that a scene without it is drawn with the first.
    #[specta(optional)]
    pub pen_set_id: Option<String>,
}

/// A line of the floor plan, drawn with a pen.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneLine {
    /// ID of the wall's 3D Object.
    pub entity_id: String,
    /// The polyline, `[x, y]` in metres, from its first point to its last; arcs split into
    /// chords no farther than 1 mm from them. A closed line repeats its first point at the
    /// end.
    pub points: Vec<[f64; 2]>,
    /// Pen number: the wall's `cutContourPen`, 1 without one (see `pens`); for a boundary or
    /// an end line that of its layer (#180), the wall's `boundaryPen` or the layer's
    /// `boundaryPen` or `endPen` in the Assembly, else the contour pen.
    pub pen: u32,
    /// What the line shows of the wall.
    pub kind: LineKind,
    /// Index of the layer, counted from 0 at the wall's left face: for a boundary the layer
    /// before it, for an end line its layer; `null` for contour and view lines.
    pub layer: Option<u32>,
    /// ID of the Line Type (see `lineTypes`): for contour and view lines the wall's
    /// `cutContourLineTypeRef` (#178), for a boundary the wall's or its layer's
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
    /// Pen number: the wall's `cutContourPen`, 1 without one (see `pens`).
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
    /// One display mesh per layer of each wall, in the order of the project's 3D Objects
    /// and then of the layers; the meshes of the Storeys' scenes, of all of them together. A
    /// wall the engine rejects is missing here and stands in the geometry hints instead.
    pub meshes: Vec<SceneMesh>,
    /// The Surfaces the meshes and their groups name, each once, in the order of their
    /// first mesh.
    pub surfaces: Vec<SceneSurface>,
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
    fn with_lock(self, locked: &BTreeSet<String>) -> Self {
        Self {
            locked: locked.contains(&self.entity_id),
            ..self
        }
    }

    /// This wall, locked for the AI if its ID is among `locked_for_ai` (#225).
    fn with_ai_access(self, locked_for_ai: &BTreeSet<String>) -> Self {
        Self {
            ai_access: AiAccess::locked_if(locked_for_ai.contains(&self.entity_id)),
            ..self
        }
    }
}

impl From<&WallParameters> for SceneWall {
    fn from(wall: &WallParameters) -> Self {
        let [[start_x, start_y, _], [end_x, end_y, _]] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis: [[start_x, start_y], [end_x, end_y]],
            arc_angle: wall.arc_angle(),
            thickness: wall.thickness(),
            height: wall.height(),
            reference_offset: wall.reference_offset(),
            connections: wall.connections().into(),
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        }
    }
}

/// Display mesh of one layer of a 3D Object as number sequences, in project coordinates
/// (metres) with Z up. Every face has its own vertices; triangles run counter-clockwise
/// seen from outside. A 3D Object has one mesh per layer.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneMesh {
    /// ID of the 3D Object (a Project Entity ID).
    pub entity_id: String,
    /// Vertex positions as consecutive x, y, z.
    pub positions: Vec<f32>,
    /// Unit normal per vertex as consecutive x, y, z.
    pub normals: Vec<f32>,
    /// Every three indices into the vertices form one triangle.
    pub indices: Vec<u32>,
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
    /// The triangles by the name of the faces they lie on (ADR 0007), each group with the
    /// Surface it shows, like the groups of a three.js `BufferGeometry`: ranges of `indices`
    /// one after the other that together hold every triangle once.
    pub groups: Vec<SceneFaceGroup>,
}

/// The triangles of a [`SceneMesh`] on the faces of one name, with their Surface.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneFaceGroup {
    /// Name of the faces: a side of the wall (`left`, `right`, `start`, `end`, `top`,
    /// `bottom`), or a face inside it (`boundary-<n>` between layer n and n + 1, `notch`).
    pub name: String,
    /// Position of the group's first index in `indices`.
    pub start: u32,
    /// Number of the group's indices, three per triangle.
    pub count: u32,
    /// ID of the Surface the faces show (see the Storey's `surfaces`): the one
    /// `parameters.sideSurfaces` gives their side (#187), else that of the layer's Building
    /// Material; `null` for none.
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

impl SceneMesh {
    /// This mesh, locked if the ID of its 3D Object is among `locked`.
    fn with_lock(self, locked: &BTreeSet<String>) -> Self {
        Self {
            locked: locked.contains(&self.entity_id),
            ..self
        }
    }

    /// This mesh, locked for the AI if the ID of its 3D Object is among `locked_for_ai`.
    fn with_ai_access(self, locked_for_ai: &BTreeSet<String>) -> Self {
        Self {
            ai_access: AiAccess::locked_if(locked_for_ai.contains(&self.entity_id)),
            ..self
        }
    }

    /// The scene mesh of the display mesh of `wall`'s layer `layer_index`.
    fn of_layer(mesh: DisplayMesh, wall: &WallParameters, layer_index: usize) -> Self {
        let surface_id = wall
            .layers()
            .get(layer_index)
            .and_then(|layer| layer.surface())
            .map(str::to_string);
        Self {
            groups: face_groups(&mesh, wall, surface_id.as_deref()),
            entity_id: mesh.entity_id,
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
            layer_index: u32::try_from(layer_index).unwrap_or(u32::MAX),
            surface_id,
            wireframe: false,
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        }
    }

    /// A copy of the mesh, kept in memory under the wall's cache key, as the scene shows it
    /// now: wireframe if its 3D Object is one of `wireframe_objects`.
    fn as_shown(&self, wireframe_objects: &BTreeSet<String>) -> Self {
        Self {
            wireframe: wireframe_objects.contains(&self.entity_id),
            ..self.clone()
        }
    }
}

/// The groups of `mesh`, a layer of `wall` with the Surface `layer_surface`, each with the
/// Surface of its side, else the layer's.
fn face_groups(
    mesh: &DisplayMesh,
    wall: &WallParameters,
    layer_surface: Option<&str>,
) -> Vec<SceneFaceGroup> {
    mesh.groups
        .iter()
        .map(|group| SceneFaceGroup {
            name: group.name.clone(),
            start: group.start,
            count: group.count,
            surface_id: wall
                .side_surface(&group.name)
                .or(layer_surface)
                .map(str::to_string),
        })
        .collect()
}

/// The scenes of a loaded project and its geometry hints.
pub(crate) struct ProjectScenes {
    /// One scene per Storey, in the order of the project's Storeys.
    pub(crate) per_storey: Vec<StoreyScene>,
    /// The scene of all Storeys together, for the 3D view.
    pub(crate) all_storeys: AllStoreysScene,
    /// The walls the engine rejected, in the order of the project's 3D Objects.
    pub(crate) geometry_hints: Vec<GeometryHint>,
}

/// The result of the engine for each wall in memory, under the wall's cache key.
#[derive(Default)]
pub(crate) struct WallMeshes {
    built: HashMap<String, Result<Vec<SceneMesh>, GeometryHint>>,
}

impl WallMeshes {
    /// The scenes and geometry hints of `snapshot`. Only walls whose Base Storey is a
    /// Storey of the project and whose Layer is shown are built, and only those with a new cache key go to the
    /// engine; a rejection is kept like a mesh until the wall changes. Walls that no
    /// longer exist or have changed leave the memory. The floor plan of each Storey is drawn
    /// with the Pen Set `pen_sets` give it (#185).
    pub(crate) fn scenes(
        &mut self,
        engine: &dyn GeometryEngine,
        snapshot: &ProjectSnapshot,
        pen_sets: &PlanPenSets,
    ) -> ProjectScenes {
        let storeys = snapshot.storeys();
        let hidden = objects_on_hidden_layers(snapshot);
        // Corners join with every wall on a Storey; whether a hidden partner is cut against
        // is the kernel's intersected connections (#173), not this filter.
        let all_walls: Vec<WallParameters> = derive_wall_parameters(snapshot)
            .into_iter()
            .filter(|wall| {
                storeys
                    .iter()
                    .any(|storey| storey.id() == wall.base_storey())
            })
            .collect();
        let walls: Vec<WallParameters> = all_walls
            .iter()
            .filter(|wall| !hidden.contains(wall.entity_id()))
            .cloned()
            .collect();

        let current_keys: HashSet<&str> = walls.iter().map(cache_key).collect();
        self.built
            .retain(|key, _| current_keys.contains(key.as_str()));
        for wall in &walls {
            self.built
                .entry(cache_key(wall).to_string())
                .or_insert_with(|| {
                    WallBody::joined(wall, &all_walls)
                        .display_meshes(engine)
                        .map(|meshes| {
                            meshes
                                .into_iter()
                                .enumerate()
                                .map(|(index, mesh)| SceneMesh::of_layer(mesh, wall, index))
                                .collect()
                        })
                        .map_err(|error| GeometryHint {
                            entity_id: wall.entity_id().to_string(),
                            message: error.to_string(),
                        })
                });
        }

        let built = |wall: &WallParameters| &self.built[cache_key(wall)];
        // From the Layers as they are now, not from the cache (#171, #172).
        let wireframe = objects_on_wireframe_layers(snapshot);
        let locked = objects_on_locked_layers(snapshot);
        let locked_for_ai = objects_locked_for_ai(snapshot);
        let meshes_of = |walls: &mut dyn Iterator<Item = &WallParameters>| -> Vec<SceneMesh> {
            walls
                .filter_map(|wall| built(wall).as_ref().ok())
                .flatten()
                .map(|mesh| {
                    mesh.as_shown(&wireframe)
                        .with_lock(&locked)
                        .with_ai_access(&locked_for_ai)
                })
                .collect()
        };
        let surfaces = derive_surfaces(snapshot);
        let all_meshes = meshes_of(&mut walls.iter());
        ProjectScenes {
            per_storey: storeys
                .iter()
                .map(|storey| {
                    let meshes = meshes_of(
                        &mut walls
                            .iter()
                            .filter(|wall| wall.base_storey() == storey.id()),
                    );
                    let shown: Vec<&WallParameters> = walls
                        .iter()
                        .filter(|wall| wall.base_storey() == storey.id())
                        .filter(|wall| built(wall).is_ok())
                        .collect();
                    // With the pens of the Pen Set of the Storey's floor plan (#185).
                    let pen_set_id = pen_sets.of(snapshot, storey.id());
                    let plan = PlanAttributes::of(snapshot, pen_set_id).plan(
                        &shown,
                        &all_walls,
                        storey.elevation() + CUT_PLANE_HEIGHT,
                    );
                    StoreyScene {
                        pen_set_id: pen_set_id.map(str::to_string),
                        cut_polygons: plan.cut_polygons,
                        outlines: plan.outlines,
                        hatch_patterns: plan.hatch_patterns,
                        pens: plan.pens,
                        lines: plan.lines,
                        line_types: plan.line_types,
                        storey_id: storey.id().to_string(),
                        surfaces: surfaces_of(&meshes, &surfaces),
                        walls: walls
                            .iter()
                            .filter(|wall| wall.base_storey() == storey.id())
                            .map(|wall| {
                                SceneWall::from(wall)
                                    .with_lock(&locked)
                                    .with_ai_access(&locked_for_ai)
                            })
                            .collect(),
                        meshes,
                    }
                })
                .collect(),
            all_storeys: AllStoreysScene {
                surfaces: surfaces_of(&all_meshes, &surfaces),
                meshes: all_meshes,
            },
            geometry_hints: walls
                .iter()
                .filter_map(|wall| built(wall).as_ref().err().cloned())
                .collect(),
        }
    }

    /// Forgets every wall, e.g. when the project is closed.
    pub(crate) fn clear(&mut self) {
        self.built.clear();
    }
}

/// The floor plan of a Storey's walls with the tables it is drawn with.
struct StoreyPlan {
    cut_polygons: Vec<SceneCutPolygon>,
    outlines: Vec<SceneOutline>,
    hatch_patterns: Vec<SceneHatchPattern>,
    pens: Vec<ScenePen>,
    lines: Vec<SceneLine>,
    line_types: Vec<SceneLineType>,
}

/// The CAD Attributes of a project the floor plan is drawn with, with the pens of one Pen
/// Set.
struct PlanAttributes {
    cut_fills: Vec<project_kernel::CutFill>,
    hatch_patterns: Vec<project_kernel::HatchPattern>,
    pens: Vec<project_kernel::Pen>,
    line_types: Vec<project_kernel::LineType>,
}

impl PlanAttributes {
    /// Those of `snapshot`, with the pens of the Pen Set `pen_set_id`, of the first without
    /// one.
    fn of(snapshot: &ProjectSnapshot, pen_set_id: Option<&str>) -> Self {
        Self {
            cut_fills: derive_cut_fills(snapshot),
            hatch_patterns: derive_hatch_patterns(snapshot),
            pens: derive_pens(snapshot, pen_set_id),
            line_types: derive_line_types(snapshot),
        }
    }

    /// The floor plan of `walls`, cut at their L corners with the walls among `all_walls`,
    /// with the cut plane at the height `cut_z`. An area whose
    /// Building Material has no cut fill, or one with a Hatch Pattern that does not exist,
    /// has only its outline.
    fn plan(
        &self,
        walls: &[&WallParameters],
        all_walls: &[WallParameters],
        cut_z: f64,
    ) -> StoreyPlan {
        let mut cut_polygons = Vec::new();
        let mut outlines = Vec::new();
        let mut lines = Vec::new();
        for wall in walls {
            let outline = |points: Vec<[f64; 2]>, kind| SceneOutline {
                entity_id: wall.entity_id().to_string(),
                points,
                pen: wall.cut_contour_pen(),
                kind,
            };
            let body = WallBody::joined(wall, all_walls);
            let contour_line_type = self.line_type(wall.cut_contour_line_type());
            lines.extend(
                SceneLine::of_wall(wall, &body, cut_z)
                    .into_iter()
                    .map(|line| line.with_contour_line_type(contour_line_type))
                    .map(|line| line.with_layer_line(wall, self)),
            );
            match body.plan_cut(cut_z) {
                Ok(PlanCut::Cut(areas)) => {
                    for area in areas {
                        if let Some(fill) = area
                            .material
                            .as_deref()
                            .and_then(|material| self.cut_fill(material))
                        {
                            cut_polygons.push(SceneCutPolygon {
                                entity_id: wall.entity_id().to_string(),
                                layers: area
                                    .layers
                                    .iter()
                                    .map(|&layer| u32::try_from(layer).unwrap_or(u32::MAX))
                                    .collect(),
                                points: area.polygon.clone(),
                                hatch_pattern_id: fill.hatch_pattern().to_string(),
                                foreground_pen: fill.foreground_pen(),
                                background_pen: fill.background_pen(),
                                hatch_orientation: SceneHatchOrientation::of(
                                    wall,
                                    area.layers.first().copied().unwrap_or(0),
                                ),
                            });
                        }
                        outlines.push(outline(area.polygon, OutlineKind::Cut));
                    }
                }
                Ok(PlanCut::Below(points)) => outlines.push(outline(points, OutlineKind::View)),
                // A wall above the plane does not appear; one with an inclined axis has no
                // mesh either.
                Ok(PlanCut::Above) | Err(_) => {}
            }
        }

        let mut hatch_patterns: Vec<SceneHatchPattern> = Vec::new();
        for polygon in &cut_polygons {
            if !hatch_patterns
                .iter()
                .any(|pattern| pattern.id == polygon.hatch_pattern_id)
            {
                hatch_patterns.extend(
                    self.hatch_pattern(&polygon.hatch_pattern_id)
                        .map(SceneHatchPattern::from),
                );
            }
        }
        let used_pens: Vec<u32> = cut_polygons
            .iter()
            .flat_map(|polygon| [Some(polygon.foreground_pen), polygon.background_pen])
            .flatten()
            .chain(outlines.iter().map(|outline| outline.pen))
            .chain(lines.iter().map(|line| line.pen))
            .collect();
        let mut pens: Vec<ScenePen> = self
            .pens
            .iter()
            .filter(|pen| used_pens.contains(&pen.number()))
            .map(|pen| ScenePen {
                number: pen.number(),
                color: pen.color().to_string(),
                width: pen.width(),
            })
            .collect();
        pens.sort_by_key(|pen| pen.number);
        pens.dedup_by_key(|pen| pen.number);

        let line_types = self.line_types_of(&lines);
        StoreyPlan {
            cut_polygons,
            outlines,
            hatch_patterns,
            pens,
            lines,
            line_types,
        }
    }

    /// The readable Line Type `id`, if any; `None` draws solid.
    fn line_type(&self, id: Option<&str>) -> Option<&project_kernel::LineType> {
        let id = id?;
        self.line_types
            .iter()
            .find(|line_type| line_type.id() == id)
    }

    /// The Line Types `lines` name, each once, in the order of first use.
    fn line_types_of(&self, lines: &[SceneLine]) -> Vec<SceneLineType> {
        let mut used: Vec<&str> = Vec::new();
        for id in lines.iter().filter_map(|line| line.line_type.as_deref()) {
            if !used.contains(&id) {
                used.push(id);
            }
        }
        used.into_iter()
            .filter_map(|id| self.line_type(Some(id)))
            .map(SceneLineType::from)
            .collect()
    }

    /// The cut fill of the Building Material `material`, if it has one with a Hatch Pattern
    /// that exists.
    fn cut_fill(&self, material: &str) -> Option<&project_kernel::CutFill> {
        self.cut_fills
            .iter()
            .find(|fill| fill.material() == material)
            .filter(|fill| self.hatch_pattern(fill.hatch_pattern()).is_some())
    }

    fn hatch_pattern(&self, id: &str) -> Option<&project_kernel::HatchPattern> {
        self.hatch_patterns
            .iter()
            .find(|pattern| pattern.id() == id)
    }
}

impl SceneLine {
    /// The lines of the floor plan of `wall`, cut at its joints as `body`, with the cut
    /// plane at the height `cut_z`, each in the wall's contour pen; none for a wall with an
    /// inclined axis.
    fn of_wall(wall: &WallParameters, body: &WallBody, cut_z: f64) -> Vec<Self> {
        let layer = |index: usize| Some(u32::try_from(index).unwrap_or(u32::MAX));
        body.plan_lines(cut_z)
            .unwrap_or_default()
            .into_iter()
            .map(|line| {
                let (kind, layer) = match line.kind {
                    PlanLineKind::Contour => (LineKind::Contour, None),
                    PlanLineKind::Boundary { layer: index } => (LineKind::Boundary, layer(index)),
                    PlanLineKind::End { layer: index } => (LineKind::End, layer(index)),
                    PlanLineKind::View => (LineKind::View, None),
                };
                Self {
                    entity_id: wall.entity_id().to_string(),
                    points: line.points,
                    pen: wall.cut_contour_pen(),
                    kind,
                    layer,
                    line_type: None,
                }
            })
            .collect()
    }

    /// The line with `line_type`, the wall's Line Type of the contour, if it is a contour or
    /// view line; other lines stay as they are.
    fn with_contour_line_type(self, line_type: Option<&project_kernel::LineType>) -> Self {
        match self.kind {
            LineKind::Contour | LineKind::View => Self {
                line_type: line_type.map(|line_type| line_type.id().to_string()),
                ..self
            },
            LineKind::Boundary | LineKind::End => self,
        }
    }

    /// The line with the pen and Line Type of its layer of `wall`, if it is a boundary or an
    /// end line (#180): those the wall's typed parameters resolve from its Assembly and its
    /// override of the boundaries; a Line Type `attributes` cannot read draws solid. Other
    /// lines stay as they are.
    fn with_layer_line(self, wall: &WallParameters, attributes: &PlanAttributes) -> Self {
        let Some(layer) = self
            .layer
            .and_then(|index| wall.layers().get(usize::try_from(index).ok()?))
        else {
            return self;
        };
        let (pen, line_type) = match self.kind {
            LineKind::Boundary => (layer.boundary_pen(), layer.boundary_line_type()),
            LineKind::End => (layer.end_pen(), layer.end_line_type()),
            LineKind::Contour | LineKind::View => return self,
        };
        Self {
            pen,
            line_type: attributes
                .line_type(line_type)
                .map(|line_type| line_type.id().to_string()),
            ..self
        }
    }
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

impl SceneHatchOrientation {
    /// Of the hatch of the cut area of `wall`'s layer `layer`, by the `hatchOrientation` of
    /// the wall or, with an Assembly, of the layer (see the type, #195), as the kernel places it
    /// ([`WallParameters::hatch_frame`]).
    fn of(wall: &WallParameters, layer: usize) -> Self {
        let frame = wall.hatch_frame(layer);
        Self {
            origin: frame.origin,
            x_axis: frame.x_axis,
            y_axis: frame.y_axis,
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

/// The Surfaces among `surfaces` that `meshes` and their groups name, each once, in the
/// order of their first mesh.
fn surfaces_of(meshes: &[SceneMesh], surfaces: &[project_kernel::Surface]) -> Vec<SceneSurface> {
    let mut used: Vec<&str> = Vec::new();
    let named = meshes.iter().flat_map(|mesh| {
        mesh.surface_id.iter().chain(
            mesh.groups
                .iter()
                .filter_map(|group| group.surface_id.as_ref()),
        )
    });
    for surface in named.map(String::as_str) {
        if !used.contains(&surface) {
            used.push(surface);
        }
    }
    used.iter()
        .filter_map(|id| surfaces.iter().find(|surface| surface.id() == *id))
        .map(SceneSurface::from)
        .collect()
}

fn cache_key(wall: &WallParameters) -> &str {
    wall.metadata().cache_key()
}
