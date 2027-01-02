//! Wand trifft Decke (#316): where the foot or head of a wall lies in a slab, the layers of
//! both are cut against each other like the layers of two walls at an L corner or T joint.
//! A layer loses what the body of a layer of the other component takes from it where that
//! layer ranks above it: the Schichtart first (a core against a finish), then the
//! intersection priority of the Building Materials (#179). Between layers of the same rank the
//! slab's layer runs through and the wall's layer ends at it. Only layers that overlap in
//! height are cut; which wall meets which slab the Project Kernel decides
//! (`WallParameters::intersected_slabs`, `SlabParameters::intersected_walls`), so there is no
//! plan math here. The faces a cut makes are named `notch`, as where a T joint cuts a layer
//! away (ADR 0007). Nothing of it is stored.

use std::cmp::Ordering;

use project_kernel::plane::TOLERANCE;
use project_kernel::{DerivedModel, SlabParameters, WallParameters};

use crate::corner::layer_precedence;
use crate::{
    DisplayMesh, FaceNames, GeometryEngine, GeometryError, LayerKind, SlabBody, Solid, WallBody,
};

/// Name of the faces where a layer is cut by a layer of a wall or slab it meets.
const NOTCH: &str = "notch";

impl WallBody {
    /// The walls of `derived` the slab `slab` meets (`SlabParameters::intersected_walls`),
    /// each with its L corners and T joints ([`WallBody::joined`]), since the slab is cut by
    /// the wall's layers as they are; of its openings only those whose holes reach into the slab
    /// (`SlabParameters::holes`, #633), the others would only be cut for nothing.
    pub fn meeting(slab: &SlabParameters, derived: &DerivedModel) -> Vec<WallBody> {
        slab.intersected_walls()
            .iter()
            .filter_map(|id| derived.wall(id))
            .map(|wall| {
                let mut body = WallBody::joined(wall, derived);
                body.openings
                    .retain(|opening| slab.holes().contains(&opening.entity_id));
                body
            })
            .collect()
    }

    /// The wall's [`layer_solids`](Self::layer_solids), each cut by the layers of the slabs
    /// among `slabs` that overlap it in height and rank above it or the same (see the module):
    /// a [`Solid::Difference`] with each of their bodies, whose faces are all named `notch`.
    /// Without such a layer the solid stays as it is.
    pub fn layer_solids_meeting(&self, slabs: &[SlabBody]) -> Result<Vec<Solid>, GeometryError> {
        let others: Vec<MeetingLayer> = slabs.iter().flat_map(SlabBody::meeting_layers).collect();
        Ok(self
            .meeting_layers()?
            .into_iter()
            .map(|layer| layer.cut_by(&others, |rank| rank != Ordering::Less))
            .collect())
    }

    /// The display meshes of the wall's [`layer_solids_meeting`](Self::layer_solids_meeting)
    /// the slabs `slabs`, one per layer, built by `engine`; the first error if one fails.
    pub fn display_meshes_meeting(
        &self,
        slabs: &[SlabBody],
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
        self.layer_solids_meeting(slabs)?
            .iter()
            .map(|solid| engine.tessellate(solid, &self.entity_id))
            .collect()
    }

    /// The layer solids with their heights, from the axis up by the height.
    fn meeting_layers(&self) -> Result<Vec<MeetingLayer>, GeometryError> {
        let bottom = self.axis_start[2];
        Ok(self
            .layer_solids()?
            .into_iter()
            .enumerate()
            .map(|(index, solid)| MeetingLayer {
                solid,
                bottom,
                top: bottom + self.height,
                rank: (self.layer_kind(index), self.layer_priority(index)),
            })
            .collect())
    }
}

impl SlabBody {
    /// The slabs of `derived` the wall `wall` meets (`WallParameters::intersected_slabs`).
    pub fn meeting(wall: &WallParameters, derived: &DerivedModel) -> Vec<SlabBody> {
        wall.intersected_slabs()
            .iter()
            .filter_map(|id| derived.slab(id))
            .map(SlabBody::from)
            .collect()
    }

    /// The slab's [`layer_solids`](Self::layer_solids), each cut by the layers of the walls
    /// among `walls` that overlap it in height and rank above it (see the module): a
    /// [`Solid::Difference`] with each of their bodies, whose faces are all named `notch`. A
    /// wall without solids (one with an inclined axis) cuts nothing.
    pub fn layer_solids_meeting(&self, walls: &[WallBody]) -> Vec<Solid> {
        let others: Vec<MeetingLayer> = walls
            .iter()
            .filter_map(|wall| wall.meeting_layers().ok())
            .flatten()
            .collect();
        self.meeting_layers()
            .into_iter()
            .map(|layer| layer.cut_by(&others, |rank| rank == Ordering::Greater))
            .collect()
    }

    /// The display meshes of the slab's [`layer_solids_meeting`](Self::layer_solids_meeting)
    /// the walls `walls`, one per layer, built by `engine`; the first error if one fails, its
    /// leaning faces checked first ([`check_leaning`](Self::check_leaning)).
    pub fn display_meshes_meeting(
        &self,
        walls: &[WallBody],
        engine: &dyn GeometryEngine,
    ) -> Result<Vec<DisplayMesh>, GeometryError> {
        self.check_slope()?;
        self.check_leaning()?;
        self.layer_solids_meeting(walls)
            .iter()
            .map(|solid| engine.tessellate(solid, &self.entity_id))
            .collect()
    }

    /// The layer solids with their heights, from the top face down; a layer in slope
    /// reaches from its lowest to its highest point (#314).
    fn meeting_layers(&self) -> Vec<MeetingLayer> {
        self.layer_solids()
            .into_iter()
            .zip(self.layer_extents())
            .enumerate()
            .map(|(index, (solid, [bottom, top]))| MeetingLayer {
                solid,
                bottom,
                top,
                rank: (self.layer_kind(index), self.layer_priority(index)),
            })
            .collect()
    }
}

/// A layer of a wall or slab where the other kind meets it: its solid, the heights of its
/// bottom and top, and its Schichtart and intersection priority.
struct MeetingLayer {
    solid: Solid,
    bottom: f64,
    top: f64,
    rank: (LayerKind, u32),
}

impl MeetingLayer {
    /// The layer's solid without the bodies of the layers among `others` that overlap it in
    /// height by more than [`TOLERANCE`] and whose rank against it (`Greater` above it)
    /// `cuts`, their faces named `notch`.
    fn cut_by(self, others: &[MeetingLayer], cuts: impl Fn(Ordering) -> bool) -> Solid {
        others
            .iter()
            .filter(|other| {
                other.top.min(self.top) - other.bottom.max(self.bottom) > TOLERANCE
                    && cuts(layer_precedence(other.rank, self.rank))
            })
            .fold(self.solid, |solid, other| {
                Solid::Difference(Box::new(solid), Box::new(named(&other.solid, NOTCH)))
            })
    }
}

/// `solid` with every face named `name`.
fn named(solid: &Solid, name: &str) -> Solid {
    match solid {
        Solid::Extrude {
            profile,
            vector,
            names,
        } => Solid::Extrude {
            profile: profile.clone(),
            vector: *vector,
            names: FaceNames {
                edges: vec![name.to_string(); names.edges.len()],
                bottom: name.to_string(),
                top: name.to_string(),
            },
        },
        Solid::Union(first, second) => {
            Solid::Union(Box::new(named(first, name)), Box::new(named(second, name)))
        }
        Solid::Difference(first, second) => {
            Solid::Difference(Box::new(named(first, name)), Box::new(named(second, name)))
        }
        Solid::Trim { solid, plane, .. } => Solid::Trim {
            solid: Box::new(named(solid, name)),
            plane: *plane,
            name: name.to_string(),
        },
        Solid::Placed { solid, placement } => Solid::Placed {
            solid: Box::new(named(solid, name)),
            placement: *placement,
        },
    }
}
