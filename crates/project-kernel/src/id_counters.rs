//! ID assignment without reuse: the optional Project Record `id-counters.json` keeps the
//! highest number ever given out per ID prefix, so an ID never comes back, not even after
//! the Project Entity with the highest number was deleted.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::Value;

use crate::id_scheme::{IdForm, IdScheme};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectSnapshot};

/// Path of the record, relative to the project folder.
pub(crate) const ID_COUNTERS_RECORD: &str = "id-counters.json";

/// The IDs one change gives out or deletes, and the counters they leave in
/// `id-counters.json`.
pub(crate) struct IdAssignment<'a> {
    snapshot: &'a ProjectSnapshot,
    /// Highest number given out by this change, or of an ID it deleted above the counter,
    /// per prefix: the counters it writes.
    assigned: BTreeMap<String, u64>,
    /// In a branch: every ID and `branchId` in the state and every Branch ID this change gave
    /// out, which a new Branch ID must not be; filled at its first Branch ID.
    taken: Option<BTreeSet<String>>,
}

impl<'a> IdAssignment<'a> {
    pub(crate) fn new(snapshot: &'a ProjectSnapshot) -> Self {
        Self {
            snapshot,
            assigned: BTreeMap::new(),
            taken: None,
        }
    }

    /// `<prefix>-NNN` with at least three digits: one more than the counter of `prefix`,
    /// than the highest number of any Project Entity ID of the form `<prefix>-<digits>` and
    /// than any number this change gave out already, whichever is highest. Gaps are never
    /// filled. A project without `id-counters.json`, such as one from M1, counts from its
    /// highest ID.
    ///
    /// In a branch ([`IdScheme::Branch`]) it is a Branch ID `<prefix>~<code>-<random>`
    /// instead, drawn again while it is an ID or `branchId` in the state or was given out by
    /// this change already; the counters stay as they are.
    pub(crate) fn next_id(&mut self, prefix: &str) -> String {
        if let IdScheme::Branch { code, random } = self.snapshot.id_scheme() {
            let taken = self.taken.get_or_insert_with(|| taken_ids(self.snapshot));
            loop {
                let id = format!("{prefix}~{code}-{}", random.next_random_part());
                if taken.insert(id.clone()) {
                    return id;
                }
            }
        }
        let highest_existing = self
            .snapshot
            .index()
            .entities()
            .filter_map(|entry| numbered_id(entry.id()))
            .filter(|(id_prefix, _)| *id_prefix == prefix)
            .map(|(_, number)| number)
            .max()
            .unwrap_or(0);
        let highest_assigned = self.assigned.get(prefix).copied().unwrap_or(0);
        let number = highest_existing
            .max(self.counter(prefix))
            .max(highest_assigned)
            .saturating_add(1);
        self.assigned.insert(prefix.to_string(), number);
        format!("{prefix}-{number:03}")
    }

    /// Keeps the ID `id` of a Project Entity this change deletes from being given out
    /// again: for an ID of the form `<prefix>-<digits>` whose number is above the counter
    /// of its prefix, the counter goes up to it. Otherwise the next ID would count from the
    /// highest ID left, where the counter is behind: in a project from M1 without
    /// `id-counters.json` or for a record written by hand.
    pub(crate) fn retire(&mut self, id: &str) {
        let Some((prefix, number)) = numbered_id(id) else {
            return;
        };
        let highest = self
            .counter(prefix)
            .max(self.assigned.get(prefix).copied().unwrap_or(0));
        if number > highest {
            self.assigned.insert(prefix.to_string(), number);
        }
    }

    /// `id-counters.json` as this change leaves it, with the counter of every prefix it gave
    /// out or retired an ID for; `None` if there is none, so the change leaves the record
    /// alone.
    pub(crate) fn changed_record(&self) -> Option<ChangedRecord> {
        let text = self.record_text()?;
        Some(ChangedRecord::new(
            self.snapshot,
            ID_COUNTERS_RECORD,
            Some(text),
        ))
    }

    /// Text of `id-counters.json` with the counter of every prefix this change gave out or
    /// retired an ID for; `None` if there is none. A new record holds only these counters.
    /// An existing one keeps its other fields and their order; a record that cannot take
    /// the counters stays as it is, and validation blocks the change for it.
    fn record_text(&self) -> Option<String> {
        if self.assigned.is_empty() {
            return None;
        }
        let Some(record) = self.snapshot.record(ID_COUNTERS_RECORD) else {
            return Some(format_project_record(&IdCountersJson {
                record_schema_version: RECORD_SCHEMA_VERSION,
                record_type: "idCounters",
                counters: &self.assigned,
            }));
        };
        Some(
            record
                .json()
                .cloned()
                .and_then(|json| self.with_counters(json))
                .map_or_else(
                    || record.text().to_string(),
                    |json| format_project_record(&json),
                ),
        )
    }

    /// `json` with the counters of this change in its `counters` object, which keeps its
    /// other counters and is sorted by prefix. `None` if `counters` is no object or holds a
    /// counter of one of these prefixes that is no integer of at least 0, so a counter that
    /// cannot be read is never overwritten.
    fn with_counters(&self, mut json: Value) -> Option<Value> {
        let counters = json.get_mut("counters")?.as_object_mut()?;
        if self.assigned.keys().any(|prefix| {
            counters
                .get(prefix)
                .is_some_and(|counter| !counter.is_u64())
        }) {
            return None;
        }
        for (prefix, number) in &self.assigned {
            counters.insert(prefix.clone(), Value::from(*number));
        }
        counters.sort_keys();
        Some(json)
    }

    /// The counter of `prefix` in `id-counters.json`; 0 without the record or the counter,
    /// and for a counter that is no integer of at least 0, which validation reports.
    pub(crate) fn counter(&self, prefix: &str) -> u64 {
        self.snapshot
            .record(ID_COUNTERS_RECORD)
            .and_then(|record| record.json())
            .and_then(|json| json.get("counters"))
            .and_then(|counters| counters.get(prefix))
            .and_then(Value::as_u64)
            .unwrap_or(0)
    }
}

/// The IDs of all Project Entities of `snapshot` and every `branchId` in its records, at
/// any depth.
fn taken_ids(snapshot: &ProjectSnapshot) -> BTreeSet<String> {
    fn branch_ids(json: &Value, taken: &mut BTreeSet<String>) {
        match json {
            Value::Object(fields) => {
                for (key, value) in fields {
                    match value {
                        Value::String(id) if key == "branchId" => {
                            taken.insert(id.clone());
                        }
                        _ => branch_ids(value, taken),
                    }
                }
            }
            Value::Array(values) => values.iter().for_each(|value| branch_ids(value, taken)),
            _ => {}
        }
    }
    let mut taken: BTreeSet<String> = snapshot
        .index()
        .entities()
        .map(|entry| entry.id().to_string())
        .collect();
    for json in snapshot.records().iter().filter_map(|record| record.json()) {
        branch_ids(json, &mut taken);
    }
    taken
}

/// The prefix of a Main ID or a Branch ID, e.g. `wall` of `wall-007` or `wall~DV-7f3k9q`;
/// `None` for an ID of another form.
pub(crate) fn id_prefix(id: &str) -> Option<&str> {
    IdForm::of(id).map(|form| form.prefix())
}

/// Prefix and number of a Main ID `<prefix>-<digits>`, e.g. `("wall", 7)` for `wall-007`;
/// `None` for any other ID, such as `storey-ground` or a Branch ID.
pub(crate) fn numbered_id(id: &str) -> Option<(&str, u64)> {
    match IdForm::of(id)? {
        IdForm::Main { prefix, number } => Some((prefix, number)),
        IdForm::Branch { .. } => None,
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct IdCountersJson<'a> {
    record_schema_version: i64,
    #[serde(rename = "type")]
    record_type: &'static str,
    counters: &'a BTreeMap<String, u64>,
}

/// `id-counters.json` of `snapshot` with the counter of each of `prefixes` as `common` has it,
/// left out where `common` has none (#465): a branch whose own numbers become Branch IDs gives
/// them back, because they were never in `main`. This is the one time a counter goes down
/// (ADR 0005 keeps them up for Rückgängig). `None` if the record stays as it is, also when it
/// is missing or its `counters` is no object.
pub(crate) fn counters_reset_to(
    snapshot: &ProjectSnapshot,
    common: Option<&ProjectSnapshot>,
    prefixes: &BTreeSet<String>,
) -> Option<ChangedRecord> {
    let record = snapshot.record(ID_COUNTERS_RECORD)?;
    let mut json = record.json()?.clone();
    let counters = json.get_mut("counters")?.as_object_mut()?;
    let common = common
        .and_then(|common| common.record(ID_COUNTERS_RECORD))
        .and_then(|record| record.json())
        .and_then(|json| json.get("counters"));
    for prefix in prefixes {
        match common.and_then(|counters| counters.get(prefix)) {
            Some(counter) => counters.insert(prefix.clone(), counter.clone()),
            None => counters.remove(prefix),
        };
    }
    (json != *record.json()?).then(|| {
        ChangedRecord::new(
            snapshot,
            ID_COUNTERS_RECORD,
            Some(format_project_record(&json)),
        )
    })
}
