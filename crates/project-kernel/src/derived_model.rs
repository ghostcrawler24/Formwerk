//! Das abgeleitete Modell eines Stands (M26, #496, #497): the typed parameters of all walls,
//! slabs, stairs and openings of a [`ProjectSnapshot`] and the bodies that decide which of them
//! are cut against each other, derived together once (ADR 0004). Whoever needs more than one
//! kind of them, or needs them at several places, derives the model once and shares it, e.g. all
//! component sources of a scene in an `Arc`, the geometry and the quantities of the
//! Bauteil-Liste ([`crate::component_quantities`]). The snapshot does not keep it:
//! another snapshot has another model. The one of the state after a change is made from the
//! model before and the records that changed ([`DerivedModel::after`], #631): it derives only
//! the components the change concerns and is the same as deriving all of them.
//!
//! A further Component Kind with a body of its own gets its typed parameters as one more
//! [`ById`] here and its arm where they are derived (`derive_except`), which names every kind.
//! If its components are cut against others, its module gives the area for that
//! ([`crate::component::ComponentModule::join_plan`]) and names the kinds
//! ([`crate::component::ComponentModule::cut_against`]); the rule stands in
//! `intersection_group.rs`. What its parameters depend on, the inputs of its cache key name
//! (`changed_entities.rs`).

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::ProjectSnapshot;
use crate::changed_entities::{ChangedEntities, Dependencies};
use crate::component::component_module;
use crate::component::opening::corner::OpeningCorner;
use crate::component::opening::typed::{OpeningParameters, OpeningsByWall, opening_with_inputs};
use crate::component::slab::typed::{SlabParameters, slab_with_inputs};
use crate::component::stair::typed::{StairParameters, stair_with_inputs};
use crate::component_kind::ComponentKind;
use crate::derivation::{WallParameters, wall_with_inputs};
use crate::host_chain::HostChain;
use crate::intersection_group::{JoinBodies, JoinBody};

/// The typed parameters of every wall, slab, stair and opening of a snapshot whose values are
/// readable, each kind as its own function gives it and in the same order:
/// [`crate::derive_wall_parameters`], [`crate::derive_slab_parameters`],
/// [`crate::derive_stair_parameters`] and [`crate::derive_opening_parameters`], which stay for a
/// caller that needs only one kind.
///
/// The default is the model of a state without any 3D Object.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct DerivedModel {
    walls: ById<WallParameters>,
    slabs: ById<SlabParameters>,
    stairs: ById<StairParameters>,
    openings: ById<OpeningParameters>,
    join_bodies: JoinBodies,
    /// By the position of the 3D Object in the snapshot; none in a model without some of its
    /// walls ([`Self::with_walls`]), which is that of no snapshot.
    dependencies: Vec<Arc<Dependencies>>,
}

/// The model [`DerivedModel::after`] gives.
#[derive(Debug)]
pub struct DerivedAgain {
    model: DerivedModel,
    components: Vec<String>,
}

impl DerivedAgain {
    /// The model, the same [`DerivedModel::of`] gives.
    pub fn model(&self) -> &DerivedModel {
        &self.model
    }

    pub fn into_model(self) -> DerivedModel {
        self.model
    }

    /// The IDs of the walls, slabs, stairs, windows and doors that were derived for it, also of
    /// those whose values are not readable, in the order of the snapshot's 3D Objects. All others
    /// are taken from the model before.
    pub fn components(&self) -> &[String] {
        &self.components
    }
}

impl DerivedModel {
    /// Derives everything of `snapshot`: the openings once, also for the walls that host
    /// them, and the [`JoinBody`] of each component once, for its own parameters and those of
    /// its partners.
    pub fn of(snapshot: &ProjectSnapshot) -> Self {
        Self::default()
            .derive_except(snapshot, snapshot, vec![None; snapshot.objects().len()])
            .into_model()
    }

    /// The model of `after`, exactly as [`Self::of`] gives it, made from this one, the model of
    /// the state `before` (#631). A component is derived again if one of the entities in its
    /// cache key changed or is another one now, or if it is cut against others; an opening also
    /// takes its wall along. In doubt all are ([`ChangedEntities::between`]).
    ///
    /// Nothing is kept beside the two states and this model. Whoever holds several models, e.g.
    /// one per view, gives each its own state before.
    pub fn after(&self, before: &ProjectSnapshot, after: &ProjectSnapshot) -> DerivedAgain {
        let is_of_before = self.dependencies.len() == before.objects().len();
        let changed = (is_of_before && !before.objects().is_empty())
            .then(|| ChangedEntities::between(before, after))
            .flatten();
        let kept = match changed {
            Some(changed) => self.unchanged(before, after, changed),
            None => vec![None; after.objects().len()],
        };
        self.derive_except(before, after, kept)
    }

    /// For each 3D Object of `after` its position in `before`, the state of this model, if
    /// nothing its cache key names is among `changed` and a search finds the same for it.
    fn unchanged(
        &self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
        mut changed: ChangedEntities,
    ) -> Vec<Option<usize>> {
        let mut kept: Vec<Option<usize>> = after
            .objects()
            .iter()
            .enumerate()
            .map(|(position, object)| {
                // Mostly the lists are the same or shifted by a few.
                let at = |position: usize| {
                    let before = before.objects().get(position);
                    before.is_some_and(|before| before.record_path() == object.record_path())
                };
                if at(position) {
                    Some(position)
                } else {
                    before.object_position_at(object.record_path())
                }
            })
            .collect();
        if changed.is_empty() {
            return kept;
        }
        // What a search finds is no change of an entity, but whoever names the component, e.g.
        // the wall of an opening, has what was found in its key too.
        let found_others: Vec<&str> = after
            .objects()
            .iter()
            .zip(&kept)
            .filter(|(object, kept)| {
                kept.is_some_and(|kept| self.dependencies[kept].finds_others(after, object))
            })
            .map(|(object, _)| object.id())
            .collect();
        changed.extend(found_others);
        for position in &mut kept {
            *position = position.filter(|kept| self.dependencies[*kept].are_without(&changed));
        }
        kept
    }

    /// The model of `snapshot` with the components taken from this one, that of `before`, that
    /// `kept` holds a position in its state for, by the position in `snapshot`, and all others
    /// derived.
    fn derive_except(
        &self,
        before: &ProjectSnapshot,
        snapshot: &ProjectSnapshot,
        mut kept: Vec<Option<usize>>,
    ) -> DerivedAgain {
        let objects = || snapshot.objects().iter().enumerate();
        let mut dependencies = vec![Arc::<Dependencies>::default(); snapshot.objects().len()];

        let mut openings = Vec::new();
        // The walls with the hole of an opening that is not as before.
        let mut walls_with_others: HashSet<String> = HashSet::new();
        let still_there: HashSet<usize> = kept.iter().copied().flatten().collect();
        for (opening, position) in self.openings.with_positions() {
            if !still_there.contains(&position) {
                walls_with_others.extend(walls_of(before, opening));
            }
        }
        for (position, object) in objects() {
            if !matches!(object.kind(), ComponentKind::Window | ComponentKind::Door) {
                continue;
            }
            let opening = if let Some(kept) = kept[position] {
                dependencies[position] = Arc::clone(&self.dependencies[kept]);
                self.openings.at(kept).cloned()
            } else {
                let (opening, inputs) = opening_with_inputs(snapshot, object);
                dependencies[position] = Arc::new(Dependencies::of(snapshot, object, &inputs));
                let walls = opening.iter().flat_map(|it| walls_of(snapshot, it));
                walls_with_others.extend(walls);
                opening
            };
            openings.extend(opening.map(|opening| (position, opening)));
        }
        let openings = ById::of(openings, OpeningParameters::entity_id);

        let join_bodies = JoinBodies::after(snapshot, &self.join_bodies, &kept);
        for (position, object) in objects() {
            let has_others = |kept: &usize| {
                walls_with_others.contains(object.id())
                    || !join_bodies.has_partners_of(position, &self.join_bodies, *kept)
            };
            let has_a_body = matches!(object.kind(), ComponentKind::Wall | ComponentKind::Slab);
            kept[position] = kept[position].filter(|kept| !has_a_body || !has_others(kept));
        }

        let by_wall = OpeningsByWall::of(&openings.entries);
        let (mut walls, mut slabs, mut stairs) = (Vec::new(), Vec::new(), Vec::new());
        for (position, object) in objects() {
            if !matches!(
                object.kind(),
                ComponentKind::Wall | ComponentKind::Slab | ComponentKind::Stair
            ) {
                continue;
            }
            if let Some(kept) = kept[position] {
                dependencies[position] = Arc::clone(&self.dependencies[kept]);
                walls.extend(self.walls.at(kept).map(|wall| (position, wall.clone())));
                slabs.extend(self.slabs.at(kept).map(|slab| (position, slab.clone())));
                stairs.extend(self.stairs.at(kept).map(|stair| (position, stair.clone())));
                continue;
            }
            let (Some(module), Some((record, json))) = (
                component_module(object.kind()),
                snapshot.object_record(object),
            ) else {
                continue;
            };
            let partners = join_bodies.all_partners(position);
            let inputs = module.cache_inputs(snapshot, json, &partners);
            dependencies[position] = Arc::new(Dependencies::of(snapshot, object, &inputs));
            match object.kind() {
                ComponentKind::Wall => {
                    let met = join_bodies.partners(position, &ComponentKind::Slab);
                    let wall = wall_with_inputs(snapshot, record, json, &by_wall, met, &inputs);
                    walls.extend(wall.map(|wall| (position, wall)));
                }
                ComponentKind::Slab => {
                    let met = join_bodies.partners(position, &ComponentKind::Wall);
                    let slab = slab_with_inputs(snapshot, record, json, met, &inputs);
                    slabs.extend(slab.map(|slab| (position, slab)));
                }
                ComponentKind::Stair => {
                    let stair = stair_with_inputs(snapshot, record, json, &inputs);
                    stairs.extend(stair.map(|stair| (position, stair)));
                }
                // Passed over above: the openings are derived already, the others have no typed
                // parameters.
                ComponentKind::Window
                | ComponentKind::Door
                | ComponentKind::Freeform
                | ComponentKind::GenericObject
                | ComponentKind::Part
                | ComponentKind::Other(_) => {}
            }
        }

        let components = objects()
            .filter(|(position, _)| kept[*position].is_none())
            .filter(|(position, _)| dependencies[*position].is_known())
            .map(|(_, object)| object.id().to_string())
            .collect();
        DerivedAgain {
            model: Self {
                walls: ById::of(walls, WallParameters::entity_id),
                slabs: ById::of(slabs, SlabParameters::entity_id),
                stairs: ById::of(stairs, StairParameters::entity_id),
                openings,
                join_bodies,
                dependencies,
            },
            components,
        }
    }

    /// The model with only the walls that `keep` holds for, e.g. those on a Storey of the
    /// project; everything else as it is.
    pub fn with_walls(&self, keep: impl Fn(&WallParameters) -> bool) -> Self {
        let walls = self
            .walls
            .with_positions()
            .filter(|(wall, _)| keep(wall))
            .map(|(wall, position)| (position, wall.clone()));
        Self {
            walls: ById::of(walls.collect(), WallParameters::entity_id),
            slabs: self.slabs.clone(),
            stairs: self.stairs.clone(),
            openings: self.openings.clone(),
            join_bodies: self.join_bodies.clone(),
            dependencies: Vec::new(),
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

/// The IDs of the walls that hold the parameters of `opening` in `snapshot`: its host, and of a
/// corner window the wall of its second leg, each with all the hosts above it.
fn walls_of(snapshot: &ProjectSnapshot, opening: &OpeningParameters) -> Vec<String> {
    let leg = opening.corner().and_then(OpeningCorner::leg);
    std::iter::once(opening.host_id())
        .chain(leg.map(OpeningParameters::host_id))
        .filter_map(|id| snapshot.first_object(id))
        .flat_map(|host| {
            let above = HostChain::of(snapshot, host);
            std::iter::once(host)
                .chain(above.hosts().iter().copied())
                .map(|host| host.id().to_string())
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The typed parameters of one Component Kind in the order of the snapshot's 3D Objects, found
/// by their ID without walking through them.
#[derive(Debug, Clone, PartialEq)]
struct ById<T> {
    entries: Vec<T>,
    /// For each of `entries` the position of its 3D Object in the snapshot, ascending.
    objects: Vec<usize>,
    /// The position in `entries` of the first one with each ID.
    positions: HashMap<String, usize>,
}

impl<T> Default for ById<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            objects: Vec::new(),
            positions: HashMap::new(),
        }
    }
}

impl<T> ById<T> {
    /// Of `entries`, each with the position of its 3D Object.
    fn of(entries: Vec<(usize, T)>, id: impl Fn(&T) -> &str) -> Self {
        let mut positions = HashMap::with_capacity(entries.len());
        for (position, (_, entry)) in entries.iter().enumerate() {
            positions.entry(id(entry).to_string()).or_insert(position);
        }
        let (objects, entries) = entries.into_iter().unzip();
        Self {
            entries,
            objects,
            positions,
        }
    }

    fn get(&self, id: &str) -> Option<&T> {
        self.positions
            .get(id)
            .map(|&position| &self.entries[position])
    }

    /// The parameters of the 3D Object at the position `object`.
    fn at(&self, object: usize) -> Option<&T> {
        let position = self.objects.binary_search(&object).ok()?;
        Some(&self.entries[position])
    }

    /// Each entry with the position of its 3D Object.
    fn with_positions(&self) -> impl Iterator<Item = (&T, usize)> {
        self.entries.iter().zip(self.objects.iter().copied())
    }
}
