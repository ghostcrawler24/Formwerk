//! The result of a merge as records to write against the target, its check by the kernel,
//! its repairs (fit, move, omit; #369), and the finish with the Provenance file and the text
//! of the merge commit; into `main` with the switch to the Main IDs (#458, ADR 0019).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Value, json};

use super::details::{Details, omit};
use super::parts::PartsResult;
use super::provenance::{IdMove, MainId, MergeLogKind, ProvenanceHead, ProvenanceStamp};
use super::three_way::same;
use super::{
    MergeAnswer, MergeFix, MergeInfo, MergeItemStatus, MergeOutcome, MergeResult, MergeResultEntry,
    MergeResultOperation, MergeState, Records, Side, kind_of,
};
use crate::component_kind::ComponentRole;
use crate::id_counters::{ID_COUNTERS_RECORD, IdAssignment};
use crate::id_rewrite::{OldId, rename_ids, renamed_id_line};
use crate::opening_fit::fit_openings;
use crate::opening_move::{OpeningMove, move_openings};
use crate::record_diff::parameter_changes;
use crate::representation::{BLOCK_RECORD, block_record_path, subblock_file_name};
use crate::validation::{RECORD_SCHEMA_VERSION, validate_project};
use crate::writing::format_project_record;
use crate::{
    ChangedRecord, IdForm, IdScheme, ProjectKernelError, ProjectSnapshot, ValidationSeverity,
    is_branch_id,
};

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
/// component and its subblocks away, a promoted detail back into its host.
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
            omit(records, entity_id);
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
    details: &Details,
    records: &Records,
    state: &MergeState,
    fixes: Vec<(String, MergeFix)>,
    parts: PartsResult,
) -> MergeResult {
    let base_records = &sides[0].records;
    let mut changed: BTreeSet<&String> = state
        .step1
        .iter()
        .chain(&state.step2)
        .flat_map(|item| &item.members)
        .collect();
    // A promotion is one entry, but it changes the file of the opening too.
    let hosts: Vec<&String> = details
        .hosts_of(&changed)
        .filter(|id| {
            let json = |records: &Records| records.get(*id).map(|record| record.json.clone());
            !same(json(base_records).as_ref(), json(records).as_ref())
        })
        .collect();
    changed.extend(hosts);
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
/// is gone deleted. A record that only differs in formatting stays. One whose topmost Block is
/// another than in the target, e.g. because one side moved the window it sits in into another
/// wall, lies in the folder of that Block, wherever its side had it (ADR 0022).
pub(super) fn object_records(
    target_snapshot: &ProjectSnapshot,
    target: &Records,
    result: &Records,
) -> Vec<ChangedRecord> {
    let result = &in_folders_of_their_blocks(target, result);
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

/// `result` with the path of each Subblock in the folder of its topmost Block, but for one that
/// lies where the target has it, below the same Block. The file name follows the role (#642):
/// one that a side took into a Block or out of one is no longer the `object.json` of its own
/// folder, or is it now, wherever the other side had it.
fn in_folders_of_their_blocks(target: &Records, result: &Records) -> Records {
    let mut placed = result.clone();
    let blocks = placed.iter_mut().filter(|(_, record)| {
        record.host().is_none()
            && record.json["role"] == ComponentRole::Block.record_text()
            && record.path.file_name() != Some(BLOCK_RECORD.as_ref())
    });
    for (id, record) in blocks {
        record.path = block_record_path(id);
    }
    let folders: BTreeMap<String, Option<PathBuf>> = placed
        .iter()
        .map(|(id, record)| (id.clone(), record.path.parent().map(Path::to_path_buf)))
        .collect();
    for (id, record) in &mut placed {
        let Some(block) = topmost_block(result, id).filter(|block| block != id) else {
            continue;
        };
        let stays = target.get(id).is_some_and(|old| old.path == record.path)
            && topmost_block(target, id) == Some(block);
        if !stays && let Some(folder) = &folders[block] {
            record.path = folder.join(subblock_file_name(id, &record.path));
        }
    }
    placed
}

/// The ID of the topmost Block above the component `id` of `records`, `id` itself without a
/// host; `None` if a host is missing or the hosts run in a circle.
fn topmost_block<'a>(records: &'a Records, id: &'a str) -> Option<&'a str> {
    let mut seen = BTreeSet::from([id]);
    let mut current = id;
    while let Some(host) = records.get(current)?.host() {
        if !seen.insert(host) {
            return None;
        }
        current = host;
    }
    Some(current)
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
/// the text of the merge commit. Into `main` (`creation_times`, by Branch ID) every entity of
/// the result with a Branch ID gets its Main ID, see [`switch_to_main_ids`]. The own Main IDs
/// of the target that `moved` up when the merge started go into the Provenance file and the
/// merge commit, as do the `new_ids` given then to old Freeforms (#553) and to a `part` that went
/// into another (#645), before the Main IDs.
pub(super) fn finish(
    target_snapshot: &ProjectSnapshot,
    info: &MergeInfo,
    state: &MergeState,
    creation_times: Option<&BTreeMap<String, i64>>,
    new_ids: &[MainId],
    moved: &[IdMove],
    stamp: ProvenanceStamp<'_>,
) -> MergeOutcome {
    let result = state
        .result()
        .expect("the caller checked that the merge is done");
    let mut records = result.records.clone();
    let mut main_ids = new_ids.to_vec();
    if let Some(creation_times) = creation_times {
        let merged = target_snapshot.with_changes(&records);
        let (arrived, changes) = switch_to_main_ids(&merged, creation_times);
        main_ids.extend(arrived);
        if !changes.is_empty() {
            records = records_between(
                target_snapshot,
                &merged.with_changes(&changes),
                &[&records, &changes],
            );
        }
    }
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
        head: ProvenanceHead::new(MergeLogKind::Merge, stamp, info),
        main_ids: &main_ids,
        moved,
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
    records.push(ChangedRecord::new(
        target_snapshot,
        stamp.record_path(),
        Some(format_project_record(&provenance)),
    ));
    records.sort_by(|left, right| left.path().cmp(right.path()));
    MergeOutcome {
        records,
        commit_message: commit_message(info, &main_ids, moved, state),
        files: result.files.clone(),
    }
}

/// The records that turn `before` into `after`, among the paths of `changes`.
pub(super) fn records_between(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    changes: &[&[ChangedRecord]],
) -> Vec<ChangedRecord> {
    let paths: BTreeSet<PathBuf> = changes
        .iter()
        .flat_map(|changes| changes.iter())
        .map(|record| record.path().to_path_buf())
        .collect();
    paths
        .into_iter()
        .filter_map(|path| {
            let text = after.record(&path).map(|record| record.text().to_string());
            let was = before.record(&path).map(|record| record.text());
            (was != text.as_deref()).then(|| ChangedRecord::new(before, path, text))
        })
        .collect()
}

/// „Merge <source> in <target>“; after an empty line one line per answer that was not
/// „behalten“ or „übernehmen“, one per contradiction („- wall-001 parameters.height: wie
/// variante“), per repair of the result and per Main ID given out („- wall~DV-7f3k9q heißt
/// jetzt wall-015“) and per own Main ID moved up („- wall-016 heißt jetzt wall-017“); after
/// another the Validation Warnings of the result under `Warnungen:`, as the Model Commit lists
/// them.
fn commit_message(
    info: &MergeInfo,
    main_ids: &[MainId],
    moved: &[IdMove],
    state: &MergeState,
) -> String {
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
    for main_id in main_ids {
        listed.push_str(&renamed_id_line(main_id.earlier_id(), main_id.main_id()));
    }
    for moved in moved {
        listed.push_str(&renamed_id_line(moved.from(), moved.to()));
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
    #[serde(flatten)]
    head: ProvenanceHead<'a>,
    /// The Branch IDs that got their Main ID, into `main`; empty into another branch.
    main_ids: &'a [MainId],
    /// The own Main IDs of the target that moved up to the next free number (Pull on `main`,
    /// #463); left out when none did.
    #[serde(skip_serializing_if = "<[IdMove]>::is_empty")]
    moved: &'a [IdMove],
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

/// The entities of the result (the target with the result's `records`) with a Branch ID,
/// each with the path of its record.
pub(super) fn branch_id_records(
    target_snapshot: &ProjectSnapshot,
    result: &MergeResult,
) -> Vec<(String, PathBuf)> {
    branch_id_entities(&target_snapshot.with_changes(&result.records))
        .into_iter()
        .map(|(id, path, _)| (id, path))
        .collect()
}

/// The entities of `snapshot` with a Branch ID: ID, path of the record and how many hosts it
/// has.
fn branch_id_entities(snapshot: &ProjectSnapshot) -> Vec<(String, PathBuf, usize)> {
    let index = snapshot.index();
    let count = index.entities().count();
    index
        .entities()
        .filter(|entry| is_branch_id(entry.id()))
        .map(|entry| {
            let mut depth = 0;
            let mut host = entry.host_reference();
            while let Some(id) = host.filter(|_| depth <= count) {
                depth += 1;
                host = index.entity(id).and_then(|host| host.host_reference());
            }
            (
                entry.id().to_string(),
                entry.record_path().to_path_buf(),
                depth,
            )
        })
        .collect()
}

/// The Main ID of every entity of `merged` with a Branch ID (ADR 0019): hosts and entities
/// without host first, then subblocks level by level, so each after its host, each by `creation_times` and then by Branch ID; the
/// numbers as a change on `main` gives them out (counters and every Main ID of `merged`).
/// With the records that rename them, keep the Branch ID as `branchId` and count them in
/// `id-counters.json`.
pub(super) fn switch_to_main_ids(
    merged: &ProjectSnapshot,
    creation_times: &BTreeMap<String, i64>,
) -> (Vec<MainId>, Vec<ChangedRecord>) {
    let mut entities = branch_id_entities(merged);
    entities.sort_by_key(|(id, _, depth)| {
        (
            *depth,
            creation_times.get(id).copied().unwrap_or(i64::MAX),
            id.clone(),
        )
    });
    let main = merged.clone().with_id_scheme(IdScheme::Main);
    let mut assignment = IdAssignment::new(&main);
    let mut renamed = BTreeMap::new();
    let mut main_ids = Vec::new();
    for (id, _, _) in entities {
        let Some(form) = IdForm::of(&id) else {
            continue;
        };
        let main_id = assignment.next_id(form.prefix());
        renamed.insert(id.clone(), main_id.clone());
        main_ids.push(MainId::new(id, main_id));
    }
    let mut changes = rename_ids(merged, &renamed, OldId::AsBranchId);
    changes.extend(assignment.changed_record());
    (main_ids, changes)
}
