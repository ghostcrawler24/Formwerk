//! What the floor plans of the tab *Merge* show (#368, prototype `preview`): the target and
//! the incoming branch after the answers so far, and the result, each as a project state with
//! the mark of every component against the common state. An answer shows at once: what an
//! answer confirmed is marked so; what was taken back or not taken stands as in the common
//! state again and has no mark.

use std::collections::BTreeSet;

use super::details::confirmed_hosts;
use super::three_way::same;
use super::{
    MergeAnswer, MergeItem, MergeItemKind, MergeItemStatus, MergeSession, Record, Records, items,
    outcome,
};
use crate::ProjectSnapshot;

/// Which state of a merge a floor plan shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeSide {
    /// The current branch after the answers of step 1.
    Target,
    /// The incoming branch after the answers of step 2.
    Incoming,
    /// The result, once both steps are done.
    Result,
}

/// A state of a merge for its floor plan, with the marks of its components.
#[derive(Debug, Clone)]
pub struct MergePreview {
    snapshot: ProjectSnapshot,
    marks: Vec<MergeMark>,
}

impl MergePreview {
    /// The project with the 3D Objects of the state; every other record as the target has it.
    /// A deleted component is not in it (see [`MergeSession::common_state`]).
    pub fn snapshot(&self) -> &ProjectSnapshot {
        &self.snapshot
    }

    /// Every component that differs from the common state, by ID.
    pub fn marks(&self) -> &[MergeMark] {
        &self.marks
    }
}

/// How a component of a [`MergePreview`] differs from the common state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeMark {
    entity_id: String,
    change: MergeItemKind,
    confirmed: bool,
}

impl MergeMark {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// Created, updated or deleted since the common state.
    pub fn change(&self) -> MergeItemKind {
        self.change
    }

    /// Whether an answer kept or took the change („behalten“, „übernehmen“); never in the
    /// result.
    pub fn confirmed(&self) -> bool {
        self.confirmed
    }
}

impl MergeSession {
    /// The state `side` shows: the target with every entry of step 1 taken back or dropped as
    /// in the common state again; the incoming branch likewise with the entries of step 2 not
    /// taken or dropped, once step 1 is done; the result once both steps are done (`None`
    /// before).
    pub fn preview(&self, side: MergeSide) -> Option<MergePreview> {
        let state = self.state();
        let base = &self.base.records;
        match side {
            MergeSide::Target => {
                let records = self.target_after(state.step1());
                Some(self.preview_of(&records, &self.confirmed(state.step1())))
            }
            MergeSide::Incoming => {
                let step2: &[MergeItem] = if state.step1_done() {
                    state.step2()
                } else {
                    &[]
                };
                let incoming = &self.incoming.records;
                let target = self.target_after(state.step1());
                let apart = self.details.step2(base, &target, incoming);
                let records = not_taken_as_in(&apart.base, &apart.incoming, step2);
                let records = items::with_hosts(apart.incoming_joined(records), [incoming, base]);
                Some(self.preview_of(&records, &self.confirmed(step2)))
            }
            MergeSide::Result => {
                let result = state.result()?;
                let marks = result
                    .entries()
                    .iter()
                    .filter_map(|entry| {
                        let change = match entry.operation() {
                            super::MergeResultOperation::Created => MergeItemKind::Created,
                            super::MergeResultOperation::Updated => MergeItemKind::Updated,
                            super::MergeResultOperation::Deleted => MergeItemKind::Deleted,
                            super::MergeResultOperation::Unchanged => return None,
                        };
                        Some(MergeMark {
                            entity_id: entry.entity_id().to_string(),
                            change,
                            confirmed: false,
                        })
                    })
                    .collect();
                Some(MergePreview {
                    snapshot: self.target_snapshot.with_changes(&result.records),
                    marks,
                })
            }
        }
    }

    /// The common state of both branches: its 3D Objects, every other record as the target
    /// has it. The floor plans draw what a side deleted from it.
    pub fn common_state(&self) -> ProjectSnapshot {
        self.snapshot_with(&self.base.records)
    }

    /// `records` against the common state, those among `confirmed` confirmed.
    fn preview_of(&self, records: &Records, confirmed: &BTreeSet<&str>) -> MergePreview {
        let base = &self.base.records;
        let ids: BTreeSet<&String> = base.keys().chain(records.keys()).collect();
        let marks = ids
            .into_iter()
            .filter_map(|id| {
                let change = match (base.get(id), records.get(id)) {
                    (None, Some(_)) => MergeItemKind::Created,
                    (Some(_), None) => MergeItemKind::Deleted,
                    (Some(old), Some(now)) if !same(Some(&old.json), Some(&now.json)) => {
                        MergeItemKind::Updated
                    }
                    _ => return None,
                };
                Some(MergeMark {
                    entity_id: id.clone(),
                    change,
                    confirmed: confirmed.contains(id.as_str()),
                })
            })
            .collect();
        MergePreview {
            snapshot: self.snapshot_with(records),
            marks,
        }
    }

    /// The components of the entries `items` an answer kept or took, and the openings a detail
    /// was promoted in or taken back into with it.
    fn confirmed<'a>(&'a self, items: &'a [MergeItem]) -> BTreeSet<&'a str> {
        let mut confirmed = confirmed(items);
        confirmed.extend(confirmed_hosts(&self.details, items));
        confirmed
    }

    /// The target with the 3D Objects `records` instead of its own.
    fn snapshot_with(&self, records: &Records) -> ProjectSnapshot {
        self.target_snapshot.with_changes(&outcome::object_records(
            &self.target_snapshot,
            &self.target.records,
            records,
        ))
    }
}

/// The components of the entries `items` an answer kept or took.
fn confirmed(items: &[MergeItem]) -> BTreeSet<&str> {
    items
        .iter()
        .filter(|item| {
            matches!(
                item.status,
                MergeItemStatus::Decided(MergeAnswer::Keep | MergeAnswer::Take)
            )
        })
        .flat_map(|item| item.shown.iter().map(String::as_str))
        .collect()
}

/// `side` with every component of an entry of step 2 not taken or dropped as in the common
/// state `base` again, or gone if it is new.
fn not_taken_as_in(base: &Records, side: &Records, step2: &[MergeItem]) -> Records {
    let mut records = side.clone();
    for item in step2 {
        if !matches!(
            item.status,
            MergeItemStatus::Decided(MergeAnswer::Skip) | MergeItemStatus::Dropped { .. }
        ) {
            continue;
        }
        for id in &item.shown {
            match base.get(id) {
                Some(record) => {
                    records.insert(id.clone(), Record::clone(record));
                }
                None => {
                    records.remove(id);
                }
            }
        }
    }
    records
}
