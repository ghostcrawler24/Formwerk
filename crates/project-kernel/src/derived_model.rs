//! Das abgeleitete Modell eines Stands (M26, #496): the typed parameters of all walls, slabs
//! and openings of a [`ProjectSnapshot`], derived together once (ADR 0004). Whoever needs
//! more than one kind of them, or needs them at several places, derives the model once and
//! shares it, e.g. all component sources of a scene in an `Arc`. The snapshot does not keep
//! it, and it is never updated in part: another snapshot has another model.

use std::collections::HashMap;

use crate::ProjectSnapshot;
use crate::component::opening::typed::{
    OpeningParameters, OpeningsByWall, derive_opening_parameters,
};
use crate::component::slab::typed::{SlabParameters, derive_slab_parameters};
use crate::derivation::{WallParameters, wall_parameters};

/// The typed parameters of every wall, slab and opening of a snapshot whose values are
/// readable, each kind as its own function gives it and in the same order:
/// [`crate::derive_wall_parameters`], [`crate::derive_slab_parameters`] and
/// [`crate::derive_opening_parameters`], which stay for a caller that needs only one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedModel {
    walls: Vec<WallParameters>,
    slabs: Vec<SlabParameters>,
    openings: Vec<OpeningParameters>,
    /// The position in `walls` of the first wall with each ID.
    wall_positions: HashMap<String, usize>,
}

impl DerivedModel {
    /// Derives everything of `snapshot`; the openings once, also for the walls that host
    /// them.
    pub fn of(snapshot: &ProjectSnapshot) -> Self {
        let openings = derive_opening_parameters(snapshot);
        let walls = wall_parameters(snapshot, &OpeningsByWall::of(&openings));
        let mut wall_positions = HashMap::with_capacity(walls.len());
        for (position, wall) in walls.iter().enumerate() {
            wall_positions
                .entry(wall.entity_id().to_string())
                .or_insert(position);
        }
        Self {
            slabs: derive_slab_parameters(snapshot),
            walls,
            openings,
            wall_positions,
        }
    }

    /// The walls, each with the openings it hosts ([`WallParameters::openings`]).
    pub fn walls(&self) -> &[WallParameters] {
        &self.walls
    }

    pub fn slabs(&self) -> &[SlabParameters] {
        &self.slabs
    }

    /// The windows and doors of all walls.
    pub fn openings(&self) -> &[OpeningParameters] {
        &self.openings
    }

    /// The wall with the ID `id`, the first one if several have it; `None` for a wall
    /// without readable values and for any other ID.
    pub fn wall(&self, id: &str) -> Option<&WallParameters> {
        self.wall_positions
            .get(id)
            .map(|&position| &self.walls[position])
    }
}
