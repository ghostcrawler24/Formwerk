//! Geförderte Details im Merge (#645, ADR 0022): the values of a detail of a window or door, e.g.
//! its frame, are in the opening on one side and in a `part` on the other once one of them
//! promoted it. The merge compares them at one place, so none is lost and none stands twice.
//!
//! - **One `part`:** Both sides may have promoted the same detail, each with an ID of its own.
//!   [`one_part_each`] gives it one ID on all three states before they are compared.
//! - **Apart:** For a step ([`Details::step1`], [`Details::step2`]) the field of each detail a
//!   side has promoted leaves the opening on every side, so that its entry is about the opening
//!   alone, and the detail is an entry of its own, that of the `part`. A side that has it in the
//!   opening gets a `part` with its values where the promotion goes without saying, e.g. because
//!   the target did it.
//! - **Together:** From the records after the answers each detail goes back to one place: into
//!   its `part` if that is among them, else into the opening ([`Step1::joined`],
//!   [`Step2::joined`]). A record that comes out as a side has it is that of the side, word for
//!   word.
//!
//! Without a `part` on any side nothing of this happens.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value, json};

use super::items::RawItem;
use super::outcome::counters_text;
use super::provenance::{IdMove, MainId, later_ids, read_merge_logs};
use super::three_way::{merge, merge_decided, same};
use super::{
    MergeAnswer, MergeItem, MergeItemKind, MergeItemStatus, Record, Records, Side, kind_of,
};
use crate::component::opening::details::{
    OpeningDetail, detail_of_part, part_record, parts_of, place_of, put_back, take_out,
    take_position, with_position,
};
use crate::component::types::with_type;
use crate::component_kind::ComponentKind;
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::id_rewrite::{OldId, rename_ids};
use crate::record_diff::parameter_changes;
use crate::representation::{object_host_reference, object_json};
use crate::writing::format_project_record;
use crate::{ChangedRecord, IdForm, ProjectSnapshot, is_branch_id};

/// The key that makes the values of the common state differ from any `part`: the common state
/// had the detail in the opening, one side promoted it and the other switched it off, which is
/// a question even where no value changed.
const NOT_PROMOTED: &str = "notPromoted";

/// The details of openings that one of the three states of a merge has promoted.
#[derive(Debug, Clone, Default)]
pub(super) struct Details {
    slots: Vec<Slot>,
    /// The types that give their openings a detail that can be switched off, by ID and field.
    types: BTreeSet<(String, &'static str)>,
}

/// One detail of one opening, with the ID its `part` has on every state that has it.
#[derive(Debug, Clone)]
struct Slot {
    host: String,
    detail: &'static OpeningDetail,
    part: String,
    branch_id: Option<String>,
}

/// Where a side has the values of a detail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum At {
    /// It has not got the detail: a sill that is off.
    Nowhere,
    /// In the opening.
    Host,
    /// In its `part`.
    Part,
}

/// A detail as a side has it.
#[derive(Debug, Clone)]
struct Held {
    at: At,
    /// The `part`, or the one the values in the opening would make, without its place in the
    /// host; `None` for [`At::Nowhere`].
    part: Option<Record>,
    /// What the opening has at the field.
    field: Option<Value>,
    /// The place of the field among the parameters of the opening, now or before the promotion.
    position: Option<u64>,
}

impl Held {
    fn json(&self) -> Option<&Value> {
        self.part.as_ref().map(|part| &part.json)
    }

    /// The field of the opening with these values: as it is there, or as „Detail zurücknehmen“
    /// leaves it.
    fn in_host(&self, detail: &OpeningDetail) -> Option<Value> {
        match self.at {
            At::Part => taken_back(detail, self.json()?, self.position),
            At::Host | At::Nowhere => self.field.clone(),
        }
    }
}

/// What „Detail zurücknehmen“ of the `part` `part` leaves at the field of its opening: nothing
/// for one without values from an opening without any, but for a sill, which stays on.
fn taken_back(detail: &OpeningDetail, part: &Value, position: Option<u64>) -> Option<Value> {
    let values = detail.values(part).cloned().unwrap_or_default();
    (!values.is_empty() || position.is_some() || detail.is_switched())
        .then_some(Value::Object(values))
}

/// The detail the record `part` was promoted from, with the ID of the opening; `None` for any
/// other record and for a `part` whose opening is missing in `records` or of another kind.
fn slot_of<'r>(records: &Records, part: &'r Record) -> Option<(&'r str, &'static OpeningDetail)> {
    if kind_of(part) != ComponentKind::Part {
        return None;
    }
    let detail = detail_of_part(&part.json)?;
    let host = part.host()?;
    (kind_of(records.get(host)?) == *detail.host()).then_some((host, detail))
}

impl Details {
    /// Those of the `states` in the order common state, target, incoming branch, which have the
    /// 3D Objects `sides`, once [`one_part_each`] gave each detail one ID.
    pub(super) fn of(states: [&ProjectSnapshot; 3], sides: [&Records; 3]) -> Self {
        let mut slots = BTreeMap::<(String, &str), Slot>::new();
        // The target before the others, should an invalid state have a detail twice.
        for records in [sides[1], sides[2], sides[0]] {
            for (id, record) in records {
                let Some((host, detail)) = slot_of(records, record) else {
                    continue;
                };
                slots
                    .entry((host.to_string(), detail.name()))
                    .or_insert_with(|| Slot {
                        host: host.to_string(),
                        detail,
                        part: id.clone(),
                        branch_id: branch_id(&record.json).map(str::to_string),
                    });
            }
        }
        let slots: Vec<Slot> = slots.into_values().collect();
        let mut types = BTreeSet::new();
        for slot in slots.iter().filter(|slot| slot.detail.is_switched()) {
            for (state, records) in states.into_iter().zip(sides) {
                let Some(host) = records.get(&slot.host) else {
                    continue;
                };
                let mut host = host.json.clone();
                take_out(&mut host, slot.detail);
                if let Some(id) = type_ref(&host)
                    && slot.detail.is_in(&with_type(state, &host))
                {
                    types.insert((id.to_string(), slot.detail.field()));
                }
            }
        }
        Self { slots, types }
    }

    /// The openings of the details whose `part` is among `ids`.
    pub(super) fn hosts_of<'a, 'i>(
        &'a self,
        ids: &'i BTreeSet<&'i String>,
    ) -> impl Iterator<Item = &'a String> {
        self.slots
            .iter()
            .filter(|slot| ids.contains(&slot.part))
            .map(|slot| &slot.host)
    }

    /// The detail `slot` as the side `records` has it; `None` without its opening.
    fn held(&self, slot: &Slot, records: &Records) -> Option<Held> {
        let host = records
            .get(&slot.host)
            .filter(|host| kind_of(host) == *slot.detail.host())?;
        if let Some(part) = records.get(&slot.part)
            && slot_of(records, part) == Some((&slot.host, slot.detail))
        {
            let mut part = Record {
                text: None,
                ..part.clone()
            };
            let position = take_position(&mut part.json);
            return Some(Held {
                at: At::Part,
                part: Some(part),
                field: None,
                position,
            });
        }
        let field = host
            .json
            .get("parameters")
            .and_then(|parameters| parameters.get(slot.detail.field()))
            .cloned();
        let is_there = !slot.detail.is_switched()
            || match &field {
                Some(field) => field.is_object(),
                None => type_ref(&host.json)
                    .is_some_and(|id| self.types.contains(&(id.to_string(), slot.detail.field()))),
            };
        let position = field
            .is_some()
            .then(|| place_of(&host.json, &self.others(slot, records), slot.detail))
            .flatten();
        let part = is_there.then(|| {
            let values = field
                .clone()
                .filter(Value::is_object)
                .unwrap_or_else(|| Value::Object(Map::new()));
            let mut json = part_record(&slot.part, &slot.host, slot.detail, values);
            set_branch_id(&mut json, slot.branch_id.as_deref());
            Record {
                path: host.path.with_file_name(format!("{}.json", slot.part)),
                json,
                text: None,
            }
        });
        Some(Held {
            at: if is_there { At::Host } else { At::Nowhere },
            part,
            field,
            position,
        })
    }

    /// The other promoted details of the opening of `slot` in `records`, each with its `part`.
    fn others<'r>(
        &self,
        slot: &Slot,
        records: &'r Records,
    ) -> Vec<(&'static OpeningDetail, &'r Value)> {
        self.slots
            .iter()
            .filter(|other| other.host == slot.host && other.part != slot.part)
            .filter_map(|other| Some((other.detail, &records.get(&other.part)?.json)))
            .collect()
    }

    /// Writes `held` into the opening of `slot` in `records`, if it is there.
    fn put_into_host(&self, slot: &Slot, records: &mut Records, held: &Held) {
        let Some(field) = held.in_host(slot.detail) else {
            return;
        };
        let Some(host) = records.get(&slot.host) else {
            return;
        };
        let json = put_back(
            &host.json,
            &self.others(slot, records),
            slot.detail,
            held.position,
            field,
        );
        if let Some(host) = records.get_mut(&slot.host) {
            host.json = json;
            host.text = None;
        }
    }

    /// The common state `base` and the `target` with the details apart, for the entries of
    /// step 1.
    pub(super) fn step1<'a>(&'a self, base: &'a Records, target: &'a Records) -> Step1<'a> {
        let mut apart = Step1 {
            details: self,
            sides: [base, target],
            base: Cow::Borrowed(base),
            target: Cow::Borrowed(target),
            cases: Vec::new(),
        };
        for slot in &self.slots {
            let (Some(old), Some(now)) = (self.held(slot, base), self.held(slot, target)) else {
                continue;
            };
            if old.at != At::Part && now.at != At::Part {
                continue;
            }
            for (records, held) in [(&mut apart.base, &old), (&mut apart.target, &now)] {
                let part = held.part.clone().filter(|_| held.at == At::Part);
                set_apart(records.to_mut(), slot, part);
            }
            apart.cases.push((slot, old, now));
        }
        apart
    }

    /// The three states with the details apart, for the entries of step 2; `target` is that
    /// after step 1.
    pub(super) fn step2<'a>(
        &'a self,
        base: &'a Records,
        target: &'a Records,
        incoming: &'a Records,
    ) -> Step2<'a> {
        let mut apart = Step2 {
            details: self,
            sides: [base, target, incoming],
            base: Cow::Borrowed(base),
            target: Cow::Borrowed(target),
            incoming: Cow::Borrowed(incoming),
            cases: Vec::new(),
        };
        for slot in &self.slots {
            // Without its opening on both sides the detail goes with that.
            let (Some(target), Some(incoming)) =
                (self.held(slot, target), self.held(slot, incoming))
            else {
                continue;
            };
            let base = self.held(slot, base);
            let was_promoted = base.as_ref().is_some_and(|base| base.at == At::Part);
            if target.at != At::Part && incoming.at != At::Part {
                // Both took it back: an opening like any other.
                if let Some(base) = base.filter(|_| was_promoted) {
                    let records = apart.base.to_mut();
                    set_apart(records, slot, None);
                    self.put_into_host(slot, records, &base);
                }
                continue;
            }
            let switched_off = target.at == At::Nowhere || incoming.at == At::Nowhere;
            let base_part = base.as_ref().and_then(|base| {
                let mut part = base.part.clone()?;
                if !was_promoted && switched_off {
                    part.json[NOT_PROMOTED] = json!(true);
                } else if !was_promoted && target.at != At::Part {
                    // The incoming branch promoted it: a new `part`.
                    return None;
                }
                Some(part)
            });
            let target_part = target.part.clone().filter(|_| target.at == At::Part);
            // The target promoted it: what the incoming branch changed in the opening is a change
            // of the `part`. If it was promoted before, the incoming branch took it back.
            let incoming_part = incoming
                .part
                .clone()
                .filter(|_| incoming.at == At::Part || !was_promoted);
            set_apart(apart.base.to_mut(), slot, base_part);
            set_apart(apart.target.to_mut(), slot, target_part);
            set_apart(apart.incoming.to_mut(), slot, incoming_part);
            apart.cases.push(Case {
                slot,
                base,
                target,
                incoming,
            });
        }
        apart
    }

    /// Gives the details of the openings and `part`s among `taken`, which `result` has from the
    /// branch `other` („Aus Branch übernehmen“), one place each in `result`. A detail the
    /// `current` branch promoted stays promoted, with the values of the opening taken over; one
    /// the other branch took back since the common state goes back with it, unless something
    /// still sits in its `part`.
    pub(super) fn taken_over(
        &self,
        result: &mut Records,
        taken: &[String],
        [common, current, other]: [&Records; 3],
    ) {
        for slot in &self.slots {
            if !result.contains_key(&slot.host) {
                continue;
            }
            if taken.contains(&slot.part) {
                strip(result, slot);
                continue;
            }
            if !taken.contains(&slot.host) {
                continue;
            }
            let (Some(own), Some(theirs)) = (self.held(slot, current), self.held(slot, other))
            else {
                continue;
            };
            if own.at != At::Part {
                continue;
            }
            let was_promoted = self
                .held(slot, common)
                .is_some_and(|common| common.at == At::Part);
            let filled = result
                .values()
                .any(|record| record.host() == Some(slot.part.as_str()));
            if !filled && (was_promoted || theirs.at == At::Nowhere) {
                result.remove(&slot.part);
                continue;
            }
            let Some(mut part) = own.part else { continue };
            let mut position = own.position;
            if let Some(theirs_json) = theirs.json() {
                let values = slot.detail.values(theirs_json).cloned().unwrap_or_default();
                part.json["parameters"][slot.detail.field()] = Value::Object(values);
                position = theirs.position;
            }
            part.json = with_position(&part.json, position);
            strip(result, slot);
            result.insert(slot.part.clone(), part);
        }
        self.word_for_word(result, &[current, other]);
    }

    /// Each opening and `part` of the details in `records` that is as one of `sides` has it as
    /// the record of that side.
    fn word_for_word(&self, records: &mut Records, sides: &[&Records]) {
        for id in self.slots.iter().flat_map(|slot| [&slot.host, &slot.part]) {
            let Some(record) = records.get(id) else {
                continue;
            };
            let known = sides
                .iter()
                .filter_map(|side| side.get(id))
                .find(|known| same(Some(&known.json), Some(&record.json)));
            if let Some(known) = known {
                records.insert(id.clone(), known.clone());
            }
        }
    }
}

/// Takes the field of the detail `slot` out of its opening in `records`.
fn strip(records: &mut Records, slot: &Slot) {
    if let Some(host) = records.get_mut(&slot.host)
        && take_out(&mut host.json, slot.detail)
    {
        host.text = None;
    }
}

/// `records` with the detail `slot` out of its opening and `part` as its `part`.
fn set_apart(records: &mut Records, slot: &Slot, part: Option<Record>) {
    strip(records, slot);
    match part {
        Some(part) => records.insert(slot.part.clone(), part),
        None => records.remove(&slot.part),
    };
}

/// The two states step 1 compares, with the details apart.
pub(super) struct Step1<'a> {
    details: &'a Details,
    sides: [&'a Records; 2],
    pub(super) base: Cow<'a, Records>,
    pub(super) target: Cow<'a, Records>,
    /// The details taken apart, as the common state and the target have them.
    cases: Vec<(&'a Slot, Held, Held)>,
}

impl Step1<'_> {
    /// Gives the entry of a detail promoted or taken back the values that changed with it.
    pub(super) fn describe(&self, items: &mut [RawItem]) {
        for (slot, old, now) in &self.cases {
            if let Some(item) = entry_of(items, slot)
                && item.kind != MergeItemKind::Updated
            {
                item.parameter_changes = changes(Some(old), now);
            }
        }
    }

    /// The target after step 1, `records`, with each detail in one place again.
    pub(super) fn joined(&self, mut records: Records) -> Records {
        for (slot, old, now) in &self.cases {
            match records.get_mut(&slot.part) {
                Some(part) => {
                    let as_now = same(Some(&part.json), now.json());
                    let position = if as_now { now } else { old }.position;
                    part.json = with_position(&part.json, position);
                }
                None => {
                    let taken_back = now.at == At::Part;
                    let held = if taken_back { old } else { now };
                    self.details.put_into_host(slot, &mut records, held);
                }
            }
        }
        let [base, target] = self.sides;
        self.details.word_for_word(&mut records, &[target, base]);
        records
    }
}

/// The three states step 2 compares, with the details apart.
pub(super) struct Step2<'a> {
    details: &'a Details,
    sides: [&'a Records; 3],
    pub(super) base: Cow<'a, Records>,
    pub(super) target: Cow<'a, Records>,
    pub(super) incoming: Cow<'a, Records>,
    cases: Vec<Case<'a>>,
}

/// A detail taken apart for step 2, as each state has it; the common state may lack the
/// opening.
struct Case<'a> {
    slot: &'a Slot,
    base: Option<Held>,
    target: Held,
    incoming: Held,
}

impl Case<'_> {
    fn base_json(&self) -> Option<&Value> {
        self.base.as_ref().and_then(Held::json)
    }

    fn was_promoted(&self) -> bool {
        self.base.as_ref().is_some_and(|base| base.at == At::Part)
    }

    /// The place of the field in the opening after both sides: that of the side that changed
    /// it, of the target if both did.
    fn position(&self) -> Option<u64> {
        let base = self.base.as_ref().and_then(|base| base.position);
        if self.target.position == base || self.target.at == At::Nowhere {
            self.incoming.position
        } else {
            self.target.position
        }
    }
}

impl Step2<'_> {
    /// Gives the entry of a detail the incoming branch promoted its contradictions to the values
    /// the target has in the opening, and that of one promoted or taken back the values that
    /// changed with it.
    pub(super) fn describe(&self, items: &mut [RawItem]) {
        for case in &self.cases {
            let Some(item) = entry_of(items, case.slot) else {
                continue;
            };
            if item.kind == MergeItemKind::Updated {
                continue;
            }
            item.parameter_changes = changes(case.base.as_ref(), &case.incoming);
            if item.kind == MergeItemKind::Created && case.target.at == At::Host {
                merge(
                    case.base_json(),
                    case.target.json(),
                    case.incoming.json(),
                    &mut item.conflicts,
                );
            }
        }
    }

    /// The result of the merge, `records`, with the entries `items` taken, with each detail in
    /// one place again and the values of both sides in it.
    pub(super) fn joined(&self, mut records: Records, items: &[MergeItem]) -> Records {
        for case in &self.cases {
            let slot = case.slot;
            let item = items.iter().find(|item| item.entity_id == slot.part);
            if let Some(part) = records.get_mut(&slot.part) {
                if case.target.at != At::Part {
                    // The `part` of the incoming branch, with what the target changed in the
                    // opening.
                    let restored = item.is_some_and(|item| item.kind == MergeItemKind::Restore);
                    let merged = merge_decided(
                        case.base_json(),
                        case.target.json(),
                        case.incoming.json(),
                        &mut Vec::new(),
                        &|path| {
                            restored
                                || item.is_some_and(|item| {
                                    item.conflicts.iter().any(|conflict| {
                                        conflict.path == path && conflict.takes_incoming()
                                    })
                                })
                        },
                    );
                    if let Some(merged) = merged {
                        part.json = merged;
                        part.text = None;
                    }
                }
                part.json = with_position(&part.json, case.position());
                continue;
            }
            let mut held = case.target.clone();
            if case.target.at == At::Part {
                // Taken back or switched off as by the incoming branch, with what the target
                // changed in the `part`.
                held = case.incoming.clone();
                let merged = merge_decided(
                    case.base_json(),
                    case.target.json(),
                    case.incoming.json(),
                    &mut Vec::new(),
                    &|_| true,
                );
                if case.incoming.at == At::Host
                    && let Some(merged) = merged
                    && !same(Some(&merged), case.incoming.json())
                {
                    held.field = slot.detail.values(&merged).cloned().map(Value::Object);
                }
            }
            self.details.put_into_host(slot, &mut records, &held);
        }
        let [_, target, incoming] = self.sides;
        self.details
            .word_for_word(&mut records, &[target, incoming]);
        records
    }

    /// The incoming branch with the entries of step 2 not taken as in the common state,
    /// `records`, for its floor plan: each detail where the incoming branch has it, or as in the
    /// common state again.
    pub(super) fn incoming_joined(&self, mut records: Records) -> Records {
        for case in &self.cases {
            let slot = case.slot;
            let base = case.base.as_ref().unwrap_or(&case.incoming);
            let Some(part) = records.get_mut(&slot.part) else {
                let held = if case.incoming.at == At::Part {
                    base
                } else {
                    &case.incoming
                };
                self.details.put_into_host(slot, &mut records, held);
                continue;
            };
            let as_incoming = same(Some(&part.json), case.incoming.json());
            if as_incoming && case.incoming.at == At::Part {
                part.json = with_position(&part.json, case.incoming.position);
            } else if !as_incoming && case.was_promoted() {
                part.json = with_position(&part.json, base.position);
            } else {
                records.remove(&slot.part);
                let held = if as_incoming { &case.incoming } else { base };
                self.details.put_into_host(slot, &mut records, held);
            }
        }
        let [base, _, incoming] = self.sides;
        self.details.word_for_word(&mut records, &[incoming, base]);
        records
    }
}

fn entry_of<'i>(items: &'i mut [RawItem], slot: &Slot) -> Option<&'i mut MergeItem> {
    items
        .iter_mut()
        .map(RawItem::item_mut)
        .find(|item| item.entity_id == slot.part)
}

/// The values of a detail that changed from `old` to `now`, wherever each stands.
fn changes(old: Option<&Held>, now: &Held) -> Vec<crate::ParameterChange> {
    match (old.and_then(Held::json), now.json()) {
        (Some(old), Some(now)) => parameter_changes(old, now),
        _ => Vec::new(),
    }
}

/// Whether the entry `item` of a detail stands for its opening too, which has none of its own
/// among `items`: an answer to it shows there.
pub(super) fn confirmed_hosts<'a>(details: &'a Details, items: &[MergeItem]) -> Vec<&'a str> {
    details
        .slots
        .iter()
        .filter(|slot| !items.iter().any(|item| item.entity_id == slot.host))
        .filter(|slot| {
            items.iter().any(|item| {
                item.entity_id == slot.part
                    && matches!(
                        item.status,
                        MergeItemStatus::Decided(MergeAnswer::Keep | MergeAnswer::Take)
                    )
            })
        })
        .map(|slot| slot.host.as_str())
        .collect()
}

/// Takes the component `id` with all that sits in it out of `records` („Weglassen“). A `part`
/// goes back into its opening, which keeps the values, as a detail is never gone while its host
/// is there.
pub(super) fn omit(records: &mut Records, id: &str) {
    for inside in super::items::descendants(id, records) {
        records.remove(&inside);
    }
    let Some(mut part) = records.remove(id) else {
        return;
    };
    let Some((host, detail)) = slot_of(records, &part) else {
        return;
    };
    let host_id = host.to_string();
    // Of a detail that stands there twice the other place stays.
    let siblings: Vec<(&'static OpeningDetail, &Value)> = records
        .values()
        .filter(|other| other.host() == Some(host_id.as_str()))
        .filter_map(|other| Some((slot_of(records, other)?.1, &other.json)))
        .collect();
    let host = &records[&host_id];
    let twice = siblings.iter().any(|(other, _)| *other == detail)
        || host.json["parameters"].get(detail.field()).is_some();
    let position = take_position(&mut part.json);
    let Some(field) = taken_back(detail, &part.json, position).filter(|_| !twice) else {
        return;
    };
    let json = put_back(&host.json, &siblings, detail, position, field);
    if let Some(host) = records.get_mut(&host_id) {
        host.json = json;
        host.text = None;
    }
}

/// Whose ID a detail promoted on both sides keeps, where no Main ID decides it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Keeps {
    /// That of the target.
    Target,
    /// That of the incoming branch: into `main` its numbers are given out already (#463).
    Incoming,
    /// That of the target even if it is a Branch ID: a take-over leaves the current branch its
    /// IDs.
    TargetAlways,
}

/// How the `part`s of the common state, the target and the incoming branch get one ID each.
#[derive(Debug, Default)]
pub(super) struct OnePart {
    /// The records to change in each of the three states.
    pub(super) changes: [Vec<ChangedRecord>; 3],
    /// The IDs that went into another one, for the Zuordnungstabelle.
    pub(super) main_ids: Vec<MainId>,
    /// The Main IDs of the target that became others.
    pub(super) moved: Vec<IdMove>,
    /// The new IDs in the incoming branch by its own.
    pub(super) incoming: BTreeMap<String, String>,
    /// The IDs both sides created for the same detail of the same opening.
    pub(super) same: BTreeSet<String>,
}

/// Gives each detail that more than one of the `states` (common state, target, incoming
/// branch) has promoted under different IDs one ID: a Main ID before a Branch ID, as it is final
/// (ADR 0019), then a new one before that of the common state, which its side retired, then as
/// `keeps` says. The other `part` goes into it, with every reference to it, so what sits in it
/// moves over. An ID of the target that is in the way moves up into `main`; otherwise that ID
/// is the error, as for two entities with the same new ID.
pub(super) fn one_part_each(
    states: [&ProjectSnapshot; 3],
    keeps: Keeps,
) -> Result<OnePart, String> {
    let promoted = states.map(|state| {
        let mut parts = BTreeMap::<(String, &'static str), String>::new();
        for object in state.objects() {
            if object.kind() == &ComponentKind::Part
                && let Some(host) = object_json(state, object.id()).and_then(object_host_reference)
            {
                for (detail, part) in parts_of(state, host) {
                    parts.insert((host.to_string(), detail.name()), part.id().to_string());
                }
            }
        }
        parts
    });
    let mut one = OnePart::default();
    if promoted.iter().all(BTreeMap::is_empty) {
        return Ok(one);
    }
    let [base, target, incoming] = states;
    let mut numbers = Numbers::of(states);
    let mut renamed: [BTreeMap<String, String>; 3] = Default::default();
    // The `branchId` of each ID that stays.
    let mut branch_ids = BTreeMap::<String, Option<String>>::new();
    let slots: BTreeSet<_> = promoted.iter().flat_map(BTreeMap::keys).collect();
    for slot in slots {
        // An opening new on both sides with one ID may be two.
        if object_json(base, &slot.0).is_none()
            && let (Some(left), Some(right)) =
                (object_json(target, &slot.0), object_json(incoming, &slot.0))
            && !same(Some(left), Some(right))
            && (branch_id(left).is_none() || branch_id(left) != branch_id(right))
        {
            continue;
        }
        let ids = [0, 1, 2].map(|side| promoted[side].get(slot));
        if let (Some(own), Some(other)) = (ids[1], ids[2])
            && own == other
        {
            one.same.insert(own.clone());
        }
        let mut candidates: Vec<(usize, &String)> = [1, 2, 0]
            .into_iter()
            .filter_map(|side| Some((side, ids[side]?)))
            .collect();
        if candidates.iter().all(|(_, id)| *id == candidates[0].1) {
            continue;
        }
        if keeps == Keeps::TargetAlways {
            if ids[1].is_none() {
                continue;
            }
            candidates.truncate(1);
        } else {
            candidates.sort_by_key(|(side, id)| {
                (
                    is_branch_id(id),
                    Some(*id) == ids[0],
                    (*side == 1) == (keeps == Keeps::Incoming),
                )
            });
        }
        // In the common state or the incoming branch no other entity may have it.
        let free = |id: &str| {
            [0, 2].into_iter().all(|side| {
                ids[side].is_some_and(|own| own == id) || states[side].index().entity(id).is_none()
            })
        };
        let stays = match candidates.iter().find(|(_, id)| free(id)) {
            Some((side, id)) => {
                let json = object_json(states[*side], id);
                branch_ids.insert((*id).clone(), json.and_then(branch_id).map(str::to_string));
                (*id).clone()
            }
            None if keeps == Keeps::Incoming => {
                let id = numbers.next(ComponentKind::Part.record_text());
                branch_ids.insert(id.clone(), None);
                id
            }
            None => return Err(candidates[0].1.clone()),
        };
        for side in [1, 2, 0] {
            if let Some(id) = ids[side].filter(|id| **id != stays) {
                renamed[side].insert(id.clone(), stays.clone());
                if is_branch_id(id) && !one.main_ids.iter().any(|known| known.earlier_id() == id) {
                    one.main_ids.push(MainId::new(id.clone(), stays.clone()));
                }
            }
        }
        one.same.insert(stays);
    }

    let in_the_way: Vec<String> = renamed[1]
        .values()
        .filter(|id| target.index().entity(id).is_some() && !renamed[1].contains_key(*id))
        .cloned()
        .collect();
    for id in in_the_way {
        match IdForm::of(&id) {
            Some(IdForm::Main { prefix, .. }) if keeps == Keeps::Incoming => {
                let free = numbers.next(prefix);
                renamed[1].insert(id, free);
            }
            _ => return Err(id),
        }
    }
    let logs: Vec<_> = [target, incoming]
        .into_iter()
        .flat_map(read_merge_logs)
        .collect();
    one.main_ids
        .retain(|known| later_ids(&logs, known.earlier_id()).is_empty());
    one.moved = renamed[1]
        .iter()
        .filter(|(from, _)| !is_branch_id(from))
        .map(|(from, to)| IdMove::new(from.clone(), to.clone()))
        .collect();
    one.changes = [0, 1, 2].map(|side| renaming(states[side], &renamed[side], &branch_ids));
    one.incoming = std::mem::take(&mut renamed[2]);
    if numbers.given {
        one.changes[1].push(numbers.record(target));
    }
    Ok(one)
}

/// The records of `state` with the IDs `renamed`, each `part` with the `branchId` of the one it
/// goes into. Two IDs may change places, so what goes goes before what comes.
fn renaming(
    state: &ProjectSnapshot,
    renamed: &BTreeMap<String, String>,
    branch_ids: &BTreeMap<String, Option<String>>,
) -> Vec<ChangedRecord> {
    let mut changes: Vec<ChangedRecord> = rename_ids(state, renamed, OldId::Forget)
        .into_iter()
        .map(|change| {
            let json = change
                .after()
                .and_then(|text| serde_json::from_str::<Value>(text).ok());
            let Some(mut json) = json else { return change };
            let id = json.get("id").and_then(Value::as_str).unwrap_or_default();
            let Some(branch) = branch_ids
                .get(id)
                .filter(|_| renamed.values().any(|to| to == id))
            else {
                return change;
            };
            set_branch_id(&mut json, branch.as_deref());
            ChangedRecord::new(state, change.path(), Some(format_project_record(&json)))
        })
        .collect();
    changes.sort_by_key(|change| change.after().is_some());
    changes
}

/// The next free Main IDs of a merge into `main`: above every counter and every Main ID of the
/// three states.
struct Numbers {
    highest: BTreeMap<String, u64>,
    /// The counters of the target with the numbers given out.
    counters: BTreeMap<String, u64>,
    given: bool,
}

impl Numbers {
    fn of(states: [&ProjectSnapshot; 3]) -> Self {
        let mut highest = BTreeMap::<String, u64>::new();
        let sides = states.map(Side::of);
        let ids = states
            .into_iter()
            .flat_map(|state| state.index().entities());
        let numbers = ids.filter_map(|entry| match IdForm::of(entry.id()) {
            Some(IdForm::Main { prefix, number }) => Some((prefix.to_string(), number)),
            _ => None,
        });
        let counters = sides
            .iter()
            .flat_map(|side| side.counters.clone())
            .chain(numbers);
        for (prefix, number) in counters {
            let known = highest.entry(prefix).or_insert(0);
            *known = (*known).max(number);
        }
        let [_, target, _] = sides;
        Self {
            highest,
            counters: target.counters,
            given: false,
        }
    }

    fn next(&mut self, prefix: &str) -> String {
        let number = self.highest.entry(prefix.to_string()).or_insert(0);
        *number += 1;
        self.counters.insert(prefix.to_string(), *number);
        self.given = true;
        format!("{prefix}-{number:03}")
    }

    fn record(&self, target: &ProjectSnapshot) -> ChangedRecord {
        ChangedRecord::new(
            target,
            ID_COUNTERS_RECORD,
            Some(counters_text(target, &self.counters)),
        )
    }
}

fn type_ref(json: &Value) -> Option<&str> {
    json.get("references")?.get("typeRef")?.as_str()
}

fn branch_id(json: &Value) -> Option<&str> {
    json.get("branchId")?.as_str()
}

/// Gives the record `json` the `branchId` `branch_id`, directly after its `id`, or none.
fn set_branch_id(json: &mut Value, branch_id: Option<&str>) {
    let Some(record) = json.as_object_mut() else {
        return;
    };
    record.shift_remove("branchId");
    if let Some(branch_id) = branch_id {
        let place = record.keys().position(|key| key == "id");
        record.shift_insert(
            place.map_or(0, |place| place + 1),
            "branchId".to_string(),
            json!(branch_id),
        );
    }
}
