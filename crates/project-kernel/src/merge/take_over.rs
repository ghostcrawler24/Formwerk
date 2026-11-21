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
//!   is renumbered like a new component of the incoming branch of a merge (ADR 0016,
//!   `renumber.rs`), with its references and its folder, and a Provenance file under
//!   `provenance/merge/` of kind `takeOver` keeps the renumbering.
//! - A subblock whose host the current branch lacks is an invalid change.
//! - The joins of the walls taken over are those of the other branch; the walls of the current
//!   branch they are joined to join them back, and a join to a wall the current branch lacks
//!   falls away.
//! - `id-counters.json` takes the highest counter of each key.
//!
//! Then the kernel checks the state like after any change.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Serialize;

use super::items::descendants;
use super::outcome::{MERGE_PROVENANCE_FOLDER, counters_text, object_records};
use super::renumber::{Renumbering, renumber_incoming};
use super::{MergeInfo, Record, Records, Side, kind_of};
use crate::change_description::ChangeWork;
use crate::component_kind::ComponentKind;
use crate::connection::{WallEnd, WallEndRef, set_wall_connections, wall_connections};
use crate::id_counters::{ID_COUNTERS_RECORD, numbered_id};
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
    } = take_over;
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "taking over needs at least one 3D Object",
        ));
    }
    let common = Side::of(common);
    let current = Side::of(snapshot);
    let other_counters = Side::of(other).counters;
    let (other, renumbered) = renumber_incoming(&common, &current, Side::of(other), &info.source);
    let renamed = |id: &str| -> String {
        renumbered
            .iter()
            .find(|renumbering| renumbering.from() == id)
            .map_or(id, Renumbering::to)
            .to_string()
    };
    let original = |id: &str| -> String {
        renumbered
            .iter()
            .find(|renumbering| renumbering.to() == id)
            .map_or(id, Renumbering::from)
            .to_string()
    };

    // The components chosen with everything in them, by their ID after renumbering.
    let mut taken: Vec<String> = Vec::new();
    for id in entity_ids {
        let id = renamed(id);
        if !other.records.contains_key(&id) {
            return Err(ProjectKernelError::invalid_change(format!(
                "{} is no 3D Object on {}",
                original(&id),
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
                    original(host),
                    info.target
                ),
            });
        }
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
    follow_joins(&mut result, &taken);

    let mut changed_records = object_records(snapshot, &current.records, &result);
    let mut counters = current.counters.clone();
    for (prefix, counter) in &other_counters {
        let highest = counters.entry(prefix.clone()).or_insert(0);
        *highest = (*highest).max(*counter);
    }
    let renumbered: Vec<Renumbering> = renumbered
        .into_iter()
        .filter(|renumbering| taken.iter().any(|id| id == renumbering.to()))
        .collect();
    for renumbering in &renumbered {
        if let Some((prefix, number)) = numbered_id(renumbering.to()) {
            let highest = counters.entry(prefix.to_string()).or_insert(0);
            *highest = (*highest).max(number);
        }
    }
    if counters != current.counters {
        changed_records.push(ChangedRecord::new(
            snapshot,
            ID_COUNTERS_RECORD,
            Some(counters_text(snapshot, &counters)),
        ));
    }
    if !renumbered.is_empty() {
        let provenance = TakeOverProvenance {
            kind: "takeOver",
            time,
            target: &info.target,
            source: &info.source,
            base_commit: &info.base_commit,
            target_commit: &info.target_commit,
            source_commit: &info.source_commit,
            entity_ids,
            renumbered: &renumbered,
        };
        changed_records.push(ChangedRecord::new(
            snapshot,
            PathBuf::from(format!(
                "{MERGE_PROVENANCE_FOLDER}/{}-{short_id}.json",
                time.replace(':', "-")
            )),
            Some(format_project_record(&provenance)),
        ));
    }
    changed_records.sort_by(|left, right| left.path().cmp(right.path()));
    let new_entity_ids = taken
        .into_iter()
        .filter(|id| !current.records.contains_key(id))
        .collect();
    Ok(ChangeWork {
        new_entity_ids,
        changed_records,
    })
}

/// Makes the joins (`references.connections`) of the walls `taken` those of the other branch
/// in `records`: a join to a wall `records` lacks falls away, every other wall drops its joins
/// to them and joins them back where they are joined to it. A record that changes loses its
/// text, so it is written anew.
fn follow_joins(records: &mut Records, taken: &[String]) {
    let is_taken = |id: &str| taken.iter().any(|taken| taken == id);
    let is_wall = |record: &Record| kind_of(record) == ComponentKind::Wall;
    let walls: Vec<String> = records
        .iter()
        .filter(|(_, record)| is_wall(record))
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

/// The Provenance file `provenance/merge/<time>-<short id>.json` of a take-over that
/// renumbered: the fields of a merge's, read by [`super::read_merge_logs`], with `kind`.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct TakeOverProvenance<'a> {
    kind: &'static str,
    time: &'a str,
    target: &'a str,
    source: &'a str,
    base_commit: &'a str,
    target_commit: &'a str,
    source_commit: &'a str,
    /// The components chosen, by their ID on the source.
    entity_ids: &'a [String],
    /// The components taken over that got a new ID, with their branch.
    renumbered: &'a [Renumbering],
}
