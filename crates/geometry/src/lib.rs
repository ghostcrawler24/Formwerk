//! Interface of the geometry: turns the walls of a loaded project into display meshes.
//!
//! The interface is deliberately narrow and free of CAD-kernel types: a [`Solid`], a tree
//! of general operations, goes in, a [`DisplayMesh`] or a [`GeometryError`] comes out
//! (ADR 0006). [`GeometryEngine`] is the replaceable part; this crate holds no engine and
//! does not depend on one. What a building element looks like as a solid is neutral code
//! here: a wall in neutral types ([`WallBody`]), straight or on an arc, upright or
//! inclined, becomes one extrusion per layer, each its strip of the footprint, and has a floor plan cut at the cut plane
//! ([`WallBody::plan_cut`]) without any engine. `OpenCascadeEngine` in the crate `geometry-occt` implements
//! it with OpenCascade (ADR 0003), and [`contract`] checks what every engine must
//! deliver. Coordinates are project coordinates in metres with Z up.
//!
//! At an L corner ([`WallCorner`]) and a T joint ([`WallTee`]) the layers of both walls are
//! cut against each other by the intersection priority of their Building Materials, also on
//! arc walls, before solids and plan cut are made from them; a core layer wins against a
//! finish whatever their priorities ([`LayerKind`]).
//!
//! Every face of a solid carries a name through the engine, and the display mesh groups
//! its triangles by them (ADR 0007): the faces of a wall's layers are named after the
//! wall's Element Sides (`left`, `right`, `start`, `end`, `top`, `bottom`).
//!
//! The walls come from the Project Kernel's typed wall parameters ([`WallParameters`]);
//! this crate reads no Project Records (ADR 0004).

use std::error::Error;
use std::fmt;

use project_kernel::{ProjectSnapshot, WallParameters, derive_wall_parameters};

mod buffer_geometry;
pub mod contract;
mod corner;
mod plan_lines;
mod solid;

use corner::{Body, EndCut, Notch, StripSide};

pub use plan_lines::{PlanLine, PlanLineKind};
pub use solid::{FaceNames, Profile, Segment, Solid, circle_through};

/// A wall of one or more layers beside or around its axis, which lies `reference_offset`
/// from its left face, reaching `height` upwards from the axis, like the Project Kernel's
/// bounding box. The axis runs straight between its two points, or on a circular arc for an
/// `arc_angle` other than 0 (an arc wall). Only a horizontal axis (both end points at the
/// same height) becomes display meshes.
///
/// A wall of a project comes from the kernel's typed wall parameters:
/// `WallBody::from(&wall_parameters)`, with the partners of its L corners and T joints
/// [`WallBody::joined`].
#[derive(Debug, Clone, PartialEq)]
pub struct WallBody {
    /// ID of the wall's 3D Object (a Project Entity ID); the display mesh carries it.
    pub entity_id: String,
    /// Start point of the axis in project coordinates (metres).
    pub axis_start: [f64; 3],
    /// End point of the axis in project coordinates (metres).
    pub axis_end: [f64; 3],
    /// Central angle of the arc the axis runs on, in degrees: positive bulges to the left,
    /// seen from the start to the end point, negative to the right; 0 for a straight wall
    /// (see `project_kernel::AxisArc`).
    pub arc_angle: f64,
    /// Thickness of each layer across the axis (metres), from the left face to the right
    /// one, seen from the start to the end point; a wall with direct thickness has one.
    pub layer_thicknesses: Vec<f64>,
    /// ID of each layer's Building Material, in the order of `layer_thicknesses`; `None`
    /// for a layer without one, also for a layer beyond the end of the list.
    pub layer_materials: Vec<Option<String>>,
    /// Intersection priority of each layer's Building Material (0–999), in the order of
    /// `layer_thicknesses`; 0 for a layer beyond the end of the list. At an L corner it
    /// decides which layer runs through.
    pub layer_priorities: Vec<u32>,
    /// Height above the axis (metres).
    pub height: f64,
    /// Where the axis, the reference line, lies in the wall: its distance from the left face
    /// across the axis (metres), from 0 (axis on the left face) to the total thickness (axis
    /// on the right face). The kernel resolves every Reference Side to this number.
    pub reference_offset: f64,
    /// Lean across the axis in degrees from the vertical, positive tilting the top to the
    /// right (seen from the start to the end point); 0 for an upright wall. The top edge
    /// stays horizontal and `height` is measured vertically.
    pub inclination: f64,
    /// The L corners at the ends of the axis, each with the partner wall it is cut against.
    /// An end with exactly one corner, whose partner end lies on it and does not run
    /// parallel, is cut; any other end stays square.
    pub corners: Vec<WallCorner>,
    /// The T joints of the wall: its ends that butt against the body of another wall, and
    /// the ends of other walls that butt against its body. An end with exactly one joint,
    /// L or T, is cut against it.
    pub tees: Vec<WallTee>,
    /// Schichtart of each layer, in the order of `layer_thicknesses`; [`LayerKind::Other`]
    /// for a layer beyond the end of the list. At an L corner and a T joint a core layer
    /// wins against a finish whatever their priorities (#179).
    pub layer_kinds: Vec<LayerKind>,
}

/// Schichtart of a layer of a [`WallBody`], as `project_kernel::LayerKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayerKind {
    /// Kern, e.g. the masonry.
    Core,
    /// Andere Schicht, e.g. the insulation.
    Other,
    /// Endbearbeitung, e.g. the plaster.
    Finish,
}

impl From<project_kernel::LayerKind> for LayerKind {
    fn from(kind: project_kernel::LayerKind) -> Self {
        match kind {
            project_kernel::LayerKind::Core => Self::Core,
            project_kernel::LayerKind::Other => Self::Other,
            project_kernel::LayerKind::Finish => Self::Finish,
        }
    }
}

/// A T joint (Verknüpfung end to body) of a [`WallBody`], as the wall sees it. The
/// butting wall ends at the near face of the through wall; its layers of higher
/// intersection priority reach into the through wall up to its first layer of the same or
/// higher priority (a finish never into a core, a core always through a finish), and the
/// through wall's layers they pass are cut away there. Where two walls butt into the through
/// wall at the same place from both sides (an X of two T joints) and their layers would
/// overlap in it, they are cut against each other like the cells of an L corner, and the
/// through wall is cut away there once (#209); a butting wall sees the other one among the
/// `Receives` joints of its `through`. The joint counts only if the end lies
/// on the axis of the through wall, strictly between its ends, and does not run parallel to
/// it.
#[derive(Debug, Clone, PartialEq)]
pub enum WallTee {
    /// The end `end` of the wall butts against the body of `through`.
    Butts { end: WallEnd, through: WallBody },
    /// The end `partner_end` of `partner` butts against the body of the wall.
    Receives {
        partner: WallBody,
        partner_end: WallEnd,
    },
}

/// An L corner (Verknüpfung end to end) at one end of a [`WallBody`]: the partner wall
/// and its end that meet there. The partner's own corners do not count.
#[derive(Debug, Clone, PartialEq)]
pub struct WallCorner {
    /// The end of the wall at the corner.
    pub end: WallEnd,
    /// The other wall of the corner.
    pub partner: WallBody,
    /// The partner's end at the corner.
    pub partner_end: WallEnd,
}

/// One end of a wall's axis: its first or its last point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallEnd {
    Start,
    End,
}

impl From<project_kernel::WallEnd> for WallEnd {
    fn from(end: project_kernel::WallEnd) -> Self {
        match end {
            project_kernel::WallEnd::Start => Self::Start,
            project_kernel::WallEnd::End => Self::End,
        }
    }
}

impl WallBody {
    /// Total thickness across the axis (metres): the sum of the layers' thicknesses.
    pub fn thickness(&self) -> f64 {
        self.layer_thicknesses.iter().sum()
    }

    /// Intersection priority of the layer `index`; 0 beyond the end of `layer_priorities`.
    pub fn layer_priority(&self, index: usize) -> u32 {
        self.layer_priorities.get(index).copied().unwrap_or(0)
    }

    /// Schichtart of the layer `index`; [`LayerKind::Other`] beyond the end of `layer_kinds`.
    pub fn layer_kind(&self, index: usize) -> LayerKind {
        self.layer_kinds
            .get(index)
            .copied()
            .unwrap_or(LayerKind::Other)
    }

    /// The wall of `wall` with the L corners and T joints of its connections to the walls
    /// among `walls`: every connection of one of its ends to the end or the body of a wall
    /// in `walls`, and of the end of a wall in `walls` to its body. Only the connections the
    /// kernel names as intersected count (`WallParameters::intersected_connections`, by
    /// the intersection groups of the Layers, #173); at any other one the end stays square.
    /// The through wall of a T joint comes with the walls butting into its body, so that two
    /// walls butting into it at the same place from both sides are cut against each other
    /// (an X of two T joints, #209).
    pub fn joined(wall: &WallParameters, walls: &[WallParameters]) -> Self {
        let mut joined = Self::from(wall);
        let find = |id: &str| walls.iter().find(|other| other.entity_id() == id);
        let received = |wall: &WallParameters| {
            wall.intersected_connections()
                .body
                .iter()
                .filter_map(|partner| {
                    Some(WallTee::Receives {
                        partner: Self::from(find(&partner.wall_id)?),
                        partner_end: partner.end.into(),
                    })
                })
                .collect::<Vec<_>>()
        };
        let connections = wall.intersected_connections();
        joined.tees = connections
            .on_bodies()
            .filter_map(|(end, through)| {
                let through = find(through)?;
                Some(WallTee::Butts {
                    end: end.into(),
                    through: Self {
                        tees: received(through),
                        ..Self::from(through)
                    },
                })
            })
            .chain(received(wall))
            .collect();
        joined.corners = connections
            .iter()
            .filter_map(|(end, partner)| {
                let partner_wall = walls
                    .iter()
                    .find(|other| other.entity_id() == partner.wall_id)?;
                Some(WallCorner {
                    end: end.into(),
                    partner: Self::from(partner_wall),
                    partner_end: partner.end.into(),
                })
            })
            .collect();
        joined
    }

    /// Distances of the wall's right and left long face from the axis in plan, measured
    /// across the axis towards its left (seen from the start to the end point):
    /// `[reference_offset - thickness, reference_offset]`. The footprint of every engine
    /// spans this range.
    pub fn faces_across_axis(&self) -> [f64; 2] {
        [
            self.reference_offset - self.thickness(),
            self.reference_offset,
        ]
    }

    /// How far the wall's face moves across the axis towards its left (metres) per metre
    /// of height: negative for a top tilted to the right, 0 for an upright wall. An arc wall
    /// does not lean; the Project Kernel reports an inclination on it as a Validation Error.
    fn lean_per_height(&self) -> f64 {
        if self.arc_angle != 0.0 {
            return 0.0;
        }
        -self.inclination.to_radians().tan()
    }

    /// One solid per layer, in the order of the layers: the layer's strip of the footprint at
    /// axis height, extruded by the wall's height straight up, or for an inclined wall along
    /// the vector leaning across the axis by [`WallBody::inclination`]. The strips lie
    /// next to each other without gap, from the left face given by
    /// [`WallBody::faces_across_axis`] to the right one. Each footprint runs
    /// counter-clockwise seen from above: right of the start, right of the end, left of the
    /// end, left of the start. On an arc wall the long faces are exact arcs, concentric with
    /// the axis, and the ends radial lines. An inclined axis has no solid.
    ///
    /// Where the layers of a wall butting into this one at a T joint pass through a layer,
    /// the layer is cut away; its pieces on either side make one [`Solid::Union`].
    ///
    /// The faces carry the names of the wall's Element Sides (ADR 0007): `left` on the
    /// left face of the first layer, `right` on the right face of the last, `start` and
    /// `end` at the ends of the wall (also where they are cut at a joint), `bottom` and
    /// `top` on every layer. A face between two layers is `boundary-<n>` in both of them,
    /// with `n` from 1 counted from the left face like `referenceLayerBoundary`: the
    /// boundary between the layers `n` and `n + 1`. Where a T joint cuts a layer away, the
    /// pieces end on faces named `notch`.
    pub fn layer_solids(&self) -> Result<Vec<Solid>, GeometryError> {
        let footprint = self.footprint()?;
        let across = self.lean_per_height() * self.height;
        let left = footprint.body.left();
        let vector = [left[0] * across, left[1] * across, self.height];
        let last = self.layer_thicknesses.len().saturating_sub(1);
        let mut layer_left = footprint.left_face;
        Ok(self
            .layer_thicknesses
            .iter()
            .enumerate()
            .map(|(index, thickness)| {
                let layer_right = layer_left - thickness;
                let faces = [
                    side_name(index == last, "right", index + 1),
                    side_name(index == 0, "left", index),
                ];
                let solid = footprint
                    .named_pieces(layer_right, layer_left, index, &faces)
                    .into_iter()
                    .map(|(profile, names)| Solid::Extrude {
                        profile,
                        vector,
                        names,
                    })
                    .reduce(|union, piece| Solid::Union(Box::new(union), Box::new(piece)))
                    .unwrap_or_else(|| {
                        let (profile, names) = footprint.named_strip(
                            &footprint.start,
                            &footprint.end,
                            layer_right,
                            layer_left,
                            &faces,
                        );
                        Solid::Extrude {
                            profile,
                            vector,
                            names,
                        }
                    });
                layer_left = layer_right;
                solid
            })
            .collect())
    }

    /// What the floor plan shows of the wall with the cut plane at the height `cut_z`
    /// (metres, project coordinates; [`CUT_PLANE_HEIGHT`] above its Storey's elevation).
    /// A plane from the bottom of the wall (its axis) up to below its top cuts it: one
    /// [`CutArea`] per layer, from the left face to the right one, neighbouring layers of
    /// the same Building Material as one. Below a plane at or above its top the wall shows
    /// its outline ([`PlanCut::Below`]), above the plane nothing. The polygons run like the
    /// footprints of [`WallBody::layer_solids`], arcs split into chords no farther than
    /// [`CHORD_TOLERANCE`] from them. An inclined wall is cut where it leans to at the
    /// plane: its footprint moved across the axis by its lean up to the plane, and its
    /// outline below the plane spans its bottom and its top. An inclined axis has no plan
    /// cut. A layer cut away where a wall butts into it at a T joint has one area per piece;
    /// a piece the notch leaves no length has none (the butting wall lies flush with the
    /// face at which the layer ends at an L corner), and no area has a side without length
    /// (#191). Neighbouring layers of the same Building Material are one area only if they
    /// are cut away alike.
    pub fn plan_cut(&self, cut_z: f64) -> Result<PlanCut, GeometryError> {
        let footprint = match self.section(cut_z)? {
            Section::Above => return Ok(PlanCut::Above),
            Section::Below(outline) => return Ok(PlanCut::Below(outline)),
            Section::Cut(footprint) => footprint,
        };
        Ok(PlanCut::Cut(
            self.cut_groups(&footprint)
                .into_iter()
                .flat_map(|group| {
                    footprint
                        .pieces(group.right(), group.left(), group.layers[0])
                        .into_iter()
                        .map(move |profile| CutArea {
                            layers: group.layers.clone(),
                            material: group.material.clone(),
                            polygon: profile.polyline(CHORD_TOLERANCE),
                        })
                        .collect::<Vec<_>>()
                })
                .collect(),
        ))
    }

    /// The lines of the floor plan of the wall with the cut plane at the height `cut_z`
    /// (see [`WallBody::plan_cut`]), each of its [`PlanLineKind`]. A cut wall shows its
    /// contour, the boundary between two neighbouring layers where both of them are (none
    /// within an area of layers of the same Building Material) and the end of each layer at
    /// a free (square) end; at an end cut against an L corner or a T joint, and where a
    /// wall butting into it at a T joint cuts a layer away, it shows contour instead. A
    /// wall below the plane shows its view line, closed; one above it nothing. Together the
    /// lines of a cut wall run along the outlines of its cut areas and nowhere else, so
    /// they draw the same. Lines along a face run from the start of the wall towards its
    /// end, lines across an end from the right to the left. An inclined axis has none.
    pub fn plan_lines(&self, cut_z: f64) -> Result<Vec<PlanLine>, GeometryError> {
        Ok(match self.section(cut_z)? {
            Section::Above => Vec::new(),
            Section::Below(mut outline) => {
                if let Some(&first) = outline.first() {
                    outline.push(first);
                }
                vec![PlanLine {
                    kind: PlanLineKind::View,
                    points: outline,
                }]
            }
            Section::Cut(footprint) => {
                plan_lines::cut_lines(&footprint, &self.cut_groups(&footprint))
            }
        })
    }

    /// How the plane at the height `cut_z` meets the wall: above it, below it with its
    /// outline, or cutting it at its footprint where it leans to at the plane.
    fn section(&self, cut_z: f64) -> Result<Section, GeometryError> {
        let mut footprint = self.footprint()?;
        let bottom = footprint.z;
        if cut_z < bottom {
            return Ok(Section::Above);
        }
        if cut_z >= bottom + self.height {
            let [right_face, left_face] = self.faces_across_axis();
            let top_shift = self.lean_per_height() * self.height;
            return Ok(Section::Below(
                footprint
                    .strip(
                        right_face + top_shift.min(0.0),
                        left_face + top_shift.max(0.0),
                        true,
                    )
                    .polyline(CHORD_TOLERANCE),
            ));
        }
        footprint.left_face += self.lean_per_height() * (cut_z - bottom);
        Ok(Section::Cut(Box::new(footprint)))
    }

    /// The groups of neighbouring layers that show as one area in the cut at `footprint`,
    /// from the left face to the right one: layers of the same Building Material that are
    /// cut away alike.
    fn cut_groups(&self, footprint: &Footprint) -> Vec<CutGroup> {
        let mut groups: Vec<CutGroup> = Vec::new();
        let mut layer_left = footprint.left_face;
        for (index, thickness) in self.layer_thicknesses.iter().enumerate() {
            let layer_right = layer_left - thickness;
            let material = self.layer_materials.get(index).cloned().flatten();
            match groups.last_mut() {
                Some(group)
                    if group.material.is_some()
                        && group.material == material
                        && footprint.notch_sides(group.layers[0])
                            == footprint.notch_sides(index) =>
                {
                    group.layers.push(index);
                    group.faces.push(layer_right);
                }
                _ => groups.push(CutGroup {
                    layers: vec![index],
                    material,
                    faces: vec![layer_left, layer_right],
                }),
            }
            layer_left = layer_right;
        }
        groups
    }

    /// The wall's footprint in plan at axis height; [`GeometryError::InclinedWallAxis`] for
    /// an inclined axis.
    fn footprint(&self) -> Result<Footprint, GeometryError> {
        let [_, _, z] = self.axis_start;
        let [_, _, end_z] = self.axis_end;
        if z != end_z {
            return Err(GeometryError::InclinedWallAxis {
                entity_id: self.entity_id.clone(),
            });
        }
        let [_, left_face] = self.faces_across_axis();
        let body = Body::of(self);
        Ok(Footprint {
            z,
            left_face,
            start: EndCut::of(self, &body, WallEnd::Start),
            end: EndCut::of(self, &body, WallEnd::End),
            notches: corner::notches(self, &body),
            body,
        })
    }

    /// The display meshes of the wall's [`layer_solids`](Self::layer_solids), one per
    /// layer, built by `engine`; the first error if one fails.
    pub fn display_meshes(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
        self.layer_solids()?
            .iter()
            .map(|solid| engine.tessellate(solid, &self.entity_id))
            .collect()
    }
}

/// The wall of the Project Kernel's typed wall parameters, with the same ID, axis, arc
/// angle, layer thicknesses, height and reference line.
impl From<&WallParameters> for WallBody {
    fn from(wall: &WallParameters) -> Self {
        let [axis_start, axis_end] = wall.axis();
        Self {
            entity_id: wall.entity_id().to_string(),
            axis_start,
            axis_end,
            arc_angle: wall.arc_angle(),
            layer_priorities: wall.layers().iter().map(|layer| layer.priority()).collect(),
            corners: Vec::new(),
            tees: Vec::new(),
            layer_thicknesses: wall
                .layers()
                .iter()
                .map(|layer| layer.thickness())
                .collect(),
            layer_materials: wall
                .layers()
                .iter()
                .map(|layer| layer.material().map(str::to_string))
                .collect(),
            height: wall.height(),
            reference_offset: wall.reference_offset(),
            inclination: wall.inclination(),
            layer_kinds: wall
                .layers()
                .iter()
                .map(|layer| layer.kind().into())
                .collect(),
        }
    }
}

/// The footprint of a wall in plan: at height `z`, its axis, where its left face lies
/// across the axis, how its two ends are cut and where walls butting into it at T joints cut
/// its layers away.
struct Footprint {
    body: Body,
    z: f64,
    left_face: f64,
    start: EndCut,
    end: EndCut,
    notches: Vec<Notch>,
}

impl Footprint {
    /// The strip between `right` and `left` across the axis, counter-clockwise seen from
    /// above: right of the start, right of the end, along the end to the left of the end,
    /// left of the start and along the start back; on an arc along the arcs `right` and
    /// `left` beside it, each through its middle. A square end runs straight across the
    /// axis; at an L corner the ends are cut as the layers are, with `mitre` as the whole
    /// wall on the mitre.
    fn strip(&self, right: f64, left: f64, mitre: bool) -> Profile {
        corner::strip(
            &self.body,
            &self.start,
            &self.end,
            self.z,
            right,
            left,
            mitre,
        )
    }

    /// The faces of the butting walls the notches of the layer `layer` lie between, along
    /// the axis.
    fn notch_sides(&self, layer: usize) -> Vec<[corner::Curve; 2]> {
        self.notches
            .iter()
            .filter(|notch| notch.layer == layer)
            .map(Notch::sides)
            .collect()
    }

    /// The pieces of the strip between `right` and `left` across the axis that are left
    /// where the notches of the layer `layer` cut it away, along the axis; a piece that the
    /// notches leave no length is dropped.
    fn pieces(&self, right: f64, left: f64, layer: usize) -> Vec<Profile> {
        self.piece_ends(right, left, layer)
            .iter()
            .map(|(start, end)| corner::strip(&self.body, start, end, self.z, right, left, false))
            .collect()
    }

    /// The [`pieces`](Self::pieces) with the names of their faces: `faces` on the right
    /// and the left face, the wall's ends or the notches at the ends of each piece
    /// ([`WallBody::layer_solids`]).
    fn named_pieces(
        &self,
        right: f64,
        left: f64,
        layer: usize,
        faces: &[String; 2],
    ) -> Vec<(Profile, FaceNames)> {
        self.piece_ends(right, left, layer)
            .iter()
            .map(|(start, end)| self.named_strip(start, end, right, left, faces))
            .collect()
    }

    /// The cuts at the start and the end of each piece of the strip between `right` and
    /// `left` across the axis that the notches of the layer `layer` leave, along the axis;
    /// a piece without length on the strip ([`corner::has_length`]) is dropped.
    fn piece_ends(&self, right: f64, left: f64, layer: usize) -> Vec<(EndCut, EndCut)> {
        let notches: Vec<&Notch> = self
            .notches
            .iter()
            .filter(|notch| notch.layer == layer)
            .collect();
        let mut starts = vec![self.start.clone()];
        let mut ends = Vec::new();
        for notch in notches {
            ends.push(notch.before());
            starts.push(notch.after());
        }
        ends.push(self.end.clone());
        starts
            .into_iter()
            .zip(ends)
            .filter(|(start, end)| corner::has_length(&self.body, start, end, right, left))
            .collect()
    }

    /// The strip between `right` and `left` from `start` to `end` with the names of its
    /// faces: `faces` on the right and the left face, `start` and `end` at the wall's ends,
    /// `notch` at a notch, `bottom` and `top`.
    fn named_strip(
        &self,
        start: &EndCut,
        end: &EndCut,
        right: f64,
        left: f64,
        faces: &[String; 2],
    ) -> (Profile, FaceNames) {
        let (profile, sides) =
            corner::sided_strip(&self.body, start, end, self.z, right, left, false);
        let cut_name = |cut: &EndCut, wall_end: &str| match cut {
            EndCut::Notch { .. } => "notch".to_string(),
            _ => wall_end.to_string(),
        };
        let edges = sides
            .into_iter()
            .map(|side| match side {
                StripSide::Right => faces[0].clone(),
                StripSide::Left => faces[1].clone(),
                StripSide::Start => cut_name(start, "start"),
                StripSide::End => cut_name(end, "end"),
            })
            .collect();
        let names = FaceNames {
            edges,
            bottom: "bottom".to_string(),
            top: "top".to_string(),
        };
        (profile, names)
    }
}

/// The name of a long face of a layer: `outer` on the wall's own face, otherwise the
/// layer boundary `boundary` ([`WallBody::layer_solids`]).
fn side_name(on_wall_face: bool, outer: &str, boundary: usize) -> String {
    if on_wall_face {
        outer.to_string()
    } else {
        format!("boundary-{boundary}")
    }
}

/// How the cut plane meets a wall ([`WallBody::plan_cut`]).
enum Section {
    /// The plane lies below the wall.
    Above,
    /// The wall lies below the plane: the outline of its footprint seen from above.
    Below(Vec<[f64; 2]>),
    /// The plane cuts the wall at this footprint.
    Cut(Box<Footprint>),
}

/// Neighbouring layers of a wall that show as one area in its plan cut.
struct CutGroup {
    /// Indices of the layers, counted from 0 at the left face.
    layers: Vec<usize>,
    /// ID of their Building Material; `None` without one.
    material: Option<String>,
    /// The faces of the layers across the axis, from the left face of the first to the
    /// right face of the last: one more than layers.
    faces: Vec<f64>,
}

impl CutGroup {
    /// The right face of the group across the axis.
    fn right(&self) -> f64 {
        self.faces[self.faces.len() - 1]
    }

    /// The left face of the group across the axis.
    fn left(&self) -> f64 {
        self.faces[0]
    }
}

/// Height of the floor plan's cut plane above the elevation of its Storey (metres); fixed
/// in M3, set per View from M14 on.
pub const CUT_PLANE_HEIGHT: f64 = 1.1;

/// Largest distance of a chord from its arc when a plan polygon is split into a polyline
/// for display (metres).
pub const CHORD_TOLERANCE: f64 = 0.001;

/// What the floor plan shows of a wall ([`WallBody::plan_cut`]).
#[derive(Debug, Clone, PartialEq)]
pub enum PlanCut {
    /// The cut plane cuts the wall: its cut areas from the left face to the right one.
    Cut(Vec<CutArea>),
    /// The wall lies below the cut plane: the outline of its footprint seen from above, as
    /// a closed polyline (view lines), its corners without repeating the first.
    Below(Vec<[f64; 2]>),
    /// The wall lies above the cut plane and does not appear.
    Above,
}

/// One area of a wall's cut: a layer, or neighbouring layers of the same Building
/// Material, which show as one area without a line between them.
#[derive(Debug, Clone, PartialEq)]
pub struct CutArea {
    /// Indices of the layers, counted from 0 at the left face.
    pub layers: Vec<usize>,
    /// ID of the layers' Building Material; `None` without one.
    pub material: Option<String>,
    /// The closed polygon of the area, its corners without repeating the first.
    pub polygon: Vec<[f64; 2]>,
}

/// Display mesh of one 3D Object as flat sequences that three.js takes over directly as
/// a `BufferGeometry`.
///
/// Every face has its own vertices (sharp edges). Triangles run counter-clockwise seen
/// from outside, and normals point outwards.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayMesh {
    /// ID of the 3D Object the mesh was made from.
    pub entity_id: String,
    /// Vertex positions as consecutive x, y, z in project coordinates (metres).
    pub positions: Vec<f32>,
    /// Unit normal per vertex as consecutive x, y, z.
    pub normals: Vec<f32>,
    /// Every three indices into the vertices form one triangle.
    pub indices: Vec<u32>,
    /// The triangles by the name of the face of the solid they lie on (ADR 0007), like
    /// the groups of a three.js `BufferGeometry`: one group per name, in the order of
    /// [`Solid::face_names`], each a range of `indices` right after the one before; together
    /// they hold every triangle once. A name whose faces the solid lost (cut away by a
    /// difference) has no group.
    pub groups: Vec<FaceGroup>,
}

/// The triangles of a [`DisplayMesh`] on the faces of one name: a range of its `indices`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceGroup {
    /// The name of the faces ([`FaceNames`]).
    pub name: String,
    /// Position of the group's first index in `indices`.
    pub start: u32,
    /// Number of the group's indices, three per triangle.
    pub count: u32,
}

/// Error of the geometry interface, for every engine alike; it carries no CAD-kernel
/// types.
#[derive(Debug, Clone, PartialEq)]
pub enum GeometryError {
    /// The wall's axis is inclined (its end points lie at different heights); walls are
    /// built from horizontal axes only.
    InclinedWallAxis { entity_id: String },
    /// An operation of the solid lies outside what the geometry engine can build. The
    /// engine checks this before the CAD kernel sees the solid.
    InvalidSolid {
        entity_id: String,
        defect: SolidDefect,
    },
    /// The CAD kernel could not turn the solid into a display mesh.
    Engine { entity_id: String, message: String },
}

/// What makes a [`Solid`] invalid for an engine ([`GeometryError::InvalidSolid`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolidDefect {
    /// A coordinate of a profile or an extrusion vector is not a number or beyond the
    /// largest extent the engine builds.
    OutOfRange,
    /// A profile has no segment, a segment is shorter than the smallest dimension the
    /// engine builds, or an arc's three points (nearly) lie on one line.
    Degenerate,
    /// A profile's last segment does not end where its first one starts.
    NotClosed,
    /// A profile crosses or touches itself.
    SelfIntersecting,
    /// An extrusion vector does not point upwards by at least the smallest dimension the
    /// engine builds.
    NotUpward,
    /// An extrusion does not have one name per segment of its profile ([`FaceNames`]).
    Unnamed,
}

impl fmt::Display for SolidDefect {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::OutOfRange => "a coordinate is not a number or too far away",
            Self::Degenerate => "a profile segment is too short or an arc too flat",
            Self::NotClosed => "a profile is not closed",
            Self::SelfIntersecting => "a profile crosses or touches itself",
            Self::NotUpward => "an extrusion does not point upwards",
            Self::Unnamed => "an extrusion does not have one name per profile segment",
        })
    }
}

impl fmt::Display for GeometryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InclinedWallAxis { entity_id } => write!(
                formatter,
                "wall `{entity_id}` has an inclined axis: walls are built from horizontal axes only"
            ),
            Self::InvalidSolid { entity_id, defect } => {
                write!(formatter, "solid of `{entity_id}` is invalid: {defect}")
            }
            Self::Engine { entity_id, message } => write!(
                formatter,
                "geometry engine failed for `{entity_id}`: {message}"
            ),
        }
    }
}

impl Error for GeometryError {}

/// Replaceable geometry kernel with general operations (ADR 0006): turns a [`Solid`] into
/// a display mesh, its triangles grouped by the names of the solid's faces (ADR 0007).
/// What a solid is made from (walls and other building elements) is neutral code in this
/// crate, so a new engine only has to build the operations.
pub trait GeometryEngine {
    /// Builds the display mesh of `solid` and gives it the ID `entity_id` of the
    /// 3D Object it belongs to.
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError>;
}

/// Builds every wall the Project Kernel offers typed wall parameters for and returns the
/// display mesh of each of its layers, cut at its L corners, or one error for a wall that
/// fails, in the order of the snapshot's 3D Objects. A wall without readable parameters is
/// left out; the kernel
/// reports it as a Validation Error.
pub fn wall_meshes(
    engine: &dyn GeometryEngine,
    snapshot: &ProjectSnapshot,
) -> Vec<Result<DisplayMesh, GeometryError>> {
    let walls = derive_wall_parameters(snapshot);
    walls
        .iter()
        .flat_map(
            |wall| match WallBody::joined(wall, &walls).display_meshes(engine) {
                Ok(meshes) => meshes.into_iter().map(Ok).collect(),
                Err(error) => vec![Err(error)],
            },
        )
        .collect()
}
