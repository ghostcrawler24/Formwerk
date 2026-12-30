//! The floor plan kept in memory (#624): the pieces of each component as they were made last,
//! and the Plan Key under which the UI knows them.
//!
//! The pieces follow from three things, and only a component for which one of them is another
//! is asked for them again: its cache key, which holds its record and everything else that
//! shapes it (its neighbours, its openings, its Assembly), the height of the cut plane, and the
//! CAD Attributes it asked the [`PlanAttributes`] for.
//!
//! The Plan Key names what is drawn, not what it was made from: a component whose neighbour
//! changed keeps its key where its own floor plan stays the same, e.g. a slab in which a wall
//! moved.
//!
//! The third key, the Plan-Geometrie-Schlüssel (#662, ADR 0024), names the form alone, and under
//! it lie the triangles (`plan_geometry.rs`). They are cut only for a form nobody has: not in
//! another Pen Set, not for what the Umbau-Filter or a Layer hid for a while, and not in another
//! state, e.g. of a comparison, where the component looks the same.

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;

use super::mesh_store::MeshStore;
use super::plan::{Answer, PlanAttributes, PlanTables};
use super::plan_geometry::{PlanGeometry, geometry_key};
use super::source::{ComponentSource, PlanPieces};
use crate::profile::Profiler;

/// Length of a Plan Key and of a Plan-Geometrie-Schlüssel: 128 bits as hex digits, like a Mesh
/// Key.
pub(super) const KEY_LENGTH: usize = 32;

/// The pieces of the components of one state.
#[derive(Default)]
pub(super) struct PlanCache {
    /// By the cache key of the component and the height of the cut plane (its bits).
    kept: HashMap<(String, u64), KeptPlan>,
    /// Those of the state before that no component has asked for yet.
    before: HashMap<(String, u64), KeptPlan>,
}

impl PlanCache {
    /// Begins the floor plans of the next state: whatever they do not use is forgotten with
    /// [`PlanCache::end_state`].
    pub(super) fn begin_state(&mut self) {
        self.before = std::mem::take(&mut self.kept);
    }

    /// Forgets the pieces the state just made does not have, except those of its components
    /// `hidden`, each with its cache key and the height of its cut plane: shown again they are
    /// as before.
    pub(super) fn end_state<'a>(&mut self, hidden: impl Iterator<Item = (&'a str, f64)>) {
        for (cache_key, cut_z) in hidden {
            let key = (cache_key.to_string(), cut_z.to_bits());
            if let Some(kept) = self.before.remove(&key) {
                self.kept.insert(key, kept);
            }
        }
        self.before.clear();
    }

    /// The pieces of `component` with the cut plane at the height `cut_z`, drawn with
    /// `attributes`: those kept, or made now, with the triangles `known` holds of the same form or
    /// cut now, which `profiler` counts.
    pub(super) fn plan_of(
        &mut self,
        component: &dyn ComponentSource,
        cut_z: f64,
        attributes: &PlanAttributes,
        known: &MeshStore,
        profiler: &Profiler,
    ) -> &KeptPlan {
        let key = (component.cache_key().to_string(), cut_z.to_bits());
        let kept = self.kept.remove(&key).or_else(|| self.before.remove(&key));
        let kept = match kept {
            Some(kept) if kept.holds_with(attributes) => kept,
            outdated => {
                let (pieces, answers) =
                    attributes.answers_to(|attributes| component.plan_pieces(cut_z, attributes));
                let geometry_key = geometry_key(component.entity_id(), &pieces);
                let geometry = outdated
                    .filter(|kept| kept.geometry_key == geometry_key)
                    .map(|kept| kept.geometry)
                    .or_else(|| known.plan_geometry(&geometry_key))
                    .unwrap_or_else(|| Arc::new(PlanGeometry::of(&pieces, profiler)));
                KeptPlan {
                    content: hash_of(&(
                        component.entity_id(),
                        &pieces.cut_polygons,
                        &pieces.outlines,
                        &pieces.lines,
                    )),
                    pieces,
                    answers,
                    geometry_key,
                    geometry,
                }
            }
        };
        self.kept.entry(key).or_insert(kept)
    }

    /// Forgets everything, e.g. when the project is closed.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The pieces of the floor plan of a component.
pub(super) struct KeptPlan {
    pieces: PlanPieces,
    /// What the attributes answered while the pieces were made.
    answers: Vec<Answer>,
    /// The hash of the component's ID and its pieces.
    content: blake3::Hash,
    geometry_key: String,
    geometry: Arc<PlanGeometry>,
}

impl KeptPlan {
    /// Whether the pieces drawn with `attributes` are these.
    fn holds_with(&self, attributes: &PlanAttributes) -> bool {
        self.answers
            .iter()
            .all(|answer| attributes.still_gives(answer))
    }

    pub(super) fn pieces(&self) -> &PlanPieces {
        &self.pieces
    }

    /// The Plan-Geometrie-Schlüssel of the component.
    pub(super) fn geometry_key(&self) -> &str {
        &self.geometry_key
    }

    /// The triangles of its polygons.
    pub(super) fn geometry(&self) -> &Arc<PlanGeometry> {
        &self.geometry
    }

    /// The Plan Key of the component, whose pieces are drawn with the entries `tables` they
    /// name and in the colour `renovation_color` of its Renovation Status, if the Pen Set
    /// draws with that: blake3 over all of it, 128 bits as hex.
    pub(super) fn plan_key(&self, tables: &PlanTables, renovation_color: Option<&str>) -> String {
        let hash = hash_of(&(self.content.as_bytes(), tables, renovation_color));
        hash.to_hex()[..KEY_LENGTH].to_string()
    }
}

/// blake3 over `content` as JSON: every field the UI gets counts, also one added later.
pub(super) fn hash_of(content: &impl Serialize) -> blake3::Hash {
    let json = serde_json::to_vec(content).expect("the types of the scene can be written as JSON");
    blake3::hash(&json)
}
