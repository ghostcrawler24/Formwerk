//! The slab as a component of the scene (Bauteil-Quelle, #303): one body per layer from the
//! Project Kernel's typed slab parameters, cut by the walls that meet it (#316), its contour
//! in the floor plan and the data of the slab the tools work with. A slope arrow (#314) shows
//! in plan as two lines in pen 1: its shaft, [`SLOPE_ARROW_LENGTH`] long from its
//! start along its direction, and its head at the far end; a slope divider (#315) as a line
//! in pen 1 from one end to the other.

use std::sync::Arc;

use geometry::{GeometryEngine, SlabBody, WallBody};
use project_kernel::{DerivedModel, SlabParameters, SlabSlope};

use super::mesh_store::{ComponentMesh, MeshGeometry};
use super::plan::PlanAttributes;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    GeometryHint, LineKind, OutlineKind, SceneCutPolygon, SceneFaceGroup, SceneHatchOrientation,
    SceneLine, SceneOutline, SceneSlab, SceneSlope, SceneSlopeDivider,
};
use crate::AiAccess;

/// Pen of the slope arrows and slope dividers of a slab, whatever its contour pen (#471).
const SLOPE_PEN: u32 = 1;

/// Length of the shaft of a slope arrow in plan (metres).
const SLOPE_ARROW_LENGTH: f64 = 1.0;
/// Length of each of the two strokes of the head of a slope arrow (metres), and the angle
/// they make with the shaft (degrees).
const SLOPE_ARROW_HEAD: (f64, f64) = (0.2, 25.0);

/// The slabs of `derived` as components of the scene, in the kernel's order.
pub(super) fn slab_sources(derived: &Arc<DerivedModel>) -> Vec<Box<dyn ComponentSource>> {
    (0..derived.slabs().len())
        .map(|index| {
            Box::new(SlabSource {
                index,
                derived: Arc::clone(derived),
            }) as Box<dyn ComponentSource>
        })
        .collect()
}

/// A slab of the scene, the one at `index` of the slabs of `derived`, cut by the walls that
/// meet it.
struct SlabSource {
    index: usize,
    derived: Arc<DerivedModel>,
}

impl SlabSource {
    fn slab(&self) -> &SlabParameters {
        &self.derived.slabs()[self.index]
    }
}

impl ComponentSource for SlabSource {
    fn entity_id(&self) -> &str {
        self.slab().entity_id()
    }

    fn base_storey(&self) -> &str {
        self.slab().base_storey()
    }

    /// The kernel's cache key of the slab.
    fn cache_key(&self) -> &str {
        self.slab().metadata().cache_key()
    }

    /// One display mesh per layer, from the top down, each with the Surface of its Building
    /// Material and its groups of faces with that of their side, else the layer's (#478), cut
    /// by the walls that meet the slab.
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<ComponentMesh>, GeometryHint> {
        let slab = self.slab();
        SlabBody::from(slab)
            .display_meshes_meeting(&WallBody::meeting(slab, &self.derived), engine)
            .map(|meshes| {
                meshes
                    .into_iter()
                    .enumerate()
                    .map(|(index, mesh)| {
                        let surface_id = slab
                            .layers()
                            .get(index)
                            .and_then(|layer| layer.surface())
                            .map(str::to_string);
                        let groups = mesh
                            .groups
                            .iter()
                            .map(|group| SceneFaceGroup {
                                name: group.name.clone(),
                                start: group.start,
                                count: group.count,
                                surface_id: slab
                                    .side_surface(&group.name)
                                    .or(surface_id.as_deref())
                                    .map(str::to_string),
                            })
                            .collect();
                        ComponentMesh {
                            surface_id,
                            geometry: MeshGeometry {
                                positions: mesh.positions,
                                normals: mesh.normals,
                                indices: mesh.indices,
                                groups,
                                edges: mesh.edges,
                            },
                        }
                    })
                    .collect()
            })
            .map_err(|error| GeometryHint {
                entity_id: slab.entity_id().to_string(),
                message: error.to_string(),
            })
    }

    /// The contour of the slab, its outline with its arcs as chords (#304), in its contour pen
    /// and Line Type (#471): seen from above (`view`) below the cut plane, as the contour of its
    /// cut where the plane cuts it; nothing above it. Each cut-out is one more closed line in
    /// the same pen and Line Type (#307); slope arrows and slope dividers are solid in pen 1.
    /// With a cover hatch whose Hatch Pattern exists, the outline is hatched (#320), without
    /// the cut-outs. No cut fill yet (#305).
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        let slab = self.slab();
        let top = slab.top();
        let bottom = top - slab.thickness();
        let (outline_kind, line_kind) = if top <= cut_z {
            (OutlineKind::View, LineKind::View)
        } else if bottom < cut_z {
            (OutlineKind::Cut, LineKind::Contour)
        } else {
            return PlanPieces::default();
        };
        // Its arcs split into chords; the exact outline with its bulges is the scene slab's.
        let body = SlabBody::from(slab);
        let points = body.plan_outline();
        let closed = |points: &[[f64; 2]]| {
            let mut closed = points.to_vec();
            closed.extend(points.first());
            closed
        };
        let line_type = attributes.line_type(slab.cut_contour_line_type());
        let line = |points: &[[f64; 2]]| SceneLine {
            entity_id: slab.entity_id().to_string(),
            points: closed(points),
            pen: slab.cut_contour_pen(),
            kind: line_kind,
            layer: None,
            line_type: line_type.map(|line_type| line_type.id().to_string()),
        };
        let cutouts = body.plan_cutouts();
        let mut lines = vec![line(&points)];
        lines.extend(cutouts.iter().map(|cutout| line(cutout)));
        lines.extend(
            slab.slopes()
                .iter()
                .flat_map(arrow_lines)
                .chain(
                    slab.slope_dividers()
                        .iter()
                        .map(|&[from, to]| vec![from, to]),
                )
                .map(|points| SceneLine {
                    entity_id: slab.entity_id().to_string(),
                    points,
                    pen: SLOPE_PEN,
                    kind: line_kind,
                    layer: None,
                    line_type: None,
                }),
        );
        // What a hatch or a mark fills leaves the cut-outs open; the outline a click hits does not.
        let area = with_holes(&points, &cutouts);
        let cut_polygons = slab
            .cover_hatch()
            .filter(|cover| attributes.has_hatch_pattern(cover.hatch_pattern()))
            .map(|cover| {
                let frame = cover.frame();
                SceneCutPolygon {
                    entity_id: slab.entity_id().to_string(),
                    layers: Vec::new(),
                    points: area.clone(),
                    hatch_pattern_id: cover.hatch_pattern().to_string(),
                    foreground_pen: cover.foreground_pen(),
                    background_pen: cover.background_pen(),
                    hatch_orientation: SceneHatchOrientation {
                        origin: frame.origin,
                        x_axis: frame.x_axis,
                        y_axis: frame.y_axis,
                    },
                }
            })
            .into_iter()
            .collect();
        PlanPieces {
            cut_polygons,
            outlines: vec![SceneOutline {
                entity_id: slab.entity_id().to_string(),
                points,
                pen: slab.cut_contour_pen(),
                kind: outline_kind,
            }],
            lines,
            symbols: Vec::new(),
            areas: if cutouts.is_empty() {
                Vec::new()
            } else {
                vec![area]
            },
        }
    }

    fn scene_slab(&self) -> Option<SceneSlab> {
        let slab = self.slab();
        Some(SceneSlab {
            entity_id: slab.entity_id().to_string(),
            outline: slab.outline().iter().map(Into::into).collect(),
            cutouts: (!slab.cutouts().is_empty()).then(|| {
                slab.cutouts()
                    .iter()
                    .map(|ring| ring.iter().map(Into::into).collect())
                    .collect()
            }),
            thickness: slab.thickness(),
            top: slab.top(),
            locked: false,
            ai_access: AiAccess::Free,
            slopes: (!slab.slopes().is_empty()).then(|| {
                slab.slopes()
                    .iter()
                    .map(|slope| SceneSlope {
                        start: slope.start,
                        direction: slope.direction,
                        slope: slope.slope,
                        layer: slope.layer,
                    })
                    .collect()
            }),
            slope_dividers: (!slab.slope_dividers().is_empty()).then(|| {
                slab.slope_dividers()
                    .iter()
                    .map(|&[from, to]| SceneSlopeDivider { from, to })
                    .collect()
            }),
        })
    }
}

/// The polygon `outline` with the `holes` inside it as one ring, which the even-odd rule of
/// the plan (and a triangulation) fills like the outline without the holes: each hole hangs
/// on the ring by a bridge there and back, from its leftmost corner straight to the left to the
/// nearest edge of the ring so far, and runs against the outline. The holes are taken from
/// left to right, so no bridge crosses a hole still to come. A hole whose bridge meets no edge
/// (one not inside the outline) stays out.
fn with_holes(outline: &[[f64; 2]], holes: &[Vec<[f64; 2]>]) -> Vec<[f64; 2]> {
    let area = |ring: &[[f64; 2]]| {
        ring.iter()
            .zip(ring.iter().cycle().skip(1))
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
    };
    let leftmost = |ring: &[[f64; 2]]| {
        (0..ring.len())
            .min_by(|&a, &b| {
                ring[a][0]
                    .total_cmp(&ring[b][0])
                    .then(ring[a][1].total_cmp(&ring[b][1]))
            })
            .unwrap_or(0)
    };
    let mut holes: Vec<&Vec<[f64; 2]>> = holes.iter().filter(|hole| hole.len() >= 3).collect();
    holes.sort_by(|a, b| a[leftmost(a)][0].total_cmp(&b[leftmost(b)][0]));
    let outer = area(outline);
    let mut ring = outline.to_vec();
    for hole in holes {
        let mut hole = hole.clone();
        if area(&hole) * outer > 0.0 {
            hole.reverse();
        }
        let start = leftmost(&hole);
        let corner = hole[start];
        // The nearest crossing of the line to the left of the corner with an edge of the ring;
        // an edge counts from its first point on, without its last.
        let mut nearest: Option<(f64, usize, [f64; 2])> = None;
        for index in 0..ring.len() {
            let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
            if (a[1] > corner[1]) == (b[1] > corner[1]) {
                continue;
            }
            let x = a[0] + (corner[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            let distance = corner[0] - x;
            if distance >= 0.0 && nearest.is_none_or(|(nearest, ..)| distance < nearest) {
                nearest = Some((distance, index, [x, corner[1]]));
            }
        }
        let Some((_, index, bridge)) = nearest else {
            continue;
        };
        let mut joined = ring[..=index].to_vec();
        joined.push(bridge);
        joined.extend(hole[start..].iter().chain(&hole[..start]));
        joined.extend([corner, bridge]);
        joined.extend(&ring[index + 1..]);
        ring = joined;
    }
    ring
}

/// The lines of the arrow of `slope` in plan: its shaft from the start along the direction,
/// then its head.
fn arrow_lines(slope: &SlabSlope) -> [Vec<[f64; 2]>; 2] {
    let [x, y] = slope.start;
    let [dx, dy] = slope.direction;
    let tip = [x + SLOPE_ARROW_LENGTH * dx, y + SLOPE_ARROW_LENGTH * dy];
    [vec![slope.start, tip], arrow_head(tip, slope.direction)]
}

/// The head of an arrow in plan with its `tip` along `direction` (of length 1), from one
/// stroke's end over the tip to the other's; the Walking Line of a stair has the same (#606).
pub(super) fn arrow_head(tip: [f64; 2], [dx, dy]: [f64; 2]) -> Vec<[f64; 2]> {
    let (length, degrees) = SLOPE_ARROW_HEAD;
    let stroke = |sign: f64| {
        let (sin, cos) = (sign * degrees).to_radians().sin_cos();
        // Back from the tip, the direction turned by the angle.
        [
            tip[0] - length * (dx * cos - dy * sin),
            tip[1] - length * (dx * sin + dy * cos),
        ]
    };
    vec![stroke(1.0), tip, stroke(-1.0)]
}
