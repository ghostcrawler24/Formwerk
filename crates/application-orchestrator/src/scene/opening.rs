//! The window and the door as components of the scene (Bauteil-Quelle, #331), from the
//! Project Kernel's typed opening parameters: on the Storey of their wall, under their own
//! cache key, and the data of the opening the tools work with. Their hole is no body of
//! theirs but cut out of the layers of the wall (`wall.rs`, through
//! `WallParameters::openings`), so it stays where the opening itself is hidden. In the floor
//! plan an opening is the area of its hole across the wall (#332), which a click hits and the
//! selection highlights. Their own bodies (frame, glass, leaf) and lines come with #333 and
//! #335; until then they have none.

use geometry::{GeometryEngine, WallBody, WallOpening};
use project_kernel::{
    OpeningParameters, ProjectSnapshot, derive_opening_parameters, derive_wall_parameters,
};

use super::plan::PlanAttributes;
use super::source::{ComponentSource, PlanPieces};
use super::types::{GeometryHint, OpeningKind, OutlineKind, SceneMesh, SceneOpening, SceneOutline};
use crate::AiAccess;

/// The windows and doors of `snapshot` whose wall has typed wall parameters, as components
/// of the scene, in the kernel's order.
pub(super) fn opening_sources(snapshot: &ProjectSnapshot) -> Vec<Box<dyn ComponentSource>> {
    let walls = derive_wall_parameters(snapshot);
    derive_opening_parameters(snapshot)
        .into_iter()
        .filter_map(|opening| {
            let wall = walls
                .iter()
                .find(|wall| wall.entity_id() == opening.host_id())?;
            Some(Box::new(OpeningSource {
                outline: WallOpening::from(&opening).plan_outline(&WallBody::from(wall)),
                pen: wall.cut_contour_pen(),
                base_storey: wall.base_storey().to_string(),
                opening,
            }) as Box<dyn ComponentSource>)
        })
        .collect()
}

/// A window or door of the scene, on the Base Storey `base_storey` of its wall, with the area
/// `outline` of its hole in the floor plan, drawn with the pen `pen` of the wall's contour.
struct OpeningSource {
    opening: OpeningParameters,
    base_storey: String,
    outline: Vec<[f64; 2]>,
    pen: u32,
}

impl ComponentSource for OpeningSource {
    fn entity_id(&self) -> &str {
        self.opening.entity_id()
    }

    /// The Base Storey of its wall: a Subblock has none of its own.
    fn base_storey(&self) -> &str {
        &self.base_storey
    }

    /// The kernel's cache key of the opening.
    fn cache_key(&self) -> &str {
        self.opening.metadata().cache_key()
    }

    /// None yet: the hole is the wall's.
    fn bodies(&self, _engine: &dyn GeometryEngine) -> Result<Vec<SceneMesh>, GeometryHint> {
        Ok(Vec::new())
    }

    /// The area of its hole across the wall, which a click hits; no lines yet, the hole
    /// shows in the cut of the wall.
    fn plan_pieces(&self, _cut_z: f64, _attributes: &PlanAttributes) -> PlanPieces {
        PlanPieces {
            outlines: (!self.outline.is_empty())
                .then(|| SceneOutline {
                    entity_id: self.opening.entity_id().to_string(),
                    points: self.outline.clone(),
                    pen: self.pen,
                    kind: OutlineKind::Cut,
                })
                .into_iter()
                .collect(),
            ..PlanPieces::default()
        }
    }

    fn scene_opening(&self) -> Option<SceneOpening> {
        let opening = &self.opening;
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
            warning: opening.has_warning(),
            locked: false,
            ai_access: AiAccess::Free,
        })
    }
}
