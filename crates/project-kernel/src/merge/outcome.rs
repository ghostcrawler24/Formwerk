//! The result of a merge as records to write against the target, its check by the kernel,
//! its repairs (fit, move, omit; #369), and the finish with the Provenance file and the text
//! of the merge commit.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::Serialize;
use serde_json::{Value, json};

use super::items::descendants;
use super::parts::PartsResult;
use super::renumber::Renumbering;
use super::three_way::same;
use super::{
    MergeAnswer, MergeFix, MergeInfo, MergeItemStatus, MergeOutcome, MergeResult, MergeResultEntry,
    MergeResultOperation, MergeState, Records, Side, kind_of,
};
use crate::id_counters::ID_COUNTERS_RECORD;
use crate::opening_fit::fit_openings;
use crate::opening_move::{OpeningMove, move_openings};
use crate::record_diff::parameter_changes;
use crate::validation::{RECORD_SCHEMA_VERSION, validate_project};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot, ValidationSeverity};

/// Folder of the Provenance files of the merges, one file per merge.
pub(super) const MERGE_PROVENANCE_FOLDER: &str = "provenance/merge";

/// The result before its repairs: its 3D Objects and the components with a Validation Error
/// in it, against which a repair is given and kept.
pub(super) struct Unfixed {
    records: Records,
    errors: BTreeSet<String>,
    /// The records of the parts beside the 3D Objects (#370), which the check includes.
    parts: Vec<ChangedRecord>,
}

impl Unfixed {
    /// The check of the result `records` by the kernel.
    pub(super) fn of(
        target_snapshot: &ProjectSnapshot,
        sides: [&Side; 3],
        records: Records,
        parts: Vec<ChangedRecord>,
    ) -> Self {
        let report = validate_project(&target_snapshot.with_changes(&changed_records(
            target_snapshot,
            sides,
            &records,
            &parts,
        )));
        let errors = report
            .diagnostics_of(ValidationSeverity::Error)
            .filter_map(|error| error.project_entity_id())
            .map(str::to_string)
            .collect();
        Self {
            records,
            errors,
            parts,
        }
    }

    pub(super) fn contains(&self, entity_id: &str) -> bool {
        self.records.contains_key(entity_id)
    }

    pub(super) fn has_error(&self, entity_id: &str) -> bool {
        self.contains(entity_id) && self.errors.contains(entity_id)
    }

    /// Whether `fix` applies to the component `entity_id` of the result.
    pub(super) fn check_fix(
        &self,
        target_snapshot: &ProjectSnapshot,
        sides: [&Side; 3],
        entity_id: &str,
        fix: MergeFix,
    ) -> Result<(), ProjectKernelError> {
        apply_fix(
            target_snapshot,
            sides,
            &mut self.records.clone(),
            &self.parts,
            entity_id,
            fix,
        )
    }

    /// The records of the result with the `fixes` of components that still have an error
    /// applied one after the other, and the fixes applied.
    pub(super) fn fixed(
        &self,
        target_snapshot: &ProjectSnapshot,
        sides: [&Side; 3],
        fixes: &[(String, MergeFix)],
    ) -> (Records, Vec<(String, MergeFix)>) {
        let mut records = self.records.clone();
        let mut applied = Vec::new();
        for (entity_id, fix) in fixes {
            if self.has_error(entity_id)
                && apply_fix(
                    target_snapshot,
                    sides,
                    &mut records,
                    &self.parts,
                    entity_id,
                    *fix,
                )
                .is_ok()
            {
                applied.push((entity_id.clone(), *fix));
            }
        }
        (records, applied)
    }
}

/// Applies `fix` to the component `entity_id` of `records`: „Einpassen“ and „Verschieben…“
/// through the commands of the openings on the result as a project, „Weglassen“ takes the
/// component and its subblocks away.
fn apply_fix(
    target_snapshot: &ProjectSnapshot,
    sides: [&Side; 3],
    records: &mut Records,
    parts: &[ChangedRecord],
    entity_id: &str,
    fix: MergeFix,
) -> Result<(), ProjectKernelError> {
    let snapshot =
        || target_snapshot.with_changes(&changed_records(target_snapshot, sides, records, parts));
    let changes = match fix {
        MergeFix::Fit => fit_openings(&snapshot(), &[entity_id.to_string()])?,
        MergeFix::Move { center_distance } => move_openings(
            &snapshot(),
            &[OpeningMove {
                entity_id: entity_id.to_string(),
                center_distance,
            }],
        )?,
        MergeFix::Omit => {
            for id in descendants(entity_id, records) {
                records.remove(&id);
            }
            records.remove(entity_id);
            return Ok(());
        }
    };
    for change in changes {
        let Some(text) = change.after() else {
            continue;
        };
        let Some(record) = records
            .values_mut()
            .find(|record| record.path == change.path())
        else {
            continue;
        };
        record.json = serde_json::from_str(text).map_err(|error| {
            ProjectKernelError::invalid_change(format!(
                "the repaired record of {entity_id} is no JSON: {error}"
            ))
        })?;
        record.text = Some(text.to_string());
    }
    Ok(())
}

/// The records to write against the target for the result `records`: its 3D Objects, the
/// records of the `parts` beside them (#370) and `id-counters.json` with the highest counter
/// of each prefix of the three states.
fn changed_records(
    target_snapshot: &ProjectSnapshot,
    [base, target, incoming]: [&Side; 3],
    records: &Records,
    parts: &[ChangedRecord],
) -> Vec<ChangedRecord> {
    let mut changed_records = object_records(target_snapshot, &target.records, records);
    changed_records.extend(parts.iter().cloned());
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
    changed_records
}

/// The result with the `records` of the merged 3D Objects and their `fixes`: every component
/// a side changed against the common state, the records to write against the target,
/// `id-counters.json` with the highest counter of each prefix of the three states, and the
/// kernel's check of the target with these records.
pub(super) fn result(
    target_snapshot: &ProjectSnapshot,
    sides: [&Side; 3],
    base_records: &Records,
    records: &Records,
    state: &MergeState,
    fixes: Vec<(String, MergeFix)>,
    parts: PartsResult,
) -> MergeResult {
    let changed: BTreeSet<&String> = state
        .step1
        .iter()
        .chain(&state.step2)
        .flat_map(|item| &item.members)
        .collect();
    let mut entries: Vec<MergeResultEntry> = changed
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

    entries.extend(parts.entries);
    let changed_records = changed_records(target_snapshot, sides, records, &parts.records);
    let report = validate_project(&target_snapshot.with_changes(&changed_records));
    let mut fixable: Vec<String> = report
        .diagnostics_of(ValidationSeverity::Error)
        .filter_map(|error| error.project_entity_id())
        .filter(|id| {
            records
                .get(*id)
                .is_some_and(|record| record.host().is_some())
        })
        .map(str::to_string)
        .collect();
    fixable.sort();
    fixable.dedup();
    MergeResult {
        entries,
        report,
        records: changed_records,
        fixes,
        fixable,
        files: parts.files,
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
pub(super) fn counters_text(
    target_snapshot: &ProjectSnapshot,
    counters: &BTreeMap<String, u64>,
) -> String {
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
/// the text of the merge commit. `renumbered` are the parts of the incoming branch that got
/// a new ID (#370), old and new.
pub(super) fn finish(
    target_snapshot: &ProjectSnapshot,
    info: &MergeInfo,
    renumbered: &[Renumbering],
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
        renumbered,
        answers: ProvenanceAnswers {
            step1: answers(&state.step1),
            step2: answers(&state.step2),
            fixes: result
                .fixes
                .iter()
                .map(|(entity_id, fix)| {
                    let mut json = json!({ "entityId": entity_id, "fix": fix.provenance_word() });
                    if let MergeFix::Move { center_distance } = fix {
                        json["centerDistanceAlongHost"] = json!(center_distance);
                    }
                    json
                })
                .collect(),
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
        commit_message: commit_message(info, renumbered, state),
        files: result.files.clone(),
    }
}

/// „Merge <source> in <target>“; after an empty line one line per answer that was not
/// „behalten“ or „übernehmen“, one per contradiction („- wall-001 parameters.height: wie
/// variante“), per repair of the result and per renumbering; after another the Validation
/// Warnings of the result under `Warnungen:`, as the Model Commit lists them.
fn commit_message(info: &MergeInfo, renumbered: &[Renumbering], state: &MergeState) -> String {
    let mut message = format!("Merge {} in {}\n", info.source, info.target);
    let mut listed: String = state
        .step1
        .iter()
        .chain(&state.step2)
        .flat_map(|item| match item.status {
            MergeItemStatus::Decided(answer) => item
                .commit_word(answer)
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
        .chain(state.result().into_iter().flat_map(|result| {
            result
                .fixes
                .iter()
                .map(|(entity_id, fix)| format!("- {entity_id}: {}\n", fix.commit_word()))
        }))
        .collect();
    for renumbering in renumbered {
        listed.push_str(&format!(
            "- {} aus {} heißt jetzt {}\n",
            renumbering.from(),
            renumbering.branch(),
            renumbering.to()
        ));
    }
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
    /// The new IDs of the incoming branch renumbered, with their branch.
    renumbered: &'a [Renumbering],
    answers: ProvenanceAnswers,
}

#[derive(Serialize)]
struct ProvenanceAnswers {
    step1: Vec<ProvenanceAnswer>,
    step2: Vec<ProvenanceAnswer>,
    /// The repairs of the result: `entityId` and `fix` (`fit`, `move`, `omit`), for `move`
    /// with `centerDistanceAlongHost`.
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
