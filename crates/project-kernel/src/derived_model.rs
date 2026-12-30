//! Das abgeleitete Modell eines Stands (M26, #496, #497): the typed parameters of all walls,
//! slabs, stairs and openings of a [`ProjectSnapshot`] and the bodies that decide which of them
//! are cut against each other, derived together once (ADR 0004). Whoever needs more than one
//! kind of them, or needs them at several places, derives the model once and shares it, e.g. all
//! component sources of a scene in an `Arc`, the geometry and the quantities of the
//! Bauteil-Liste ([`crate::component_quantities`]). The snapshot does not keep it, and it is
//! never updated in part: another snapshot has another model.
//!
//! A further Component Kind with a body of its own gets its typed parameters as one more
//! [`ById`] here. If its components are cut against others, its module gives the area for that
//! ([`crate::component::ComponentModule::join_plan`]) and names the kinds
//! ([`crate::component::ComponentModule::cut_against`]); the rule stands in
//! `intersection_group.rs`.

use std::collections::HashMap;

use crate::ProjectSnapshot;
use crate::component::opening::typed::{
    OpeningParameters, OpeningsByWall, derive_opening_parameters,
};
use crate::component::slab::typed::{SlabParameters, slab_parameters};
use crate::component::stair::typed::{StairParameters, derive_stair_parameters};
use crate::derivation::{WallParameters, wall_parameters};
use crate::intersection_group::{JoinBodies, JoinBody};

/// The typed parameters of every wall, slab, stair and opening of a snapshot whose values are
/// readable, each kind as its own function gives it and in the same order:
/// [`crate::derive_wall_parameters`], [`crate::derive_slab_parameters`],
/// [`crate::derive_stair_parameters`] and [`crate::derive_opening_parameters`], which stay for a
/// caller that needs only one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct DerivedModel {
    walls: ById<WallParameters>,
    slabs: ById<SlabParameters>,
    stairs: ById<StairParameters>,
    openings: ById<OpeningParameters>,
    join_bodies: JoinBodies,
}

impl DerivedModel {
    /// Derives everything of `snapshot`: the openings once, also for the walls that host
    /// them, and the [`JoinBody`] of each component once, for its own parameters and those of
    /// its partners.
    pub fn of(snapshot: &ProjectSnapshot) -> Self {
        let openings = derive_opening_parameters(snapshot);
        let join_bodies = JoinBodies::of(snapshot);
        Self {
            walls: ById::of(
                wall_parameters(snapshot, &OpeningsByWall::of(&openings), &join_bodies),
                WallParameters::entity_id,
            ),
            slabs: ById::of(
                slab_parameters(snapshot, &join_bodies),
                SlabParameters::entity_id,
            ),
            stairs: ById::of(
                derive_stair_parameters(snapshot),
                StairParameters::entity_id,
            ),
            openings: ById::of(openings, OpeningParameters::entity_id),
            join_bodies,
        }
    }

    /// The model with only the walls that `keep` holds for, e.g. those on a Storey of the
    /// project; everything else as it is.
    pub fn with_walls(&self, keep: impl Fn(&WallParameters) -> bool) -> Self {
        let walls = self.walls().iter().filter(|wall| keep(wall)).cloned();
        Self {
            walls: ById::of(walls.collect(), WallParameters::entity_id),
            ..self.clone()
        }
    }

    /// The walls, each with the openings it hosts ([`WallParameters::openings`]).
    pub fn walls(&self) -> &[WallParameters] {
        &self.walls.entries
    }

    pub fn slabs(&self) -> &[SlabParameters] {
        &self.slabs.entries
    }

    /// The stairs whose layout can be made ([`crate::StairLayout::of`]).
    pub fn stairs(&self) -> &[StairParameters] {
        &self.stairs.entries
    }

    /// The windows and doors of all walls.
    pub fn openings(&self) -> &[OpeningParameters] {
        &self.openings.entries
    }

    /// The wall with the ID `id`, the first one if several have it; `None` for a wall
    /// without readable values and for any other ID.
    pub fn wall(&self, id: &str) -> Option<&WallParameters> {
        self.walls.get(id)
    }

    /// The slab with the ID `id`, like [`Self::wall`].
    pub fn slab(&self, id: &str) -> Option<&SlabParameters> {
        self.slabs.get(id)
    }

    /// The stair with the ID `id`, like [`Self::wall`].
    pub fn stair(&self, id: &str) -> Option<&StairParameters> {
        self.stairs.get(id)
    }

    /// The window or door with the ID `id`, like [`Self::wall`].
    pub fn opening(&self, id: &str) -> Option<&OpeningParameters> {
        self.openings.get(id)
    }

    /// The body of every component that can be cut against one of another kind (#316) with the
    /// partners it is cut against, in the order of the snapshot's 3D Objects; also of one
    /// without readable typed parameters, as long as it has a bounding box.
    pub fn join_bodies(&self) -> impl Iterator<Item = &JoinBody> {
        self.join_bodies.iter()
    }
}

/// The typed parameters of one Component Kind in the order of the snapshot's 3D Objects, found
/// by their ID without walking through them.
#[derive(Debug, Clone, PartialEq)]
struct ById<T> {
    entries: Vec<T>,
    /// The position in `entries` of the first one with each ID.
    positions: HashMap<String, usize>,
}

impl<T> ById<T> {
    fn of(entries: Vec<T>, id: impl Fn(&T) -> &str) -> Self {
        let mut positions = HashMap::with_capacity(entries.len());
        for (position, entry) in entries.iter().enumerate() {
            positions.entry(id(entry).to_string()).or_insert(position);
        }
        Self { entries, positions }
    }

    fn get(&self, id: &str) -> Option<&T> {
        self.positions
            .get(id)
            .map(|&position| &self.entries[position])
    }
}
