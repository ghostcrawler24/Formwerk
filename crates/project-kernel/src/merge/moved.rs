//! Moving up the own new Main IDs on a merge into `main` (#463): the one exception of rule 4
//! of ADR 0019. When the local `main` has commits of its own with new Main IDs that
//! `origin/main` gave out for other entities meanwhile (a Pull), the target's entities move up
//! to the next free numbers, with their folder or entry and every reference to them
//! ([`crate::rename_ids`]); the numbers of the incoming branch stay. Unlike the renumbering of
//! M8, which hit the incoming branch.

use std::collections::{BTreeMap, BTreeSet};

use super::outcome::counters_text;
use super::provenance::IdMove;
use super::{Record, Records, Side, other_entities, parts, three_way};
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::id_rewrite::{OldId, rename_ids, rewrite_references};
use crate::{ChangedRecord, IdForm, ProjectSnapshot};

/// The Main IDs both the target and the incoming branch created since the common state
/// (`[base, target, incoming]`) for different entities, each with the next free number of its
/// prefix in the order of the IDs: one more than every counter of the three states, every
/// Main ID of the target and the incoming branch and every number given out before. What both
/// created alike moves up too where it goes with one of them, e.g. the View of a Storey. With the
/// records that rename them in the target and count them in its `id-counters.json`. `same_parts`
/// are the IDs of details both promoted, which are no different entities (`details.rs`).
pub(super) fn move_own_new_ids(
    [base, target, incoming]: [&ProjectSnapshot; 3],
    same_parts: &BTreeSet<String>,
) -> (Vec<IdMove>, Vec<ChangedRecord>) {
    let sides = [base, target, incoming].map(Side::of);
    let parts = parts::Parts::of([base, target, incoming]);
    let mut taken: Vec<String> = Vec::new();
    for records in [
        &sides[1].records,
        &sides[2].records,
        &parts.target,
        &parts.incoming,
    ] {
        taken.extend(records.keys().cloned());
    }
    let mut highest: BTreeMap<String, u64> = BTreeMap::new();
    for (prefix, counter) in sides.iter().flat_map(|side| &side.counters) {
        let number = highest.entry(prefix.clone()).or_insert(0);
        *number = (*number).max(*counter);
    }
    for id in &taken {
        if let Some(IdForm::Main { prefix, number }) = IdForm::of(id) {
            let highest = highest.entry(prefix.to_string()).or_insert(0);
            *highest = (*highest).max(number);
        }
    }

    // Until nothing more goes with the entities that move up.
    let mut colliding = BTreeSet::new();
    loop {
        let mut found = same_new_main_ids(
            [&sides[0].records, &sides[1].records, &sides[2].records],
            &colliding,
            |_| true,
            |left, right| other_entities(left, right, same_parts),
        );
        found.extend(same_new_main_ids(
            [&parts.base, &parts.target, &parts.incoming],
            &colliding,
            parts::has_entity_id,
            |_, _| true,
        ));
        if found.len() == colliding.len() {
            break;
        }
        colliding = found;
    }

    let mut renamed = BTreeMap::new();
    let mut moved = Vec::new();
    for id in colliding {
        let Some(IdForm::Main { prefix, .. }) = IdForm::of(&id) else {
            continue;
        };
        let number = highest.entry(prefix.to_string()).or_insert(0);
        *number += 1;
        let to = format!("{prefix}-{number:03}");
        renamed.insert(id.clone(), to.clone());
        moved.push(IdMove::new(id, to));
    }
    if moved.is_empty() {
        return (moved, Vec::new());
    }

    let mut changes = rename_ids(target, &renamed, OldId::Forget);
    let mut counters = sides[1].counters.clone();
    for id in renamed.values() {
        if let Some(IdForm::Main { prefix, number }) = IdForm::of(id) {
            let counter = counters.entry(prefix.to_string()).or_insert(0);
            *counter = (*counter).max(number);
        }
    }
    changes.push(ChangedRecord::new(
        target,
        ID_COUNTERS_RECORD,
        Some(counters_text(target, &counters)),
    ));
    (moved, changes)
}

/// The Main IDs by which both the target and the incoming branch (of `[base, target,
/// incoming]`) have a record the common state lacks, among the records that are entities
/// (`is_entity`) and, by `distinct`, not the same entity: with different contents, or with a
/// reference to one of `moving`, which the target's move away from.
fn same_new_main_ids(
    [base, target, incoming]: [&Records; 3],
    moving: &BTreeSet<String>,
    is_entity: impl Fn(&Record) -> bool,
    distinct: impl Fn(&Record, &Record) -> bool,
) -> BTreeSet<String> {
    // Any other ID will do to find the references.
    let elsewhere: BTreeMap<String, String> = moving
        .iter()
        .map(|id| (id.clone(), format!("{id} moved")))
        .collect();
    incoming
        .iter()
        .filter(|(id, record)| {
            matches!(IdForm::of(id), Some(IdForm::Main { .. }))
                && !base.contains_key(*id)
                && is_entity(record)
                && target.get(*id).is_some_and(|other| {
                    let own = rewrite_references(&other.json, &elsewhere);
                    !three_way::same(Some(&own), Some(&record.json)) && distinct(other, record)
                })
        })
        .map(|(id, _)| id.clone())
        .collect()
}
