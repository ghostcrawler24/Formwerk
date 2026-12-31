//! The Views of a merge whose states are partly from before them (#579). The migration
//! (`view_migration.rs`) writes a commit on each branch, but their common state stays from before,
//! as does a branch of the Remote nobody opened since. So a state from before is read as its
//! migration would leave it, with the IDs the two sides have: a View, an Umbau-Filter or a
//! Modellansichtsoption both sides got is then nothing both created, and what one of them changed
//! or deleted since shows as that.
//!
//! Two computers may also have given one Storey two Views, when their `main` differed. It keeps
//! one ([`one_view_per_storey`]): that of `main`, with the Annotation Objects, View Overrides and
//! Saved Views of the other.

use std::collections::{BTreeMap, BTreeSet};

use super::provenance::IdMove;
use crate::id_rewrite::{OldId, main_ids_by_branch_id, rename_ids};
use crate::view_migration::{ViewIds, free_id, migrate_views};
use crate::{ChangedRecord, ProjectSnapshot, is_branch_id};

/// `base`, `target` and `incoming` with the Views both sides share.
pub(super) struct SharedViews {
    pub(super) states: [ProjectSnapshot; 3],
    /// The Views of the target that got the ID of the incoming branch, or made room for one.
    pub(super) moved: Vec<IdMove>,
    /// Whether the target is another one than before.
    pub(super) target_changed: bool,
}

/// The three states of a merge with the same View for the same Storey, the ones from before
/// migrated in memory. `incoming_is_main` says that the incoming branch is `main`, whose Views
/// count then. States that need nothing stay as they are.
pub(super) fn share_views(
    [base, target, incoming]: [ProjectSnapshot; 3],
    incoming_is_main: bool,
) -> SharedViews {
    let renamed = one_view_per_storey([&base, &target, &incoming], incoming_is_main);
    let [mut base, mut target, mut incoming] = [base, target, incoming];
    for (state, renamed) in [&mut base, &mut target, &mut incoming]
        .into_iter()
        .zip(&renamed)
    {
        let changes = rename_ids(state, renamed, OldId::Forget);
        apply(state, &changes);
    }
    let [_, moved, _] = renamed;

    let sides = if incoming_is_main {
        [&incoming, &target]
    } else {
        [&target, &incoming]
    };
    let ids = ViewIds::of_merge(sides, &base);
    let [_, migrated, _] = [&mut base, &mut target, &mut incoming].map(|state| {
        let (_, changes) = migrate_views(state, &ids, None);
        apply(state, &changes)
    });
    SharedViews {
        target_changed: migrated || !moved.is_empty(),
        states: [base, target, incoming],
        moved: moved
            .into_iter()
            .map(|(from, to)| IdMove::new(from, to))
            .collect(),
    }
}

/// Applies `changes` to `state`; whether there were any.
fn apply(state: &mut ProjectSnapshot, changes: &[ChangedRecord]) -> bool {
    if !changes.is_empty() {
        *state = state.with_changes(changes);
    }
    !changes.is_empty()
}

/// Old ID → new ID of the Views in each of `[base, target, incoming]`, so that a Storey both sides
/// have with different Views has one: the one with a Main ID, else the one of `main`, else the one
/// of the target. A View of another Storey that has this ID gets the next free number. Two new
/// Storeys that only have the same ID are not the same and keep their Views.
fn one_view_per_storey(
    states: [&ProjectSnapshot; 3],
    incoming_is_main: bool,
) -> [BTreeMap<String, String>; 3] {
    let [base, target, incoming] = states;
    let (first, second) = if incoming_is_main {
        (incoming, target)
    } else {
        (target, incoming)
    };
    let arrived = [first, second].map(|side| {
        main_ids_by_branch_id(side)
            .into_iter()
            .map(|(branch_id, id)| (id, branch_id))
            .collect::<BTreeMap<_, _>>()
    });
    let is_shared = |storey_id: &str| {
        base.first_storey(storey_id).is_some()
            || is_branch_id(storey_id)
            || arrived[0]
                .get(storey_id)
                .is_some_and(|branch_id| arrived[1].get(storey_id) == Some(branch_id))
    };
    let mut views = BTreeMap::new();
    for storey in first.storeys() {
        let id = storey.id();
        if let (Some(own), Some(other)) = (first.floor_plan_view(id), second.floor_plan_view(id))
            && own.id() != other.id()
            && is_shared(id)
        {
            let kept = if is_branch_id(own.id()) && !is_branch_id(other.id()) {
                other
            } else {
                own
            };
            views.insert(id, kept.id());
        }
    }
    if views.is_empty() {
        return Default::default();
    }

    let ids = ViewIds::of_merge([first, second], base);
    let mut given = BTreeSet::new();
    states.map(|state| {
        let mut renamed = BTreeMap::new();
        for (storey_id, id) in &views {
            if let Some(view) = state
                .floor_plan_view(storey_id)
                .filter(|view| view.id() != *id)
            {
                renamed.insert(view.id().to_string(), id.to_string());
            }
        }
        let displaced: Vec<&str> = state
            .views()
            .iter()
            .map(|view| view.id())
            .filter(|id| renamed.values().any(|new| new == id) && !renamed.contains_key(*id))
            .collect();
        for id in displaced {
            let free = free_id(state, &ids, "view", None, id, &given);
            given.insert(free.clone());
            renamed.insert(id.to_string(), free);
        }
        renamed
    })
}
