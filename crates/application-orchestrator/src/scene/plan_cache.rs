//! The floor plan kept in memory (#624): the pieces of each component as they were made last,
//! and the Plan Key under which the UI knows them.
//!
//! The pieces follow from four things, and only a component for which one of them is another
//! is asked for them again: its cache key, which holds its record and everything else that
//! shapes it (its neighbours, its openings, its Assembly), the height of the cut plane, what it
//! asked the [`PlanAttributes`] for, i.e. CAD Attributes and what the view shows (its core only,
//! simplified, a hole closed), and the look its view gives it ([`PieceLook`]). Every floor plan of
//! a state asks here, also those of its Saved Views (#583), so the pieces of a component are kept
//! once for each way it is drawn.
//!
//! The Plan Key names what is drawn, not what it was made from: a component whose neighbour
//! changed keeps its key where its own floor plan stays the same, e.g. a slab in which a wall
//! moved.

use std::collections::HashMap;

use serde::Serialize;

use super::plan::{Answer, PieceLook, PlanAttributes, PlanTables};
use super::source::{ComponentSource, PlanPieces};

/// Length of a Plan Key and of a Mesh Key: 128 bits as hex digits.
const KEY_LENGTH: usize = 32;

/// `hash` as the text of a Plan Key or a Mesh Key.
pub(super) fn key_text(hash: &blake3::Hash) -> String {
    hash.to_hex()[..KEY_LENGTH].to_string()
}

/// The pieces of the components of one state.
#[derive(Default)]
pub(super) struct PlanCache {
    /// By the cache key of the component and the height of the cut plane (its bits), each as the
    /// views draw it.
    kept: HashMap<(String, u64), Vec<KeptPlan>>,
    /// Those of the state before that no view has asked for yet.
    before: HashMap<(String, u64), Vec<KeptPlan>>,
}

impl PlanCache {
    /// Begins the floor plans of the next state: whatever they do not use is forgotten with
    /// [`PlanCache::end_state`].
    pub(super) fn begin_state(&mut self) {
        self.before = std::mem::take(&mut self.kept);
    }

    /// Forgets the pieces the state just made does not have.
    pub(super) fn end_state(&mut self) {
        self.before.clear();
    }

    /// The pieces of `component` with the cut plane at the height `cut_z`, drawn with
    /// `attributes` and the look `look`: those kept, or made now.
    pub(super) fn plan_of(
        &mut self,
        component: &dyn ComponentSource,
        cut_z: f64,
        look: PieceLook,
        attributes: &PlanAttributes,
    ) -> &KeptPlan {
        let key = (component.cache_key().to_string(), cut_z.to_bits());
        let position = |plans: &[KeptPlan]| {
            plans
                .iter()
                .position(|plan| plan.look == look && plan.holds_with(attributes))
        };
        let before = self.before.get_mut(&key);
        let kept = self.kept.entry(key).or_default();
        let index = position(kept).unwrap_or_else(|| {
            let known = before.and_then(|before| Some(before.swap_remove(position(before)?)));
            kept.push(
                known.unwrap_or_else(|| KeptPlan::of(component, cut_z, look.clone(), attributes)),
            );
            kept.len() - 1
        });
        &kept[index]
    }

    /// Forgets everything, e.g. when the project is closed.
    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }
}

/// The pieces of the floor plan of a component as a view draws them.
pub(super) struct KeptPlan {
    look: PieceLook,
    /// Drawn with `look`.
    pieces: PlanPieces,
    /// What the attributes answered while the pieces were made.
    answers: Vec<Answer>,
    /// The hash of the component's ID and its pieces.
    content: blake3::Hash,
}

impl KeptPlan {
    fn of(
        component: &dyn ComponentSource,
        cut_z: f64,
        look: PieceLook,
        attributes: &PlanAttributes,
    ) -> Self {
        let (pieces, answers) = attributes.answers_to(|attributes| {
            look.drawn(component.plan_pieces(cut_z, attributes), attributes)
        });
        Self {
            look,
            content: hash_of(&(
                component.entity_id(),
                &pieces.cut_polygons,
                &pieces.outlines,
                &pieces.lines,
            )),
            pieces,
            answers,
        }
    }

    /// Whether the pieces drawn with `attributes` are these.
    fn holds_with(&self, attributes: &PlanAttributes) -> bool {
        self.answers
            .iter()
            .all(|answer| attributes.still_gives(answer))
    }

    pub(super) fn pieces(&self) -> &PlanPieces {
        &self.pieces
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

/// blake3 over `content` as JSON: every field the UI gets counts, also one added later.
fn hash_of(content: &impl Serialize) -> blake3::Hash {
    let json = serde_json::to_vec(content).expect("the types of the scene can be written as JSON");
    blake3::hash(&json)
}
