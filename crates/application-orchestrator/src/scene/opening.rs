//! The window and the door as components of the scene (Bauteil-Quelle, #331), from the
//! Project Kernel's typed opening parameters: on the Storey of their wall, under their own
//! cache key, and the data of the opening the tools work with. Their hole is no body of
//! theirs but cut out of the layers of the wall (`wall.rs`, through
//! `WallParameters::openings`), so it stays where the opening itself is hidden. In the floor
//! plan an opening is the area of its hole across the wall (#332), which a click hits and the
//! selection highlights. A window has its own body since #333 (`geometry::WindowBody`): one
//! mesh with its ID, its groups `frame`, `glass`, `sill-interior` and `sill-exterior` (and of a
//! divided window, #341, `mullion`, `transom` and `sash` with the Surface of the frame) each with
//! the Surface of its Building Material, and the lines of its parts in the floor plan. A door
//! has its own since #335 (`geometry::DoorBody`): one mesh with its ID, its groups
//! `door-frame`, `leaf`, and since #336 `leaf-glass` (the Surface of the glazing of its cutout,
//! or of the leaf all of glass) and `handle`, and in the floor plan its cut frame and its
//! symbol, each opened leaf and its swing arc. A corner window (#440) is one component with
//! the body of both legs, an area in the floor plan for each and its corner in
//! `SceneOpening::corner`; the partner wall cuts the second leg out of itself.

use std::sync::Arc;

use geometry::{
    DoorBody, GeometryEngine, PlanLine, PlanLineKind, WallBody, WallOpening, WindowBody,
};
use project_kernel::{
    DerivedModel, OpeningParameters, OpeningReveal, OpeningShape, WallParameters,
};

use super::plan::PlanAttributes;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    GeometryHint, LineKind, OpeningKind, OutlineKind, SceneCorner, SceneFaceGroup, SceneLine,
    SceneMesh, SceneOpening, SceneOutline, SceneReveal, WallEnd,
};
use crate::AiAccess;

/// The windows and doors of `derived` whose wall has typed wall parameters, as components
/// of the scene, in the kernel's order.
pub(super) fn opening_sources(derived: &Arc<DerivedModel>) -> Vec<Box<dyn ComponentSource>> {
    derived
        .openings()
        .iter()
        .enumerate()
        .filter_map(|(index, opening)| {
            let wall = derived.wall(opening.host_id())?;
            // The area of each leg of a corner window in its wall (#440).
            let leg = opening.corner().and_then(|corner| {
                let leg = corner.leg()?;
                Some((leg, derived.wall(leg.host_id())?))
            });
            // Whole, and with the core of its wall only (#588).
            let outlines = |core_only| {
                std::iter::once((opening, wall))
                    .chain(leg)
                    .map(|(opening, wall)| plan_outline(opening, wall, core_only))
                    .filter(|outline| !outline.is_empty())
                    .collect()
            };
            let cut_off = |wall| WallBody::from(wall).plan_faces_cut_off(true);
            Some(Box::new(OpeningSource {
                outlines: [outlines(false), outlines(true)],
                core_cut_off: [
                    cut_off(wall),
                    leg.map_or([None; 2], |(_, wall)| cut_off(wall)),
                ],
                pen: wall.cut_contour_pen(),
                base_storey: wall.base_storey().to_string(),
                index,
                derived: Arc::clone(derived),
            }) as Box<dyn ComponentSource>)
        })
        .collect()
}

/// The area of the hole of `opening` in the floor plan of `wall` between its ends, of a leg of
/// a corner window up to the corner and not beyond it like its hole (#440).
fn plan_outline(
    opening: &OpeningParameters,
    wall: &WallParameters,
    core_only: bool,
) -> Vec<[f64; 2]> {
    let hole = WallOpening {
        ends: opening.ends(),
        ..WallOpening::from(opening)
    };
    hole.plan_outline_shown(&WallBody::from(wall), core_only)
}

/// A window or door of the scene, the one at `index` of the openings of `derived`, on the Base
/// Storey `base_storey` of its wall, with the areas `outlines` of its hole in the floor plan
/// (one, or one per leg of a corner window), whole and with the core of the wall only, drawn
/// with the pen `pen` of the wall's contour. `core_cut_off` is where its lines end with the core
/// only (#588), in its wall and in the one of the second leg.
struct OpeningSource {
    index: usize,
    derived: Arc<DerivedModel>,
    base_storey: String,
    outlines: [Vec<Vec<[f64; 2]>>; 2],
    core_cut_off: [[Option<f64>; 2]; 2],
    pen: u32,
}

impl OpeningSource {
    fn opening(&self) -> &OpeningParameters {
        &self.derived.openings()[self.index]
    }
}

impl ComponentSource for OpeningSource {
    fn entity_id(&self) -> &str {
        self.opening().entity_id()
    }

    /// The Base Storey of its wall: a Subblock has none of its own.
    fn base_storey(&self) -> &str {
        &self.base_storey
    }

    /// The kernel's cache key of the opening.
    fn cache_key(&self) -> &str {
        self.opening().metadata().cache_key()
    }

    /// The one mesh of a window with its frame, glass and sills (#333), none for an empty
    /// window without sills; of a door with its frame and leaf (#335). The hole is the wall's.
    fn bodies(&self, engine: &dyn GeometryEngine) -> Result<Vec<SceneMesh>, GeometryHint> {
        let mesh = if self.opening().window().is_some() {
            WindowBody::from(self.opening()).display_mesh(engine)
        } else if self.opening().door().is_some() {
            DoorBody::from(self.opening()).display_mesh(engine)
        } else {
            return Ok(Vec::new());
        };
        mesh.map(|mesh| {
            mesh.map(|mesh| SceneMesh::of_opening(mesh, self.opening()))
                .into_iter()
                .collect()
        })
        .map_err(|error| GeometryHint {
            entity_id: self.opening().entity_id().to_string(),
            message: error.to_string(),
        })
    }

    /// The area of its hole across the wall, which a click hits, and the lines of the parts of
    /// a window in the pen of the wall's contour (#333): what the cut plane cuts as contour,
    /// what lies below it as view lines; of a door (#335) likewise its frame, then its symbol,
    /// each opened leaf and its swing arc, as symbol lines in the pen of its swing symbol
    /// (#336), without one in the same pen.
    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        let core_only = attributes.core_only();
        let [cut_off, leg_cut_off] = if core_only {
            self.core_cut_off
        } else {
            [[None; 2]; 2]
        };
        let plan_lines: Vec<PlanLine> = if self.opening().window().is_some() {
            WindowBody::from(self.opening()).plan_lines_between(cut_z, cut_off, leg_cut_off)
        } else if self.opening().door().is_some() {
            DoorBody::from(self.opening()).plan_lines_between(cut_z, cut_off)
        } else {
            Vec::new()
        };
        // The symbol of a door in its own pen (#336), else in that of the wall's contour.
        let symbol_pen = self
            .opening()
            .door()
            .and_then(|door| door.swing_symbol().pen())
            .unwrap_or(self.pen);
        let lines = plan_lines
            .into_iter()
            .map(|line| SceneLine {
                entity_id: self.opening().entity_id().to_string(),
                pen: match line.kind {
                    PlanLineKind::Symbol => symbol_pen,
                    _ => self.pen,
                },
                points: line.points,
                kind: match line.kind {
                    PlanLineKind::View => LineKind::View,
                    PlanLineKind::Symbol => LineKind::Symbol,
                    _ => LineKind::Contour,
                },
                layer: None,
                line_type: None,
            })
            .collect();
        PlanPieces {
            lines,
            outlines: self.outlines[usize::from(core_only)]
                .iter()
                .map(|outline| SceneOutline {
                    entity_id: self.opening().entity_id().to_string(),
                    points: outline.clone(),
                    pen: self.pen,
                    kind: OutlineKind::Cut,
                })
                .collect(),
            ..PlanPieces::default()
        }
    }

    fn scene_opening(&self) -> Option<SceneOpening> {
        let opening = self.opening();
        Some(SceneOpening {
            entity_id: opening.entity_id().to_string(),
            host_id: opening.host_id().to_string(),
            kind: match opening.kind() {
                project_kernel::OpeningKind::Window => OpeningKind::Window,
                project_kernel::OpeningKind::Door => OpeningKind::Door,
            },
            center_distance: opening.center_distance(),
            width: opening.width(),
            bottom: opening.bottom(),
            top: opening.top(),
            ends: opening.ends(),
            exterior_side: opening.exterior_side().map(Into::into),
            hinge_side: opening.door().map(|door| door.hinge_side().into()),
            swing_side: opening.door().map(|door| door.swing_side().into()),
            protrudes: (!opening.protrudes().is_empty()).then(|| {
                opening
                    .protrudes()
                    .iter()
                    .map(|&direction| direction.into())
                    .collect()
            }),
            locked: false,
            ai_access: AiAccess::Free,
            reveal: scene_reveal(opening.reveal()),
            corner: scene_corner(opening),
            shape: (opening.shape() != OpeningShape::Rectangle)
                .then(|| opening.shape().value().to_string()),
            arch_rise: matches!(
                opening.shape(),
                OpeningShape::SegmentalArch | OpeningShape::RoundArch
            )
            .then(|| opening.arch_rise()),
        })
    }
}

/// The corner of the corner window `opening` in the scene (#440); `None` for any other
/// opening.
fn scene_corner(opening: &OpeningParameters) -> Option<SceneCorner> {
    let corner = opening.corner()?;
    let leg = corner.leg()?;
    Some(SceneCorner {
        partner_id: corner.partner_id().to_string(),
        end: if corner.at() == 0 {
            WallEnd::Start
        } else {
            WallEnd::End
        },
        leg_width: leg.width(),
        leg_ends: leg.ends(),
        post_width: corner.post(),
    })
}

/// The reveal `reveal` in the scene (#343); `None` for a straight one without rebate and
/// wrapped layer.
fn scene_reveal(reveal: &OpeningReveal) -> Option<SceneReveal> {
    (*reveal != OpeningReveal::default()).then(|| SceneReveal {
        interior_angle: reveal.interior_angle(),
        exterior_angle: reveal.exterior_angle(),
        head_angle: reveal.head_angle(),
        sill_angle: reveal.sill_angle(),
        rebate_depth: reveal.rebate_depth(),
        wrap_layer: reveal.wrap_layer().map(|layer| layer as u32 + 1),
    })
}

impl SceneMesh {
    /// The scene mesh of the display mesh of the window or door `opening`: each group with
    /// the Surface of the Building Material of its part (the glass transparent by its
    /// Surface), none for a part without one.
    fn of_opening(mesh: geometry::DisplayMesh, opening: &OpeningParameters) -> Self {
        let parts = opening.window();
        let door = opening.door();
        let surface_of = |name: &str| {
            match name {
                "frame" | "mullion" | "transom" | "sash" => parts?.frame()?.surface(),
                "glass" => parts?.glazing()?.surface(),
                "sill-interior" => parts?.sill_interior()?.surface(),
                "sill-exterior" => parts?.sill_exterior()?.surface(),
                "door-frame" => door?.frame().surface(),
                "leaf" => door?.leaf().surface(),
                "leaf-glass" => door?.leaf().glass_surface(),
                _ => None,
            }
            .map(str::to_string)
        };
        Self {
            groups: mesh
                .groups
                .iter()
                .map(|group| SceneFaceGroup {
                    name: group.name.clone(),
                    start: group.start,
                    count: group.count,
                    surface_id: surface_of(&group.name),
                })
                .collect(),
            entity_id: mesh.entity_id,
            positions: mesh.positions,
            normals: mesh.normals,
            indices: mesh.indices,
            layer_index: 0,
            surface_id: surface_of(if door.is_some() {
                "door-frame"
            } else {
                "frame"
            }),
            wireframe: false,
            locked: false,
            ai_access: AiAccess::Free,
            proposed: None,
        }
    }
}
