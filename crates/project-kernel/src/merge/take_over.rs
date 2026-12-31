//! „Aus Branch übernehmen“ (#389, Stories 25–33): components chosen in a read-only view of
//! another Model Branch come into the current one, as a change of the kernel
//! ([`crate::ProjectChange::TakeOverFromBranch`]). Its input is the state of the other branch,
//! the common state of both branches and the IDs; it uses the rules of the merge:
//!
//! - A host comes with all its subblocks as the other branch has them; a subblock only the
//!   current branch has stays in it, one the other branch deleted since the common state goes.
//! - A component with an ID of the common state is the same component: its record is
//!   replaced. One whose ID the current branch lacks comes with its ID.
//! - One whose ID the current branch has, but not the common state, is another component: it
//!   is refused, as a merge does not start with it (ADR 0019, no renumbering); unless both
//!   have the same `branchId`: one taken over before is the same component (#453).
//! - A component the other branch has with a Branch ID, which `main` has since under its Main
//!   ID (its `branchId`), is that component: the other branch is read with the Main IDs
//!   first, like a merge does (`id_rewrite`).
//! - A Freeform from before it was a kind of its own (#553), which the other branch or the
//!   common state still has as an Object with a primitive, is read migrated
//!   (`freeform_migration.rs`); a new ID the current branch does not list yet goes into
//!   `mainIds` of the Provenance file, also into a branch besides `main`.
//! - Into `main` (`creation_times`) a component that comes with a Branch ID arrives for the
//!   first time: it gets its Main ID in the same change, by the rules of a merge into `main`
//!   (hosts first, then by creation time), with `id`, `branchId`, references and folder; the
//!   Provenance file `provenance/merge/<time>-<short id>.json` of the kind `takeOver` lists
//!   them as `mainIds`. Undo does not free the numbers: the counters are never reset.
//! - A subblock whose host the current branch lacks is an invalid change.
//! - The joins of the walls taken over are those of the other branch; the walls of the current
//!   branch they are joined to join them back, and a join to a wall the current branch lacks
//!   falls away.
//! - A detail of a window or door one of the branches promoted has its values in one place after
//!   it (#645, `details.rs`): the `part` of the current branch stays, with the values of the
//!   window taken over, and what sits in it stays too.
//! - `id-counters.json` takes the highest counter of each key.
//!
//! Then the kernel checks the state like after any change.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use super::details::{Details, Keeps, one_part_each};
use super::items::descendants;
use super::outcome::{counters_text, object_records, records_between, switch_to_main_ids};
use super::provenance::{
    MainId, MergeLog, MergeLogKind, ProvenanceHead, ProvenanceStamp, read_merge_logs,
};
use super::three_way::same;
use super::{MergeInfo, Records, Side, kind_of, other_entities};
use crate::change_description::ChangeWork;
use crate::connection::{
    WallEnd, WallEndRef, has_connections, set_wall_connections, wall_connections,
};
use crate::freeform_migration::{
    freeform_ids, known_freeform_ids, listed_freeform_ids, old_freeforms, with_new_ids,
};
use crate::id_counters::{ID_COUNTERS_RECORD, numbered_id};
use crate::id_rewrite::{OldId, main_ids_by_branch_id, with_renamed_ids};
use crate::id_scheme::is_branch_id;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// Input of „Aus Branch übernehmen“.
#[derive(Debug, Clone)]
pub struct TakeOver {
    /// The state of the last commit of the other branch, the one the view shows.
    pub other: ProjectSnapshot,
    /// The common state of both branches, their merge base.
    pub common: ProjectSnapshot,
    /// The components chosen, by their ID on the other branch (at least one).
    pub entity_ids: Vec<String>,
    /// The current branch as `target`, the other as `source`, and their commits, for the
    /// Provenance file and the messages.
    pub info: MergeInfo,
    /// When, RFC 3339 in UTC, e.g. `2026-11-19T10:12:00Z`.
    pub time: String,
    /// Makes the name of the Provenance file unique with the time.
    pub short_id: String,
    /// Into `main`: when each component with a Branch ID was created on the other branch
    /// (seconds since 1970, by its Branch ID), for the order of the Main IDs. `None` into
    /// another branch, which keeps the Branch IDs.
    pub creation_times: Option<BTreeMap<String, i64>>,
}

impl TakeOver {
    /// The components the take-over brings with a Branch ID, each with the path of its record
    /// on the other branch (relative to the project folder): the ones chosen and the
    /// subblocks in them. For the orchestrator to find when each was created; into `main`
    /// they get their Main ID.
    pub fn branch_id_records(&self) -> Vec<(String, PathBuf)> {
        let index = self.other.index();
        let count = index.entities().count();
        index
            .entities()
            .filter(|entry| is_branch_id(entry.id()))
            .filter(|entry| {
                let mut depth = 0;
                let mut id = Some(entry.id());
                while let Some(current) = id.filter(|_| depth <= count) {
                    if self.entity_ids.iter().any(|chosen| chosen == current) {
                        return true;
                    }
                    depth += 1;
                    id = index
                        .entity(current)
                        .and_then(|entry| entry.host_reference());
                }
                false
            })
            .map(|entry| (entry.id().to_string(), entry.record_path().to_path_buf()))
            .collect()
    }
}

/// Two take-overs are the same with the same states, IDs and names.
impl PartialEq for TakeOver {
    fn eq(&self, other: &Self) -> bool {
        let records = |snapshot: &ProjectSnapshot| {
            snapshot
                .records()
                .iter()
                .map(|record| {
                    (
                        record.relative_path().to_path_buf(),
                        record.text().to_string(),
                    )
                })
                .collect::<Vec<_>>()
        };
        records(&self.other) == records(&other.other)
            && records(&self.common) == records(&other.common)
            && self.entity_ids == other.entity_ids
            && self.info == other.info
            && self.time == other.time
            && self.short_id == other.short_id
            && self.creation_times == other.creation_times
    }
}

/// „Aus Branch übernehmen“ of `take_over` on the current state `snapshot`: the IDs new in it,
/// in the order taken, and the changed records (see the module).
pub(crate) fn take_over_from_branch(
    snapshot: &ProjectSnapshot,
    take_over: &TakeOver,
) -> Result<ChangeWork, ProjectKernelError> {
    let TakeOver {
        other,
        common,
        entity_ids,
        info,
        time,
        short_id,
        creation_times,
    } = take_over;
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "taking over needs at least one 3D Object",
        ));
    }
    // An old Freeform the current branch has itself keeps its old ID on all three states.
    let mut freeforms = freeform_ids(&[snapshot, other]);
    for (old, new) in known_freeform_ids(&[common]) {
        freeforms.entry(old).or_insert(new);
    }
    let own_old_freeforms = old_freeforms(snapshot);
    freeforms.retain(|old, _| !own_old_freeforms.contains_key(old.as_str()));
    let was_old = old_freeforms(other);
    let entity_ids: Vec<String> = entity_ids
        .iter()
        .map(|id| match freeforms.get(id) {
            Some(new) if was_old.contains_key(id.as_str()) => new.clone(),
            _ => id.clone(),
        })
        .collect();
    let common = &common.with_changes(&with_new_ids(common, &freeforms));
    let other = &other.with_changes(&with_new_ids(other, &freeforms));
    // What arrived in `main` before has its Main ID there, on the other branch still the
    // Branch ID.
    let known = main_ids_by_branch_id(snapshot);
    let known_id = |id: &String| known.get(id).unwrap_or(id).clone();
    let entity_ids: Vec<String> = entity_ids.iter().map(known_id).collect();
    let common = &with_renamed_ids(common, &known, OldId::AsBranchId);
    let other = &with_renamed_ids(other, &known, OldId::AsBranchId);
    // A detail both branches promoted is one `part`, that of the current branch (#645).
    let is_another = |id: &str| ProjectKernelError::Refused {
        message: format!("{id} gibt es in {} schon als anderes Bauteil.", info.target),
    };
    let one_part = one_part_each([common, snapshot, other], Keeps::TargetAlways)
        .map_err(|id| is_another(&id))?;
    let own_part = |id: &String| one_part.incoming.get(id).unwrap_or(id).clone();
    let entity_ids: Vec<String> = entity_ids.iter().map(own_part).collect();
    let [in_common, _, in_other] = &one_part.changes;
    let common_state = common.after_changes(in_common);
    let other_state = other.after_changes(in_other);
    let common = Side::of(&common_state);
    let current = Side::of(snapshot);
    let other = Side::of(&other_state);
    let details = Details::of(
        [&common_state, snapshot, &other_state],
        [&common.records, &current.records, &other.records],
    );
    let other_counters = other.counters.clone();

    // The components chosen with everything in them.
    let mut taken: Vec<String> = Vec::new();
    for id in &entity_ids {
        let id = id.clone();
        if !other.records.contains_key(&id) {
            return Err(ProjectKernelError::invalid_change(format!(
                "{id} is no 3D Object on {}",
                info.source
            )));
        }
        for id in std::iter::once(id.clone()).chain(descendants(&id, &other.records)) {
            if !taken.contains(&id) {
                taken.push(id);
            }
        }
    }
    for id in &taken {
        let Some(host) = other.records[id].host() else {
            continue;
        };
        if !taken.iter().any(|taken| taken == host) && !current.records.contains_key(host) {
            return Err(ProjectKernelError::Refused {
                message: format!(
                    "{} {} fehlt in {}; übernimm sie mit",
                    kind_of(&other.records[host]).display_name(),
                    host,
                    info.target
                ),
            });
        }
    }

    // Another component of the current branch with the same new ID (ADR 0019: none, as a
    // branch gives out Branch IDs). One taken over before has its `branchId`: the same
    // component, whose record is replaced (#453).
    if let Some(id) = taken.iter().find(|id| {
        !common.records.contains_key(*id)
            && current.records.get(*id).is_some_and(|record| {
                !same(Some(&record.json), Some(&other.records[*id].json))
                    && other_entities(record, &other.records[*id], &one_part.same)
            })
    }) {
        return Err(is_another(id));
    }

    let mut result = current.records.clone();
    for id in &taken {
        // What the other branch deleted in a host since the common state goes with it.
        for inside in descendants(id, &current.records) {
            if common.records.contains_key(&inside) && !other.records.contains_key(&inside) {
                result.remove(&inside);
            }
        }
    }
    for id in &taken {
        result.insert(id.clone(), other.records[id].clone());
    }
    details.taken_over(
        &mut result,
        &taken,
        [&common.records, &current.records, &other.records],
    );
    follow_joins(&mut result, &taken);

    let mut changed_records = object_records(snapshot, &current.records, &result);
    let mut counters = current.counters.clone();
    // What is gone takes its View Overrides along, whose IDs never come back.
    for view_override in snapshot.view_overrides() {
        let is_gone = view_override
            .related_object_reference()
            .is_some_and(|id| current.records.contains_key(id) && !result.contains_key(id));
        if !is_gone {
            continue;
        }
        changed_records.push(ChangedRecord::new(
            snapshot,
            view_override.record_path(),
            None,
        ));
        if let Some((prefix, number)) = numbered_id(view_override.id()) {
            let highest = counters.entry(prefix.to_string()).or_insert(0);
            *highest = (*highest).max(number);
        }
    }
    for (prefix, counter) in &other_counters {
        let highest = counters.entry(prefix.clone()).or_insert(0);
        *highest = (*highest).max(*counter);
    }
    if counters != current.counters {
        changed_records.push(ChangedRecord::new(
            snapshot,
            ID_COUNTERS_RECORD,
            Some(counters_text(snapshot, &counters)),
        ));
    }
    // The new IDs of old Freeforms the current branch does not list yet.
    let listed = listed_freeform_ids(&[snapshot]);
    let mut main_ids: Vec<MainId> = freeforms
        .iter()
        .filter(|(old, new)| {
            let new = known_id(new);
            taken.contains(&new) && !listed.contains_key(*old)
        })
        .map(|(old, new)| MainId::new(old.clone(), new.clone()))
        .collect();
    main_ids.extend(
        one_part
            .main_ids
            .iter()
            .filter(|part| taken.iter().any(|id| id == part.main_id()))
            .cloned(),
    );
    let mut new_entity_ids: Vec<String> = taken
        .into_iter()
        .filter(|id| !current.records.contains_key(id))
        .collect();
    let taken_over = snapshot.with_changes(&changed_records);
    let (arrived, switch) = match creation_times {
        Some(creation_times) => switch_to_main_ids(&taken_over, creation_times),
        None => (Vec::new(), Vec::new()),
    };
    for id in &mut new_entity_ids {
        if let Some(main_id) = arrived.iter().find(|main_id| main_id.earlier_id() == id) {
            *id = main_id.main_id().to_string();
        }
    }
    main_ids.extend(arrived);
    if !main_ids.is_empty() {
        let stamp = ProvenanceStamp { time, short_id };
        let provenance = vec![ChangedRecord::new(
            snapshot,
            stamp.record_path(),
            Some(format_project_record(&TakeOverProvenance {
                head: ProvenanceHead::new(MergeLogKind::TakeOver, stamp, info),
                entity_ids: &entity_ids,
                main_ids: &main_ids,
            })),
        )];
        let switched = taken_over.with_changes(&switch);
        changed_records = records_between(
            snapshot,
            &switched.with_changes(&provenance),
            &[&changed_records, &switch, &provenance],
        );
    }
    changed_records.sort_by(|left, right| left.path().cmp(right.path()));
    Ok(ChangeWork {
        new_entity_ids,
        changed_records,
    })
}

/// The common state `base` of a merge with what take-overs into `main` brought since (#453):
/// a take-over makes no merge commit, so the common state of a later merge lacks the
/// components it gave a Main ID, and once one side changed such a component both would have it
/// as new with different records. For each Provenance file `takeOver` with `mainIds` that one
/// of the `sides` (target and incoming branch) has and `base` lacks, `state_of` gives the
/// state of its source commit, and each component it gave a Main ID comes into `base` as it was
/// taken over, under its Branch ID: the merge recognises it by `branchId`
/// ([`super::MergeSession::start`]) and compares both sides with it.
pub fn base_with_take_overs<E>(
    base: ProjectSnapshot,
    sides: [&ProjectSnapshot; 2],
    mut state_of: impl FnMut(&str) -> Result<ProjectSnapshot, E>,
) -> Result<ProjectSnapshot, E> {
    let known = read_merge_logs(&base);
    let mut take_overs: Vec<MergeLog> = sides
        .into_iter()
        .flat_map(read_merge_logs)
        .filter(|log| log.kind() == MergeLogKind::TakeOver && !log.main_ids().is_empty())
        .filter(|log| {
            !known
                .iter()
                .any(|other| other.record_path() == log.record_path())
        })
        .collect();
    take_overs.sort_by(|left, right| left.record_path().cmp(right.record_path()));
    take_overs.dedup_by(|left, right| left.record_path() == right.record_path());
    let mut changes = Vec::new();
    for log in &take_overs {
        let source = state_of(log.source_commit())?;
        for main_id in log.main_ids() {
            let index = base.index();
            if index.entity(main_id.earlier_id()).is_some()
                || index.entity(main_id.main_id()).is_some()
            {
                continue;
            }
            let Some(record) = source
                .index()
                .entity(main_id.earlier_id())
                .and_then(|entry| source.record(entry.record_path()))
            else {
                continue;
            };
            changes.push(ChangedRecord::new(
                &base,
                record.relative_path(),
                Some(record.text().to_string()),
            ));
        }
    }
    Ok(base.with_changes(&changes))
}

/// Makes the joins (`references.connections`) of the walls `taken` those of the other branch
/// in `records`: a join to a wall `records` lacks falls away, every other wall drops its joins
/// to them and joins them back where they are joined to it. A record that changes loses its
/// text, so it is written anew.
fn follow_joins(records: &mut Records, taken: &[String]) {
    let is_taken = |id: &str| taken.iter().any(|taken| taken == id);
    let walls: Vec<String> = records
        .iter()
        .filter(|(_, record)| has_connections(&record.json))
        .map(|(id, _)| id.clone())
        .collect();
    let mut joins: BTreeMap<String, (Joins, Joins)> = BTreeMap::new();
    for id in &walls {
        let Ok(before) = wall_connections(&records[id].json) else {
            continue;
        };
        let mut connections = before.clone();
        if is_taken(id) {
            let present = |wall: &str| walls.iter().any(|id| id == wall);
            connections
                .start
                .retain(|partner| present(&partner.wall_id));
            connections.end.retain(|partner| present(&partner.wall_id));
            connections.start_on_body.retain(|wall| present(wall));
            connections.end_on_body.retain(|wall| present(wall));
            connections.body.retain(|partner| present(&partner.wall_id));
        } else {
            connections
                .start
                .retain(|partner| !is_taken(&partner.wall_id));
            connections
                .end
                .retain(|partner| !is_taken(&partner.wall_id));
            connections.start_on_body.retain(|wall| !is_taken(wall));
            connections.end_on_body.retain(|wall| !is_taken(wall));
            connections
                .body
                .retain(|partner| !is_taken(&partner.wall_id));
        }
        joins.insert(id.clone(), (before, connections));
    }
    // The joins of a wall taken over, each seen from its partner that stays.
    let mut back: Vec<(String, Back)> = Vec::new();
    for id in taken {
        let Some((_, connections)) = joins.get(id) else {
            continue;
        };
        for end in WallEnd::BOTH {
            let own = WallEndRef {
                wall_id: id.clone(),
                end,
            };
            for partner in connections.at(end) {
                back.push((partner.wall_id.clone(), Back::End(partner.end, own.clone())));
            }
            for through in connections.on_body(end) {
                back.push((through.clone(), Back::Body(own.clone())));
            }
        }
        for butting in &connections.body {
            back.push((
                butting.wall_id.clone(),
                Back::OnBody(butting.end, id.clone()),
            ));
        }
    }
    for (wall, join) in back {
        if is_taken(&wall) {
            continue;
        }
        let Some((_, connections)) = joins.get_mut(&wall) else {
            continue;
        };
        match join {
            Back::End(end, partner) => {
                if !connections.at(end).contains(&partner) {
                    connections.at_mut(end).push(partner);
                }
            }
            Back::Body(butting) => {
                if !connections.body.contains(&butting) {
                    connections.body.push(butting);
                }
            }
            Back::OnBody(end, through) => {
                if !connections.on_body(end).contains(&through) {
                    connections.on_body_mut(end).push(through);
                }
            }
        }
    }
    for (id, (before, connections)) in joins {
        if connections == before {
            continue;
        }
        if let Some(record) = records.get_mut(&id) {
            set_wall_connections(&mut record.json, &connections);
            record.text = None;
        }
    }
}

/// The connections of one wall.
type Joins = crate::WallConnections;

/// A join seen from the partner wall of a wall taken over.
enum Back {
    /// Its end `0` is joined to the end of the wall taken over.
    End(WallEnd, WallEndRef),
    /// The end of the wall taken over butts against its body.
    Body(WallEndRef),
    /// Its end `0` butts against the body of the wall taken over `1`.
    OnBody(WallEnd, String),
}

/// The Provenance file `provenance/merge/<time>-<short id>.json` of a take-over into `main`
/// that gave out Main IDs: the fields of a merge's, read by [`super::read_merge_logs`], with
/// `kind`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TakeOverProvenance<'a> {
    #[serde(flatten)]
    head: ProvenanceHead<'a>,
    /// The components chosen, by their ID on the source.
    entity_ids: &'a [String],
    /// The Branch IDs that got their Main ID.
    main_ids: &'a [MainId],
}
