//! The entries of both steps of a merge (prototype `sideItems`, `withStatus`, `buildTarget`,
//! `incomingItems`, `buildResult`, `restoreConnections`), on the 3D Objects of the sides by
//! ID.

use std::collections::BTreeMap;

use super::three_way::{merge, merge_decided, same};
use super::{
    MergeAnswer, MergeItem, MergeItemKind, MergeItemStatus, PARAMETER, Record, Records, kind_of,
};
use crate::record_diff::parameter_changes;
use serde_json::Value;

/// An entry of a step before its status.
pub(super) struct RawItem {
    item: MergeItem,
    /// The hosts of the component up to the topmost, on the side and in the common state.
    ancestors: Vec<String>,
    /// How many hosts the component has.
    depth: usize,
}

impl RawItem {
    pub(super) fn item(&self) -> &MergeItem {
        &self.item
    }

    pub(super) fn item_mut(&mut self) -> &mut MergeItem {
        &mut self.item
    }

    pub(super) fn depth(&self) -> usize {
        self.depth
    }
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
    let follows = followers(base, side, &items);
    items.retain(|item| {
        item.kind != MergeItemKind::Updated || !follows.contains_key(&item.entity_id)
    });
    for item in &mut items {
        item.members.extend(
            follows
                .iter()
                .filter(|(_, row)| **row == item.entity_id)
                .map(|(id, _)| id.clone()),
        );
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
        members: shown.clone(),
        shown,
        parameter_changes,
        conflicts: Vec::new(),
        against: Vec::new(),
        status: MergeItemStatus::Open,
    }
}

/// The entries `items` with their status from the `answers` under `prefix`: an entry comes up
/// only once the entries of its hosts are decided, and drops out if one of them `removes`
/// its host. An entry with contradictions has the answers per parameter (`<key>|<path>`) and
/// is taken once every contradiction is answered.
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
        for conflict in &mut item.conflicts {
            conflict.answer = answers
                .get(&format!("{prefix}{}{PARAMETER}{}", item.key, conflict.path))
                .copied();
        }
        let mut hosts = out.iter().filter(|other| {
            ancestors
                .iter()
                .any(|ancestor| other.members.contains(ancestor))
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
            (None, None) if !item.conflicts.is_empty() => {
                if item
                    .conflicts
                    .iter()
                    .all(|conflict| conflict.answer.is_some())
                {
                    MergeItemStatus::Decided(MergeAnswer::Take)
                } else {
                    MergeItemStatus::Open
                }
            }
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

/// Whether a decided entry of step 2 takes its component away with what the incoming branch did
/// in it: a new one not taken, one the target deleted left deleted. A deletion taken is none:
/// what the incoming branch still has left the component before.
pub(super) fn removes_in_step2(item: &MergeItem) -> bool {
    matches!(item.status, MergeItemStatus::Dropped { .. })
        || (matches!(item.kind, MergeItemKind::Created | MergeItemKind::Restore)
            && item.status == MergeItemStatus::Decided(MergeAnswer::Skip))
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
        for id in &item.members {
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
/// the target already deleted drops out, and one the target changed or added something in
/// has these `against` it. What the incoming branch changed or added in a component the
/// target deleted is one [`MergeItemKind::Restore`] entry at the topmost deleted component.
pub(super) fn incoming_items(base: &Records, target: &Records, incoming: &Records) -> Vec<RawItem> {
    let mut items = Vec::new();
    let mut restores: Vec<RawItem> = Vec::new();
    for mut raw in side_items(base, incoming) {
        let id = raw.item.entity_id.clone();
        if raw.item.kind != MergeItemKind::Deleted
            && let Some(root) = deleted_in_target(&raw, base, target)
        {
            let index = match restores
                .iter()
                .position(|restore| restore.item.entity_id == root)
            {
                Some(index) => index,
                None => {
                    restores.push(restore_item(&root, base, target, incoming));
                    restores.len() - 1
                }
            };
            let restore = &mut restores[index].item;
            restore.against.extend(raw.item.shown);
            for member in raw.item.members {
                if !restore.members.contains(&member) {
                    restore.members.push(member);
                }
            }
            continue;
        }
        // It does not depend on a host the target deleted after it had left it.
        raw.ancestors
            .retain(|host| target.contains_key(host) || !base.contains_key(host));
        match raw.item.kind {
            MergeItemKind::Deleted => {
                if raw.item.shown.iter().all(|id| !target.contains_key(id)) {
                    continue;
                }
                let changed_in_target: Vec<String> = raw
                    .item
                    .shown
                    .iter()
                    .filter(|id| match (target.get(*id), base.get(*id)) {
                        (Some(now), Some(old)) => !same(Some(&now.json), Some(&old.json)),
                        _ => false,
                    })
                    .cloned()
                    .collect();
                raw.item.against.extend(changed_in_target);
                let gone = &raw.item.shown;
                let added: Vec<String> = descendants(&id, target)
                    .into_iter()
                    .filter(|inside| !gone.contains(inside))
                    .filter(|inside| added_in(&id, inside, base, target, incoming))
                    .collect();
                raw.item.against.extend(added);
            }
            MergeItemKind::Updated => {
                merge(
                    base.get(&id).map(|record| &record.json),
                    target.get(&id).map(|record| &record.json),
                    incoming.get(&id).map(|record| &record.json),
                    &mut raw.item.conflicts,
                );
            }
            // The same entity new on both sides with different records (#453, recognised by
            // `branchId`): each parameter they have differently is a contradiction. Other
            // entities with the same new ID stop the merge at the start.
            MergeItemKind::Created => {
                if target.contains_key(&id) {
                    merge(
                        None,
                        target.get(&id).map(|record| &record.json),
                        incoming.get(&id).map(|record| &record.json),
                        &mut raw.item.conflicts,
                    );
                }
            }
            MergeItemKind::Restore => {}
        }
        items.push(raw);
    }
    items.extend(restores);
    items.sort_by(|left, right| {
        left.depth
            .cmp(&right.depth)
            .then_with(|| left.item.entity_id.cmp(&right.item.entity_id))
    });
    items
}

/// Whether the target put `inside`, which sits in its component `id`, there since the common
/// state, in `id` or in something that goes with it: not what the incoming branch took out of
/// `id` before it deleted it, and not what sits in that.
fn added_in(id: &str, inside: &str, base: &Records, target: &Records, incoming: &Records) -> bool {
    if stays_elsewhere(inside, base, incoming) {
        return !ancestors(inside, base).iter().any(|host| host == id);
    }
    !ancestors(inside, target)
        .iter()
        .take_while(|host| *host != id)
        .any(|host| stays_elsewhere(host, base, incoming))
}

/// Whether the incoming branch still has the component `id` of the common state, though it
/// deleted the one the target has it in.
fn stays_elsewhere(id: &str, base: &Records, incoming: &Records) -> bool {
    base.contains_key(id) && incoming.contains_key(id)
}

/// The topmost component of the common state the target deleted that the entry `raw` of the
/// incoming branch changed or added something in, or changed itself. A component the target
/// took out before it deleted its host is there still, so a change of it is one like any other.
fn deleted_in_target(raw: &RawItem, base: &Records, target: &Records) -> Option<String> {
    let deleted = |id: &str| base.contains_key(id) && !target.contains_key(id);
    let id = &raw.item.entity_id;
    let mut root = if deleted(id) {
        id.clone()
    } else {
        let host = raw.item.host_id.as_deref();
        if target.contains_key(id) && base.get(id).is_some_and(|record| record.host() == host) {
            return None;
        }
        raw.ancestors
            .iter()
            .find(|host| base.contains_key(*host) || target.contains_key(*host))
            .filter(|host| deleted(host))?
            .clone()
    };
    while let Some(host) = base[&root].host()
        && deleted(host)
    {
        root = host.to_string();
    }
    Some(root)
}

/// The entry „gelöscht lassen“ or „wiederherstellen“ of the component `root` the target
/// deleted, showing everything restoring brings back: the component and what sits in it as
/// the incoming branch has it, but for what the target took out of it and still has.
fn restore_item(root: &str, base: &Records, target: &Records, incoming: &Records) -> RawItem {
    let host = |records: &Records, id: &str| records.get(id)?.host().map(str::to_string);
    let mut shown = vec![root.to_string()];
    shown.extend(descendants(root, incoming));
    shown.retain(|id| {
        incoming.contains_key(id)
            && (!target.contains_key(id) || host(incoming, id) != host(base, id))
    });
    let item = item(
        format!("res:{root}"),
        MergeItemKind::Restore,
        root,
        &base[root],
        shown,
        Vec::new(),
    );
    let ancestors = ancestors(root, base);
    RawItem {
        depth: ancestors.len(),
        ancestors,
        item,
    }
}

/// The records of the result: the target after step 1 with every entry of step 2 taken, a
/// contradicting parameter as answered.
pub(super) fn result_records(
    base: &Records,
    target: &Records,
    incoming: &Records,
    step2: &[MergeItem],
) -> Records {
    let mut records = target.clone();
    // What a deletion against a change keeps or restores, which gets its joins back.
    let mut rejoined = Vec::new();
    for item in step2 {
        if item.status == MergeItemStatus::Decided(MergeAnswer::Skip) && !item.against.is_empty() {
            rejoined.extend(item.shown.iter().cloned());
        }
        if item.status != MergeItemStatus::Decided(MergeAnswer::Take) {
            continue;
        }
        let id = &item.entity_id;
        // The components that changed only because of this entry come along.
        for follower in item.members.iter().filter(|id| !item.shown.contains(id)) {
            merge_record(follower, base, target, incoming, &mut records, &|_| false);
        }
        match item.kind {
            // A new one comes as the incoming branch has it; the same entity new on both sides
            // (#453) per parameter as answered.
            MergeItemKind::Created | MergeItemKind::Updated => {
                merge_record(id, base, target, incoming, &mut records, &|path| {
                    item.conflicts
                        .iter()
                        .any(|conflict| conflict.path == path && conflict.takes_incoming())
                })
            }
            MergeItemKind::Deleted => {
                // What the incoming branch still has stands where that has it.
                for inside in descendants(id, &records) {
                    if stays_elsewhere(&inside, base, incoming) {
                        merge_record(&inside, base, target, incoming, &mut records, &|_| false);
                        place_as_in(incoming, &inside, &mut records);
                    }
                }
                let mut gone = item.shown.clone();
                gone.extend(
                    descendants(id, &records)
                        .into_iter()
                        .filter(|inside| !stays_elsewhere(inside, base, incoming)),
                );
                for id in gone {
                    records.remove(&id);
                }
            }
            // „Wiederherstellen wie hereinkommend“: everything in it as the incoming branch
            // has it.
            MergeItemKind::Restore => {
                for id in &item.shown {
                    if target.contains_key(id) {
                        merge_record(id, base, target, incoming, &mut records, &|_| true);
                    } else {
                        records.insert(id.clone(), incoming[id].clone());
                    }
                }
                rejoined.extend(item.shown.iter().cloned());
            }
        }
    }
    restore_joins(base, &mut records, &rejoined);
    records
}

/// Gives the component `id` of `records` the host, or the Storey, it has in `side`.
fn place_as_in(side: &Records, id: &str, records: &mut Records) {
    let (Some(from), Some(record)) = (side.get(id), records.get_mut(id)) else {
        return;
    };
    for field in ["role", "references", "placement"] {
        if let Some(value) = from.json.get(field) {
            record.json[field] = value.clone();
        }
    }
    record.path = from.path.clone();
    record.text = from
        .text
        .clone()
        .filter(|_| same(Some(&from.json), Some(&record.json)));
}

/// `records` with every component whose host is not among them, because one answer took the host
/// away and another left the component in it, as the first of the `sides` has it that has a host
/// for it.
pub(super) fn with_hosts(mut records: Records, sides: [&Records; 2]) -> Records {
    loop {
        let has_host =
            |record: &Record| record.host().is_none_or(|host| records.contains_key(host));
        let moved = records
            .iter()
            .filter(|(_, record)| !has_host(record))
            .find_map(|(id, _)| {
                let mut known = sides.iter().filter_map(|side| side.get(id));
                Some((id.clone(), known.find(|known| has_host(known))?.clone()))
            });
        let Some((id, record)) = moved else {
            return records;
        };
        records.insert(id, record);
    }
}

/// Gives the components `ids` and the walls they were joined to their joins
/// (`references.connections`) of the common state back where both are in `records`, and
/// drops a join of `ids` to a wall that is not. A record that comes out as in the common
/// state is its record of the common state.
fn restore_joins(base: &Records, records: &mut Records, ids: &[String]) {
    let mut changed: Vec<String> = Vec::new();
    for (id, old) in base {
        let Some(connections) = old
            .json
            .pointer("/references/connections")
            .and_then(Value::as_object)
        else {
            continue;
        };
        for (end, joins) in connections {
            for join in joins.as_array().into_iter().flatten() {
                let Some(wall) = join.get("wallRef").and_then(Value::as_str) else {
                    continue;
                };
                let concerned = ids.iter().any(|kept| kept == id || kept == wall);
                if !concerned || !records.contains_key(wall) {
                    continue;
                }
                let now = records
                    .get_mut(id)
                    .and_then(|record| record.json.get_mut("references"))
                    .and_then(Value::as_object_mut)
                    .and_then(|references| {
                        references
                            .entry("connections")
                            .or_insert_with(|| Value::Object(Default::default()))
                            .as_object_mut()
                    })
                    .and_then(|connections| {
                        connections
                            .entry(end.clone())
                            .or_insert_with(|| Value::Array(Vec::new()))
                            .as_array_mut()
                    });
                if let Some(now) = now
                    && !now
                        .iter()
                        .any(|other| other.get("wallRef").and_then(Value::as_str) == Some(wall))
                {
                    now.push(join.clone());
                    changed.push(id.clone());
                }
            }
        }
    }
    let present: Vec<String> = records.keys().cloned().collect();
    for id in ids {
        let Some(record) = records.get_mut(id) else {
            continue;
        };
        let pruned = without_joins(&record.json, |wall| !present.iter().any(|id| id == wall));
        if !same(Some(&pruned), Some(&record.json)) {
            record.json = pruned;
            changed.push(id.clone());
        }
    }
    for id in changed {
        let record = &records[&id];
        let restored = match base.get(&id) {
            Some(old) if same(Some(&old.json), Some(&record.json)) => old.clone(),
            _ => Record {
                text: None,
                ..record.clone()
            },
        };
        records.insert(id, restored);
    }
}

/// The component `id` in `records` as the three-way merge of the three sides, a
/// contradiction whose path `takes_incoming` with the incoming value.
fn merge_record(
    id: &str,
    base: &Records,
    target: &Records,
    incoming: &Records,
    records: &mut Records,
    takes_incoming: &dyn Fn(&str) -> bool,
) {
    let merged = merge_decided(
        base.get(id).map(|record| &record.json),
        target.get(id).map(|record| &record.json),
        incoming.get(id).map(|record| &record.json),
        &mut Vec::new(),
        takes_incoming,
    );
    let record = match (merged, target.get(id), incoming.get(id)) {
        (None, _, _) => None,
        (Some(json), Some(now), _) if same(Some(&json), Some(&now.json)) => Some(now.clone()),
        (Some(json), _, Some(other)) if same(Some(&json), Some(&other.json)) => Some(other.clone()),
        (Some(json), now, other) => Some(Record {
            path: now
                .or(other)
                .map(|record| record.path.clone())
                .unwrap_or_default(),
            json,
            text: None,
        }),
    };
    match record {
        Some(record) => records.insert(id.to_string(), record),
        None => records.remove(id),
    };
}

/// The components that changed only because of another entry, by the ID of that entry's
/// component: a join of a partner wall that is gone only because the wall was deleted, or
/// there only because a new wall came. They belong to the row of that wall, not to a row of
/// their own.
fn followers(base: &Records, side: &Records, items: &[MergeItem]) -> BTreeMap<String, String> {
    let mut follows = BTreeMap::new();
    for (id, now) in side {
        let Some(old) = base.get(id) else { continue };
        if same(Some(&old.json), Some(&now.json)) {
            continue;
        }
        let joined = joined_walls(&old.json);
        let row = items
            .iter()
            .filter(|item| item.kind == MergeItemKind::Deleted)
            .find(|item| {
                let gone = |wall: &str| item.shown.iter().any(|shown| shown == wall);
                joined.iter().any(|wall| gone(wall))
                    && same(Some(&without_joins(&old.json, gone)), Some(&now.json))
            });
        if let Some(row) = row {
            follows.insert(id.clone(), row.entity_id.clone());
        }
    }
    for (id, now) in side {
        let Some(old) = base.get(id) else { continue };
        if follows.contains_key(id) || same(Some(&old.json), Some(&now.json)) {
            continue;
        }
        let fresh = |wall: &str| !base.contains_key(wall) && side.contains_key(wall);
        let added = joined_walls(&now.json).into_iter().find(|wall| fresh(wall));
        if let Some(added) = added
            && same(Some(&without_joins(&now.json, fresh)), Some(&old.json))
            && items
                .iter()
                .any(|item| item.kind == MergeItemKind::Created && item.entity_id == added)
        {
            follows.insert(id.clone(), added);
        }
    }
    follows
}

/// The walls `json` is joined to (`references.connections`).
fn joined_walls(json: &Value) -> Vec<String> {
    let mut walls = Vec::new();
    if let Some(connections) = json
        .pointer("/references/connections")
        .and_then(Value::as_object)
    {
        for joins in connections.values().filter_map(Value::as_array) {
            for join in joins {
                if let Some(wall) = join.get("wallRef").and_then(Value::as_str) {
                    walls.push(wall.to_string());
                }
            }
        }
    }
    walls
}

/// `json` without the joins to the walls `drop` is true for, and without `connections` if
/// none is left.
fn without_joins(json: &Value, drop: impl Fn(&str) -> bool) -> Value {
    let mut json = json.clone();
    if let Some(references) = json.get_mut("references").and_then(Value::as_object_mut)
        && let Some(connections) = references
            .get_mut("connections")
            .and_then(Value::as_object_mut)
    {
        for joins in connections.values_mut() {
            if let Some(joins) = joins.as_array_mut() {
                joins.retain(|join| {
                    !join
                        .get("wallRef")
                        .and_then(Value::as_str)
                        .is_some_and(&drop)
                });
            }
        }
        connections.retain(|_, joins| joins.as_array().is_none_or(|joins| !joins.is_empty()));
        if connections.is_empty() {
            references.remove("connections");
        }
    }
    json
}

/// The hosts of the component `id` in `records`, from its own up to the topmost, each once; the
/// last one may be missing there.
pub(super) fn ancestors(id: &str, records: &Records) -> Vec<String> {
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
