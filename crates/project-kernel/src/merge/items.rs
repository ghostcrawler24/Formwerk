//! The entries of both steps of a merge (prototype `sideItems`, `withStatus`, `buildTarget`,
//! `incomingItems`, `buildResult`), on the 3D Objects of the sides by ID.

use std::collections::BTreeMap;

use super::three_way::{merge, same};
use super::{
    MergeAnswer, MergeItem, MergeItemKind, MergeItemStatus, ParameterConflict, Record, Records,
    kind_of,
};
use crate::record_diff::{ParameterState, parameter_changes};

/// An entry of a step before its status.
pub(super) struct RawItem {
    item: MergeItem,
    /// The hosts of the component up to the topmost, on the side and in the common state.
    ancestors: Vec<String>,
    /// How many hosts the component has.
    depth: usize,
}

/// The changes of `side` since the common state `base`, one entry per component: a deleted
/// component at its topmost deleted host with every subblock deleted with it, a new one, a
/// changed one with its parameters. Hosts before their subblocks, then by ID.
pub(super) fn side_items(base: &Records, side: &Records) -> Vec<RawItem> {
    let deleted: Vec<&String> = base.keys().filter(|id| !side.contains_key(*id)).collect();
    let is_deleted = |id: &str| deleted.iter().any(|deleted| deleted.as_str() == id);
    let mut items = Vec::new();
    for &id in &deleted {
        let record = &base[id];
        if record.host().is_some_and(is_deleted) {
            continue;
        }
        let mut shown = vec![id.clone()];
        shown.extend(
            descendants(id, base)
                .into_iter()
                .filter(|descendant| is_deleted(descendant)),
        );
        items.push(item(
            format!("del:{id}"),
            MergeItemKind::Deleted,
            id,
            record,
            shown,
            Vec::new(),
        ));
    }
    for (id, record) in side {
        match base.get(id) {
            None => items.push(item(
                format!("new:{id}"),
                MergeItemKind::Created,
                id,
                record,
                vec![id.clone()],
                Vec::new(),
            )),
            Some(old) if !same(Some(&old.json), Some(&record.json)) => items.push(item(
                format!("chg:{id}"),
                MergeItemKind::Updated,
                id,
                record,
                vec![id.clone()],
                parameter_changes(&old.json, &record.json),
            )),
            Some(_) => {}
        }
    }
    let mut both = base.clone();
    both.extend(side.iter().map(|(id, record)| (id.clone(), record.clone())));
    let mut items: Vec<RawItem> = items
        .into_iter()
        .map(|item| {
            let mut ancestors = ancestors(&item.entity_id, side);
            for ancestor in self::ancestors(&item.entity_id, base) {
                if !ancestors.contains(&ancestor) {
                    ancestors.push(ancestor);
                }
            }
            RawItem {
                depth: self::ancestors(&item.entity_id, &both).len(),
                ancestors,
                item,
            }
        })
        .collect();
    items.sort_by(|left, right| {
        left.depth
            .cmp(&right.depth)
            .then_with(|| left.item.entity_id.cmp(&right.item.entity_id))
    });
    items
}

fn item(
    key: String,
    kind: MergeItemKind,
    id: &str,
    record: &Record,
    shown: Vec<String>,
    parameter_changes: Vec<crate::record_diff::ParameterChange>,
) -> MergeItem {
    MergeItem {
        key,
        kind,
        entity_id: id.to_string(),
        host_id: record.host().map(str::to_string),
        component_kind: kind_of(record),
        shown,
        parameter_changes,
        conflicts: Vec::new(),
        status: MergeItemStatus::Open,
    }
}

/// The entries `items` with their status from the `answers` under `prefix`: an entry comes up
/// only once the entries of its hosts are decided, and drops out if one of them `removes`
/// its host.
pub(super) fn with_status(
    items: Vec<RawItem>,
    answers: &BTreeMap<String, MergeAnswer>,
    prefix: &str,
    removes: fn(&MergeItem) -> bool,
) -> Vec<MergeItem> {
    let mut out: Vec<MergeItem> = Vec::new();
    for RawItem {
        mut item,
        ancestors,
        ..
    } in items
    {
        let mut hosts = out.iter().filter(|other| {
            ancestors
                .iter()
                .any(|ancestor| other.shown.contains(ancestor))
        });
        let forced_by = hosts
            .clone()
            .find(|host| host.is_decided() && removes(host));
        let blocker = hosts.find(|host| !host.is_decided());
        item.status = match (forced_by, blocker) {
            (Some(host), _) => MergeItemStatus::Dropped {
                host: host.entity_id.clone(),
            },
            (None, Some(blocker)) => MergeItemStatus::Locked {
                blocker: blocker.entity_id.clone(),
            },
            // A contradiction waits for an answer per parameter.
            (None, None) if !item.conflicts.is_empty() => MergeItemStatus::Open,
            (None, None) => answers
                .get(&format!("{prefix}{}", item.key))
                .map_or(MergeItemStatus::Open, |answer| {
                    MergeItemStatus::Decided(*answer)
                }),
        };
        out.push(item);
    }
    out
}

/// Whether a decided entry of step 1 takes its component away: a new one taken back.
pub(super) fn removes_in_step1(item: &MergeItem) -> bool {
    matches!(item.status, MergeItemStatus::Dropped { .. })
        || (item.kind == MergeItemKind::Created
            && item.status == MergeItemStatus::Decided(MergeAnswer::Revert))
}

/// Whether a decided entry of step 2 takes its component away: a new one not taken, a
/// deletion taken.
pub(super) fn removes_in_step2(item: &MergeItem) -> bool {
    matches!(item.status, MergeItemStatus::Dropped { .. })
        || (item.kind == MergeItemKind::Created
            && item.status == MergeItemStatus::Decided(MergeAnswer::Skip))
        || (item.kind == MergeItemKind::Deleted
            && item.status == MergeItemStatus::Decided(MergeAnswer::Take))
}

/// The target after step 1: every component of an entry taken back or dropped stands as in
/// the common state again, or is gone if it is new.
pub(super) fn after_step1(base: &Records, target: &Records, step1: &[MergeItem]) -> Records {
    let mut records = target.clone();
    for item in step1 {
        let taken_back = matches!(
            item.status,
            MergeItemStatus::Decided(MergeAnswer::Revert) | MergeItemStatus::Dropped { .. }
        );
        if !taken_back {
            continue;
        }
        for id in &item.shown {
            match base.get(id) {
                Some(record) => {
                    records.insert(id.clone(), record.clone());
                }
                None => {
                    records.remove(id);
                }
            }
        }
    }
    records
}

/// The entries of step 2: the changes of `incoming` since the common state `base`, measured
/// against the target after step 1. A changed component has its contradictions; a deleted one
/// the target already deleted drops out. Beside each entry, what the target changed or added
/// in what the incoming branch deleted.
pub(super) fn incoming_items(
    base: &Records,
    target: &Records,
    incoming: &Records,
) -> (Vec<RawItem>, Vec<Vec<String>>) {
    let mut items = Vec::new();
    let mut against = Vec::new();
    for mut raw in side_items(base, incoming) {
        let id = raw.item.entity_id.clone();
        let mut changed_in_target = Vec::new();
        match raw.item.kind {
            MergeItemKind::Deleted => {
                if raw.item.shown.iter().all(|id| !target.contains_key(id)) {
                    continue;
                }
                changed_in_target.extend(
                    raw.item
                        .shown
                        .iter()
                        .filter(|id| match (target.get(*id), base.get(*id)) {
                            (Some(now), Some(old)) => !same(Some(&now.json), Some(&old.json)),
                            _ => false,
                        })
                        .cloned(),
                );
                changed_in_target.extend(
                    descendants(&id, target)
                        .into_iter()
                        .filter(|descendant| !base.contains_key(descendant)),
                );
            }
            MergeItemKind::Updated => {
                merge(
                    base.get(&id).map(|record| &record.json),
                    target.get(&id).map(|record| &record.json),
                    incoming.get(&id).map(|record| &record.json),
                    &mut raw.item.conflicts,
                );
            }
            MergeItemKind::Created => {
                // The same new ID on both sides with different records: renumbering it comes
                // later in M8 (#367); until then a contradiction of the whole record.
                if let Some(other) = target.get(&id)
                    && !same(Some(&other.json), Some(&incoming[&id].json))
                {
                    raw.item.conflicts.push(ParameterConflict {
                        path: String::new(),
                        base: ParameterState::Missing,
                        target: ParameterState::Set(other.json.clone()),
                        incoming: ParameterState::Set(incoming[&id].json.clone()),
                    });
                }
            }
        }
        items.push(raw);
        against.push(changed_in_target);
    }
    (items, against)
}

/// The records of the result: the target after step 1 with every entry of step 2 taken.
pub(super) fn result_records(
    base: &Records,
    target: &Records,
    incoming: &Records,
    step2: &[MergeItem],
) -> Records {
    let mut records = target.clone();
    for item in step2 {
        if item.status != MergeItemStatus::Decided(MergeAnswer::Take) {
            continue;
        }
        let id = &item.entity_id;
        match item.kind {
            MergeItemKind::Created => {
                records.insert(id.clone(), incoming[id].clone());
            }
            MergeItemKind::Updated => {
                let merged = merge(
                    base.get(id).map(|record| &record.json),
                    target.get(id).map(|record| &record.json),
                    incoming.get(id).map(|record| &record.json),
                    &mut Vec::new(),
                );
                let record = match (merged, target.get(id)) {
                    (None, _) => None,
                    (Some(json), Some(now)) if same(Some(&json), Some(&now.json)) => {
                        Some(now.clone())
                    }
                    (Some(json), _) if same(Some(&json), Some(&incoming[id].json)) => {
                        Some(incoming[id].clone())
                    }
                    (Some(json), now) => Some(Record {
                        path: now.unwrap_or(&incoming[id]).path.clone(),
                        json,
                        text: None,
                    }),
                };
                match record {
                    Some(record) => records.insert(id.clone(), record),
                    None => records.remove(id),
                };
            }
            MergeItemKind::Deleted => {
                let mut gone = item.shown.clone();
                gone.extend(descendants(id, &records));
                for id in gone {
                    records.remove(&id);
                }
            }
        }
    }
    records
}

/// The hosts of the component `id` in `records`, from its own up to the topmost.
fn ancestors(id: &str, records: &Records) -> Vec<String> {
    let mut ancestors = Vec::new();
    let mut current = id;
    while let Some(host) = records.get(current).and_then(Record::host) {
        if host == id || ancestors.iter().any(|ancestor| ancestor == host) {
            break;
        }
        ancestors.push(host.to_string());
        current = host;
    }
    ancestors
}

/// Every component in `records` whose host is `id` or one of these, at any depth.
pub(super) fn descendants(id: &str, records: &Records) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let mut frontier = vec![id.to_string()];
    while !frontier.is_empty() {
        let mut next = Vec::new();
        for (other, record) in records {
            if record
                .host()
                .is_some_and(|host| frontier.iter().any(|f| f == host))
                && other != id
                && !found.contains(other)
            {
                found.push(other.clone());
                next.push(other.clone());
            }
        }
        frontier = next;
    }
    found
}
