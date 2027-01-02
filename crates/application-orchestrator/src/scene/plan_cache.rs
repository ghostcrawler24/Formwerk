//! The floor plan kept in memory (#624): the pieces of each component as they were made last,
//! and the Plan Key under which the UI knows them.
//!
//! The pieces follow from four things, and only a component for which one of them is another
//! is asked for them again: its cache key, which holds its record and everything else that
//! shapes it (its neighbours, its openings, its Assembly), the height of the cut plane, what it
//! asked the [`PlanAttributes`] for, i.e. CAD Attributes and what the view shows (its core only,
//! simplified, a hole closed), and which of its cut areas the plan draws ([`CutAreas`]). Every
//! floor plan of a state asks here, also those of its Saved Views (#583), so the pieces of a
//! component are kept once for each form a view shows. Those no view shows at the moment stay as
//! long as the component does, so an Umbau-Filter switched there and back makes none anew (#666).
//!
//! What a view only draws otherwise, the Darstellung (#666, ADR 0024), is not kept: another pen or
//! Line Type goes on the pieces when they are drawn ([`PieceLook`]), colours and what is hidden
//! stand beside them in the scene.
//!
//! The Plan Key names what is drawn, not what it was made from: a component whose neighbour
//! changed keeps its key where its own floor plan stays the same, e.g. a slab in which a wall
//! moved.
//!
//! The third key, the Plan-Geometrie-Schlüssel (#662, ADR 0024), names the form alone, and under
//! it lie the triangles (`plan_geometry.rs`). They are cut only for a form nobody has: not in
//! another Pen Set or with another look, not for what the Umbau-Filter or a Layer hid for a while,
//! and not in another state, e.g. of a comparison, where the component looks the same. What a view
//! leaves out of the pieces (a hole closed, no hatches, wireframe) is another form.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;

use super::mesh_store::MeshStore;
use super::plan::{Answer, CutAreas, PieceLook, PlanAttributes, PlanTables};
use super::plan_geometry::{PlanGeometry, geometry_key};
use super::source::{ComponentSource, PlanPieces};
use crate::profile::Profiler;

/// Length of a Plan Key and of a Plan-Geometrie-Schlüssel: 128 bits as hex digits, like a Mesh
/// Key.
const KEY_LENGTH: usize = 32;

/// `hash` as the text of one of these keys.
pub(super) fn key_text(hash: &blake3::Hash) -> String {
    hash.to_hex()[..KEY_LENGTH].to_string()
}

/// How many forms of a component that no view of the state shows stay in memory, those shown last:
/// enough to switch between a few filters and options, without keeping each one a CAD Attribute
/// had while it was edited.
const UNUSED_FORMS: usize = 4;

/// The pieces of the components of one state.
#[derive(Default)]
pub(super) struct PlanCache {
    /// By the cache key of the component and the height of the cut plane (its bits), in each
    /// form of it, first those a view of the state shows.
    kept: HashMap<(String, u64), Vec<Arc<KeptPlan>>>,
    /// Those of the state before that no view has asked for yet.
    before: HashMap<(String, u64), Vec<Arc<KeptPlan>>>,
}

impl PlanCache {
    /// Begins the floor plans of the next state: whatever they do not use is forgotten with
    /// [`PlanCache::end_state`].
    pub(super) fn begin_state(&mut self) {
        self.before = std::mem::take(&mut self.kept);
    }

    /// Forgets the pieces of every component the state just made does not have. Of its
    /// `components`, each with its cache key and the height of its cut plane, the last
    /// [`UNUSED_FORMS`] stay that no floor plan of it drew, whether another one shows the
    /// component or none does: shown again they are as before.
    pub(super) fn end_state<'a>(&mut self, components: impl Iterator<Item = (&'a str, f64)>) {
        for (cache_key, cut_z) in components {
            let key = (cache_key.to_string(), cut_z.to_bits());
            if let Some(unused) = self.before.remove(&key) {
                let kept = self.kept.entry(key).or_default();
                kept.extend(unused.into_iter().take(UNUSED_FORMS));
            }
        }
        self.before.clear();
    }

    /// Whether the pieces [`Self::plan_of`] gives are in memory; they stay there then, like those
    /// drawn.
    pub(super) fn has(
        &mut self,
        component: &dyn ComponentSource,
        cut_z: f64,
        cut_areas: CutAreas,
        attributes: &PlanAttributes,
    ) -> bool {
        let key = (component.cache_key().to_string(), cut_z.to_bits());
        self.index_of(&key, cut_areas, attributes).is_some()
    }

    /// Where the pieces with `attributes` and `cut_areas` stand in `kept` under `key`, from now on
    /// if they are of the state before; `None` if they are not in memory.
    fn index_of(
        &mut self,
        key: &(String, u64),
        cut_areas: CutAreas,
        attributes: &PlanAttributes,
    ) -> Option<usize> {
        let position = |plans: &Vec<Arc<KeptPlan>>| {
            plans
                .iter()
                .position(|plan| plan.cut_areas == cut_areas && plan.holds_with(attributes))
        };
        if let Some(index) = self.kept.get(key).and_then(position) {
            return Some(index);
        }
        let before = self.before.get_mut(key)?;
        // In their order: the first are those shown last.
        let plan = before.remove(position(before)?);
        let kept = self.kept.entry(key.clone()).or_default();
        kept.push(plan);
        Some(kept.len() - 1)
    }

    /// Has the pieces `other` has in memory too, for the next state.
    pub(super) fn share(&mut self, other: &Self) {
        for (key, plans) in &other.kept {
            let kept = self.kept.entry(key.clone()).or_default();
            for plan in plans {
                if !kept.iter().any(|known| Arc::ptr_eq(known, plan)) {
                    kept.push(Arc::clone(plan));
                }
            }
        }
    }

    /// The triangles of all pieces in memory, by their Plan-Geometrie-Schlüssel.
    pub(super) fn geometry(&self) -> impl Iterator<Item = (String, Arc<PlanGeometry>)> {
        let plans = self.kept.values().flatten();
        plans.map(|plan| (plan.geometry_key.clone(), Arc::clone(&plan.geometry)))
    }

    /// The pieces of `component` with the cut plane at the height `cut_z`, with `attributes` and
    /// the cut areas `cut_areas`: those kept, or made now, with the triangles another form or
    /// `known` has under the same key or cut now, which `profiler` counts.
    pub(super) fn plan_of(
        &mut self,
        component: &dyn ComponentSource,
        cut_z: f64,
        cut_areas: CutAreas,
        attributes: &PlanAttributes,
        known: &MeshStore,
        profiler: &Profiler,
    ) -> &KeptPlan {
        let key = (component.cache_key().to_string(), cut_z.to_bits());
        let in_memory = self.index_of(&key, cut_areas, attributes);
        let before = self.before.get(&key);
        let kept = self.kept.entry(key).or_default();
        let index = in_memory.unwrap_or_else(|| {
            let triangles = |geometry_key: &str| {
                kept.iter()
                    .chain(before.into_iter().flatten())
                    .find(|plan| plan.geometry_key == geometry_key)
                    .map(|plan| Arc::clone(&plan.geometry))
                    .or_else(|| known.plan_geometry(geometry_key))
            };
            let plan = KeptPlan::of(component, cut_z, cut_areas, attributes, triangles, profiler);
            kept.push(Arc::new(plan));
            kept.len() - 1
        });
        &kept[index]
    }

    /// Forgets everything, e.g. when the project is closed.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The pieces of the floor plan of a component in one form.
pub(super) struct KeptPlan {
    cut_areas: CutAreas,
    /// With `cut_areas`, the lines and the symbols together in `lines`.
    pieces: PlanPieces,
    /// How many of its lines come before the symbols.
    line_count: usize,
    /// What the attributes answered while the pieces were made.
    answers: Vec<Answer>,
    /// The hash of the component's ID and its pieces.
    content: blake3::Hash,
    geometry_key: String,
    geometry: Arc<PlanGeometry>,
}

impl KeptPlan {
    /// The pieces made now, with the triangles `known` has under their Plan-Geometrie-Schlüssel or
    /// cut now.
    fn of(
        component: &dyn ComponentSource,
        cut_z: f64,
        cut_areas: CutAreas,
        attributes: &PlanAttributes,
        known: impl FnOnce(&str) -> Option<Arc<PlanGeometry>>,
        profiler: &Profiler,
    ) -> Self {
        profiler.planned();
        let (mut pieces, answers) =
            attributes.answers_to(|attributes| component.plan_pieces(cut_z, attributes));
        let line_count = pieces.lines.len();
        pieces.lines.append(&mut pieces.symbols);
        cut_areas.keep_in(&mut pieces.cut_polygons);
        let geometry_key = geometry_key(component.entity_id(), &pieces);
        let geometry =
            known(&geometry_key).unwrap_or_else(|| Arc::new(PlanGeometry::of(&pieces, profiler)));
        Self {
            cut_areas,
            content: content_of(component.entity_id(), &pieces),
            pieces,
            line_count,
            answers,
            geometry_key,
            geometry,
        }
    }

    /// Whether the pieces drawn with `attributes` are these.
    fn holds_with(&self, attributes: &PlanAttributes) -> bool {
        self.answers
            .iter()
            .all(|answer| attributes.still_gives(answer))
    }

    /// The pieces of the component `entity_id`, whose plan this is, drawn with `look`.
    pub(super) fn drawn_with(&self, entity_id: &str, look: &PieceLook<'_>) -> DrawnPieces<'_> {
        if look.leaves_as_is() {
            return DrawnPieces {
                pieces: Cow::Borrowed(&self.pieces),
                content: self.content,
            };
        }
        let mut pieces = self.pieces.clone();
        look.draw(&mut pieces, self.line_count);
        DrawnPieces {
            content: content_of(entity_id, &pieces),
            pieces: Cow::Owned(pieces),
        }
    }

    /// The Plan-Geometrie-Schlüssel of the component.
    pub(super) fn geometry_key(&self) -> &str {
        &self.geometry_key
    }

    /// The triangles of its polygons.
    pub(super) fn geometry(&self) -> &Arc<PlanGeometry> {
        &self.geometry
    }
}

/// The pieces of a component as a floor plan draws them.
pub(super) struct DrawnPieces<'c> {
    pub(super) pieces: Cow<'c, PlanPieces>,
    /// The hash of the component's ID and these pieces.
    content: blake3::Hash,
}

impl DrawnPieces<'_> {
    /// The key of the pieces alone, see [`ScenePlanKey::pieces_key`](super::types::ScenePlanKey).
    pub(super) fn pieces_key(&self) -> String {
        key_text(&self.content)
    }

    /// The Plan Key of the component, whose pieces are drawn with the entries `tables` they
    /// name, in the colour `color` instead of those of its pens and with the areas filled with
    /// `fill`, if its view says so: blake3 over all of it, 128 bits as hex.
    pub(super) fn plan_key(
        &self,
        tables: &PlanTables,
        color: Option<&str>,
        fill: Option<&str>,
    ) -> String {
        key_text(&hash_of(&(self.content.as_bytes(), tables, color, fill)))
    }
}

/// The hash of the ID of a component and its pieces, as the scene names them.
fn content_of(entity_id: &str, pieces: &PlanPieces) -> blake3::Hash {
    hash_of(&(
        entity_id,
        &pieces.cut_polygons,
        &pieces.outlines,
        &pieces.lines,
    ))
}

/// blake3 over `content` as JSON: every field the UI gets counts, also one added later.
pub(super) fn hash_of(content: &impl Serialize) -> blake3::Hash {
    let json = serde_json::to_vec(content).expect("the types of the scene can be written as JSON");
    blake3::hash(&json)
}
