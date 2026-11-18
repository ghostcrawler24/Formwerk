//! The result of a merge as records to write against the target, its check by the kernel,
//! and the finish with the Provenance file and the text of the merge commit.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Value, json};

use super::three_way::same;
use super::{
    MergeAnswer, MergeInfo, MergeItemStatus, MergeOutcome, MergeResult, MergeResultEntry,
    MergeResultOperation, MergeState, Records, Side, kind_of,
};
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::record_diff::parameter_changes;
use crate::validation::{RECORD_SCHEMA_VERSION, validate_project};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectSnapshot, ValidationSeverity};

/// Folder of the Provenance files of the merges, one file per merge.
const MERGE_PROVENANCE_FOLDER: &str = "provenance/merge";

/// The result with the `records` of the merged 3D Objects: every component a side changed
/// against the common state, the records to write against the target, `id-counters.json`
/// with the highest counter of each prefix of the three states, and the kernel's check of
/// the target with these records.
pub(super) fn result(
    target_snapshot: &ProjectSnapshot,
    [base, target, incoming]: [&Side; 3],
    base_records: &Records,
    records: &Records,
    state: &MergeState,
) -> MergeResult {
    let changed: BTreeSet<&String> = state
        .step1
        .iter()
        .chain(&state.step2)
        .flat_map(|item| &item.members)
        .collect();
    let entries = changed
        .into_iter()
        .filter_map(|id| {
            let (operation, parameter_changes, record) =
                match (base_records.get(id), records.get(id)) {
                    (None, None) => return None,
                    (None, Some(now)) => (MergeResultOperation::Created, Vec::new(), now),
                    (Some(old), None) => (MergeResultOperation::Deleted, Vec::new(), old),
                    (Some(old), Some(now)) if same(Some(&old.json), Some(&now.json)) => {
                        (MergeResultOperation::Unchanged, Vec::new(), now)
                    }
                    (Some(old), Some(now)) => (
                        MergeResultOperation::Updated,
                        parameter_changes(&old.json, &now.json),
                        now,
                    ),
                };
            Some(MergeResultEntry {
                entity_id: id.clone(),
                component_kind: kind_of(record),
                operation,
                parameter_changes,
            })
        })
        .collect();

    let mut changed_records = object_records(target_snapshot, &target.records, records);
    let mut counters = BTreeMap::new();
    for side in [base, target, incoming] {
        for (prefix, counter) in &side.counters {
            let highest = counters.entry(prefix.clone()).or_insert(0);
            *highest = (*highest).max(*counter);
        }
    }
    if counters != target.counters {
        changed_records.push(ChangedRecord::new(
            target_snapshot,
            ID_COUNTERS_RECORD,
            Some(counters_text(target_snapshot, &counters)),
        ));
    }
    changed_records.sort_by(|left, right| left.path().cmp(right.path()));
    let report = validate_project(&target_snapshot.with_changes(&changed_records));
    MergeResult {
        entries,
        report,
        records: changed_records,
    }
}

/// The records that make the 3D Objects of the target those of the result: a new or changed
/// one written, word for word as its side has it while the merge did not change it, one that
/// is gone deleted. A record that only differs in formatting stays.
pub(super) fn object_records(
    target_snapshot: &ProjectSnapshot,
    target: &Records,
    result: &Records,
) -> Vec<ChangedRecord> {
    let ids: BTreeSet<&String> = target.keys().chain(result.keys()).collect();
    let mut records = Vec::new();
    for id in ids {
        let write = |record: &super::Record| {
            ChangedRecord::new(
                target_snapshot,
                record.path.clone(),
                Some(
                    record
                        .text
                        .clone()
                        .unwrap_or_else(|| format_project_record(&record.json)),
                ),
            )
        };
        match (target.get(id), result.get(id)) {
            (Some(old), None) => {
                records.push(ChangedRecord::new(target_snapshot, old.path.clone(), None));
            }
            (None, Some(new)) => records.push(write(new)),
            (Some(old), Some(new)) if old.path != new.path => {
                records.push(ChangedRecord::new(target_snapshot, old.path.clone(), None));
                records.push(write(new));
            }
            (Some(old), Some(new)) if !same(Some(&old.json), Some(&new.json)) => {
                records.push(write(new));
            }
            _ => {}
        }
    }
    records
}

/// Text of `id-counters.json` with `counters`: the target's record keeps its other fields,
/// a new one holds only the counters.
fn counters_text(target_snapshot: &ProjectSnapshot, counters: &BTreeMap<String, u64>) -> String {
    let counters = Value::Object(
        counters
            .iter()
            .map(|(prefix, counter)| (prefix.clone(), Value::from(*counter)))
            .collect(),
    );
    let mut json = target_snapshot
        .record(ID_COUNTERS_RECORD)
        .and_then(|record| record.json())
        .filter(|json| json.is_object())
        .cloned()
        .unwrap_or_else(
            || json!({ "recordSchemaVersion": RECORD_SCHEMA_VERSION, "type": "idCounters" }),
        );
    json["counters"] = counters;
    format_project_record(&json)
}

/// The finish of a merge whose result has no error: its records, the Provenance file and
/// the text of the merge commit.
pub(super) fn finish(
    target_snapshot: &ProjectSnapshot,
    info: &MergeInfo,
    state: &MergeState,
    time: &str,
    short_id: &str,
) -> MergeOutcome {
    let result = state
        .result()
        .expect("the caller checked that the merge is done");
    // A contradiction gives one answer per parameter, with its path.
    let answers = |items: &[super::MergeItem]| -> Vec<ProvenanceAnswer> {
        items
            .iter()
            .flat_map(|item| match item.status {
                MergeItemStatus::Decided(_) if !item.conflicts.is_empty() => item
                    .conflicts
                    .iter()
                    .filter_map(|conflict| {
                        Some(ProvenanceAnswer {
                            entity_id: item.entity_id.clone(),
                            path: Some(conflict.path.clone()),
                            decision: conflict.answer?.provenance_word(),
                        })
                    })
                    .collect(),
                MergeItemStatus::Decided(answer) => vec![ProvenanceAnswer {
                    entity_id: item.entity_id.clone(),
                    path: None,
                    decision: item.provenance_word(answer),
                }],
                _ => Vec::new(),
            })
            .collect()
    };
    let provenance = MergeProvenance {
        time,
        target: &info.target,
        source: &info.source,
        base_commit: &info.base_commit,
        target_commit: &info.target_commit,
        source_commit: &info.source_commit,
        renumbered: Vec::new(),
        answers: ProvenanceAnswers {
            step1: answers(&state.step1),
            step2: answers(&state.step2),
            fixes: Vec::new(),
        },
    };
    let path = PathBuf::from(format!(
        "{MERGE_PROVENANCE_FOLDER}/{}-{short_id}.json",
        time.replace(':', "-")
    ));
    let mut records = result.records.clone();
    records.push(ChangedRecord::new(
        target_snapshot,
        path,
        Some(format_project_record(&provenance)),
    ));
    records.sort_by(|left, right| left.path().cmp(right.path()));
    MergeOutcome {
        records,
        commit_message: commit_message(info, state),
    }
}

/// „Merge <source> in <target>“; after an empty line one line per answer that was not
/// „behalten“ or „übernehmen“ and one per contradiction („- wall-001 parameters.height: wie
/// variante“); after another the Validation Warnings of the result under `Warnungen:`, as
/// the Model Commit lists them.
fn commit_message(info: &MergeInfo, state: &MergeState) -> String {
    let mut message = format!("Merge {} in {}\n", info.source, info.target);
    let listed: String = state
        .step1
        .iter()
        .chain(&state.step2)
        .flat_map(|item| match item.status {
            MergeItemStatus::Decided(answer) => item
                .listed(answer)
                .map(|word| format!("- {}: {word}\n", item.entity_id))
                .into_iter()
                .chain(item.conflicts.iter().filter_map(|conflict| {
                    let branch = match conflict.answer? {
                        MergeAnswer::Incoming => &info.source,
                        _ => &info.target,
                    };
                    Some(match conflict.path.as_str() {
                        "" => format!("- {}: wie {branch}\n", item.entity_id),
                        path => format!("- {} {path}: wie {branch}\n", item.entity_id),
                    })
                }))
                .collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .collect();
    if !listed.is_empty() {
        message.push('\n');
        message.push_str(&listed);
    }
    let warnings: String = state
        .result()
        .map(|result| {
            result
                .report
                .diagnostics_of(ValidationSeverity::Warning)
                .map(|warning| match warning.project_entity_id() {
                    Some(entity_id) => format!("- {entity_id}: {}\n", warning.message()),
                    None => format!("- {}\n", warning.message()),
                })
                .collect()
        })
        .unwrap_or_default();
    if !warnings.is_empty() {
        message.push_str("\nWarnungen:\n");
        message.push_str(&warnings);
    }
    message
}

/// The Provenance file `provenance/merge/<time>-<short id>.json` of a merge.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MergeProvenance<'a> {
    time: &'a str,
    target: &'a str,
    source: &'a str,
    base_commit: &'a str,
    target_commit: &'a str,
    source_commit: &'a str,
    /// The new IDs of the incoming branch renumbered with their branch (#367).
    renumbered: Vec<Value>,
    answers: ProvenanceAnswers,
}

#[derive(Serialize)]
struct ProvenanceAnswers {
    step1: Vec<ProvenanceAnswer>,
    step2: Vec<ProvenanceAnswer>,
    /// The repairs of the result (#369).
    fixes: Vec<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProvenanceAnswer {
    entity_id: String,
    /// The path of the parameter of an answer to a contradiction.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    decision: &'static str,
}
