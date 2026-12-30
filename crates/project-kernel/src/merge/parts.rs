//! The merge of everything in the project beside the 3D Objects (#370): the parts, each an
//! entry in the same two steps as a component, by an ID of its own.
//!
//! - **CAD Attributes** per entry of their file under `cad/` and per field; a Pen Set without
//!   its pens, and each pen as an entry `<Pen Set id>/pen-<number>` hosted by its set (the
//!   granularity of the Working Changes, #358), so a pen both branches changed is a
//!   contradiction at this pen. A new or deleted Pen Set is one entry with its pens.
//! - **Storeys** per entry of `storeys.json` and per field.
//! - The **Project Settings**, `project.json` per field, under the ID `project.json`.
//! - Each **Project Record without host** (a Comment Thread under `comments/`, #395, a View,
//!   #577, a View Override, #591) per field, an entry without host under its ID: objects go key
//!   by key, so the replies two branches added to a thread (`entries` by key) come together without a contradiction.
//! - A **View Override** goes with its component: if the result lacks the component one of the
//!   three states has, it lacks the override too, whatever the steps said ([`Parts::result`]).
//! - **Every other file** as a whole, by its path, whether it is a Project Record the merge has
//!   no rules for (an Annotation Object, an Asset, a JSON file the kernel does not know) or a
//!   file that is no Project Record at all ([`MergeSession::with_other_files`](super::MergeSession)): the side
//!   that changed it wins, two different changes are a contradiction „wie Ziel / wie
//!   hereinkommend“ of the whole file (with the empty path).
//! - The files under **`provenance/`** are united without an entry: a file only the incoming
//!   branch added comes along. Two branches never write the same one; if they did with
//!   different texts, it is a file like any other.
//! - `branch-codes.json` is united without an entry (#455): per branch name, the side that
//!   changed an entry wins, the target if both did. A branch brings its entry along into
//!   `main`, so `main` collects every code ever used.
//! - `id-counters.json` follows the 3D Objects; `AGENTS.md` and `schema/` stay as the target
//!   has them.
//!
//! A new CAD Attribute, Storey or Project Record without host both branches gave the same ID
//! with different contents stops the merge at the start, like a component (ADR 0019); any
//! other part both branches created (a pen, a file) is merged per field like a changed one.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::items::{self, RawItem};
use super::three_way::{merge, same};
use super::{
    MergeItemKind, MergeResultEntry, MergeResultOperation, MergeState, Record, Records, kind_of,
};
use crate::branch_codes::{BRANCH_CODES_RECORD, merged_branch_codes};
use crate::cad_attributes::{CadAttributeKind, cad_record_text};
use crate::record_diff::parameter_changes;
use crate::record_folder::RECORD_FOLDERS;
use crate::representation::{
    EntityKind, STOREYS_RECORD, is_view_override_record_path, is_view_record_path, string_field,
};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::view_override::target_of;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot};

/// What an entry of a merge is when it is no 3D Object, see [`MergeSession::part`](super::MergeSession::part).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MergePart {
    /// A Storey of `storeys.json`.
    Storey,
    /// An entry of a CAD Attribute file under `cad/` with its name; a pen of a Pen Set with
    /// the name of its set and its number.
    CadAttribute {
        kind: CadAttributeKind,
        name: String,
        pen: Option<u32>,
    },
    /// The Project Settings in `project.json`.
    ProjectSettings,
    /// A Project Record without host by its ID, e.g. a Comment Thread (#395), with the kind
    /// of its entity.
    RecordWithoutHost { kind: EntityKind },
    /// A Saved View (#578), a Project Record without host with its name.
    SavedView { name: String },
    /// A View Override (#591), a Project Record without host with the ID of its component;
    /// empty if it names none.
    ViewOverride { entity_id: String },
    /// A file merged as a whole, by its path.
    File,
}

/// The files of a project state that are no Project Records, by their path relative to the
/// project folder (joined with `/`), with their bytes.
pub type OtherFiles = BTreeMap<PathBuf, Vec<u8>>;

/// ID and path of the Project Settings.
const PROJECT_SETTINGS: &str = "project.json";
/// Folder of the Provenance files, united by the merge.
const PROVENANCE_FOLDER: &str = "provenance";
/// The field of `storeys.json` with the Storeys, and of a CAD Attribute file with its entries.
const STOREYS: &str = "storeys";
const ENTRIES: &str = "entries";
const PENS: &str = "pens";

/// The parts of the three states of a merge.
#[derive(Debug, Clone, Default)]
pub(super) struct Parts {
    pub(super) base: Records,
    pub(super) target: Records,
    pub(super) incoming: Records,
    /// The files that are no Project Records, of the common state, the target and the incoming
    /// branch.
    files: [OtherFiles; 3],
    /// The Provenance files only the incoming branch added, with their text.
    provenance: Vec<(PathBuf, String)>,
    /// `branch-codes.json` as the merge writes it, if that differs from the target's.
    branch_codes: Option<String>,
    /// The kind of each Project Record without host of the three states by its ID.
    records_without_host: BTreeMap<String, EntityKind>,
}

/// What the result makes of the parts: its entries against the common state and what to
/// write against the target.
pub(super) struct PartsResult {
    pub(super) entries: Vec<MergeResultEntry>,
    pub(super) records: Vec<ChangedRecord>,
    pub(super) files: Vec<ChangedFile>,
}

/// A file that is no Project Record which finishing a merge writes (`after`) or deletes
/// (`None`), with its bytes before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ChangedFile {
    path: PathBuf,
    before: Option<Vec<u8>>,
    after: Option<Vec<u8>>,
}

impl Parts {
    /// The parts of `base`, `target` and `incoming` (the snapshots).
    pub(super) fn of([base, target, incoming]: [&ProjectSnapshot; 3]) -> Self {
        let mut records_without_host = BTreeMap::new();
        let base_parts = parts_of(base, &mut records_without_host);
        let mut target_parts = parts_of(target, &mut records_without_host);
        let mut incoming_parts = parts_of(incoming, &mut records_without_host);

        let mut provenance = Vec::new();
        for record in incoming.records() {
            let path = record.relative_path();
            if !path.starts_with(PROVENANCE_FOLDER) || base.record(path).is_some() {
                continue;
            }
            match target.record(path) {
                None => provenance.push((path.to_path_buf(), record.text().to_string())),
                Some(other) if other.text() != record.text() => {
                    for (parts, text) in [
                        (&mut target_parts, other.text()),
                        (&mut incoming_parts, record.text()),
                    ] {
                        parts.insert(path_id(path), file_record(path, text));
                    }
                }
                Some(_) => {}
            }
        }

        Self {
            base: with_pens(base_parts),
            target: with_pens(target_parts),
            incoming: with_pens(incoming_parts),
            files: Default::default(),
            provenance,
            branch_codes: merged_branch_codes([base, target, incoming]),
            records_without_host,
        }
    }

    /// Adds the files that are no Project Records of the three states, each a part by its
    /// path.
    pub(super) fn add_files(&mut self, files: [OtherFiles; 3]) {
        for (parts, files) in [&mut self.base, &mut self.target, &mut self.incoming]
            .into_iter()
            .zip(&files)
        {
            for (path, bytes) in files {
                parts.insert(
                    path_id(path),
                    Record {
                        path: path.clone(),
                        json: file_value(bytes),
                        text: None,
                    },
                );
            }
        }
        self.files = files;
    }

    /// Whether `id` is a part of one of the states.
    pub(super) fn has(&self, id: &str) -> bool {
        [&self.base, &self.target, &self.incoming]
            .into_iter()
            .any(|parts| parts.contains_key(id))
    }

    /// What the part `id` is, from the target, else the incoming branch, else the common
    /// state.
    pub(super) fn part(&self, id: &str) -> Option<MergePart> {
        let states = [&self.target, &self.incoming, &self.base];
        if let Some(kind) = self.records_without_host.get(id) {
            let record = states.into_iter().find_map(|parts| parts.get(id));
            return Some(match (kind, record) {
                (EntityKind::SavedView, Some(record)) => MergePart::SavedView {
                    name: string_field(&record.json, "name").unwrap_or("").to_string(),
                },
                (EntityKind::ViewOverride, Some(record)) => MergePart::ViewOverride {
                    entity_id: target_of(&record.json).unwrap_or("").to_string(),
                },
                _ => MergePart::RecordWithoutHost { kind: *kind },
            });
        }
        states
            .into_iter()
            .find_map(|parts| Some(part_of(id, parts.get(id)?, parts)))
    }

    /// The entries of step 2 of the parts, measured against `target`, the parts of the target
    /// after step 1.
    pub(super) fn incoming_items(&self, target: &Records) -> Vec<RawItem> {
        let mut rows = items::incoming_items(&self.base, target, &self.incoming);
        for raw in &mut rows {
            let item = raw.item_mut();
            // Created on both sides: merged per field, a contradiction where they differ.
            if item.kind == MergeItemKind::Created
                && let Some(other) = target.get(&item.entity_id)
            {
                item.kind = MergeItemKind::Updated;
                item.conflicts.clear();
                merge(
                    None,
                    Some(&other.json),
                    Some(&self.incoming[&item.entity_id].json),
                    &mut item.conflicts,
                );
            }
        }
        tidy(rows, [&self.base, &self.incoming])
    }

    /// The parts of the result against the common state, and what to write against the
    /// target: each file whose parts changed, the Provenance files only the incoming branch
    /// added. `result` has the parts by the steps; the View Overrides of a component that
    /// `is_gone` from the result go with it (#591).
    pub(super) fn result(
        &self,
        target_snapshot: &ProjectSnapshot,
        result: &Records,
        state: &MergeState,
        is_gone: impl Fn(&str) -> bool,
    ) -> PartsResult {
        let overrides_gone: BTreeSet<&String> = result
            .iter()
            .filter(|(id, _)| self.records_without_host.get(*id) == Some(&EntityKind::ViewOverride))
            .filter(|(_, record)| target_of(&record.json).is_some_and(&is_gone))
            .map(|(id, _)| id)
            .collect();
        let mut result = result.clone();
        result.retain(|id, _| !overrides_gone.contains(id));
        let result = &result;

        let mut operations = BTreeMap::new();
        for id in state
            .step1
            .iter()
            .chain(&state.step2)
            .flat_map(|item| &item.members)
            .chain(overrides_gone.iter().copied())
            .filter(|id| self.has(id))
        {
            let operation = match (self.base.get(id), result.get(id)) {
                (None, None) => continue,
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
            operations.insert(id.clone(), operation);
        }
        let whole = |id: &str| {
            operations.get(id).is_some_and(|(operation, _, _)| {
                matches!(
                    operation,
                    MergeResultOperation::Created | MergeResultOperation::Deleted
                )
            })
        };
        let entries = operations
            .iter()
            // A pen of a new or deleted Pen Set stands in the entry of its set.
            .filter(|(_, (_, _, record))| !record.host().is_some_and(whole))
            .map(
                |(id, (operation, parameter_changes, record))| MergeResultEntry {
                    entity_id: id.clone(),
                    component_kind: kind_of(record),
                    operation: *operation,
                    parameter_changes: whole_file_kept(parameter_changes),
                },
            )
            .collect();

        let changed_paths: BTreeSet<&PathBuf> = self
            .target
            .keys()
            .chain(result.keys())
            .filter_map(|id| match (self.target.get(id), result.get(id)) {
                (Some(old), Some(now)) if same(Some(&old.json), Some(&now.json)) => None,
                (old, now) => Some(&now.or(old)?.path),
            })
            .collect();
        let mut records = Vec::new();
        let mut files = Vec::new();
        for path in changed_paths {
            if let Some(field) = entries_field(path) {
                let before = target_snapshot
                    .record(path)
                    .and_then(|record| record.json())
                    .filter(|json| json.is_object());
                let after = rebuilt(before, path, field, result);
                if before.is_some_and(|before| same(Some(before), Some(&after))) {
                    continue;
                }
                let text = match cad_kind(path) {
                    Some(kind) => cad_record_text(kind, &after),
                    None => format_project_record(&after),
                };
                records.push(ChangedRecord::new(
                    target_snapshot,
                    path.clone(),
                    Some(text),
                ));
                continue;
            }
            // A file is a part by its path, a record without host by its ID.
            let id = path_id(path);
            let record = result.values().find(|record| record.path == *path);
            if self.files.iter().any(|files| files.contains_key(path)) {
                files.push(ChangedFile {
                    path: path.clone(),
                    before: self.files[1].get(path).cloned(),
                    after: record.and_then(|record| self.bytes(&id, record)),
                });
            } else {
                records.push(ChangedRecord::new(
                    target_snapshot,
                    path.clone(),
                    record.map(|record| {
                        record
                            .text
                            .clone()
                            .unwrap_or_else(|| format_project_record(&record.json))
                    }),
                ));
            }
        }
        for (path, text) in &self.provenance {
            records.push(ChangedRecord::new(
                target_snapshot,
                path.clone(),
                Some(text.clone()),
            ));
        }
        if let Some(text) = &self.branch_codes {
            records.push(ChangedRecord::new(
                target_snapshot,
                BRANCH_CODES_RECORD,
                Some(text.clone()),
            ));
        }
        PartsResult {
            entries,
            records,
            files,
        }
    }

    /// The bytes of the file `id` as `record`, the result, has it: of the side it comes from.
    fn bytes(&self, id: &str, record: &Record) -> Option<Vec<u8>> {
        [(&self.target, 1), (&self.incoming, 2), (&self.base, 0)]
            .into_iter()
            .find(|(parts, _)| {
                parts
                    .get(id)
                    .is_some_and(|other| same(Some(&other.json), Some(&record.json)))
            })
            .and_then(|(_, side)| self.files[side].get(&record.path).cloned())
    }
}

/// The entries of the parts the side `side` changed since the common state `base`, as
/// [`items::side_items`] gives them, tidied.
pub(super) fn side_items(base: &Records, side: &Records) -> Vec<RawItem> {
    tidy(items::side_items(base, side), [base, side])
}

/// The entries of the parts tidied: the pens of a new or deleted Pen Set go with the entry of
/// their set, a whole file lists no parameter, and the Project Settings come first, then the
/// Storeys, the CAD Attributes, the Project Records without host and the files (in `sides`).
fn tidy(mut rows: Vec<RawItem>, sides: [&Records; 2]) -> Vec<RawItem> {
    let whole_sets: Vec<(String, MergeItemKind)> = rows
        .iter()
        .map(|raw| raw.item())
        .filter(|item| item.kind != MergeItemKind::Updated)
        .map(|item| (item.entity_id.clone(), item.kind))
        .collect();
    let mut pens_of_new_sets: BTreeMap<String, Vec<String>> = BTreeMap::new();
    rows.retain(|raw| {
        let item = raw.item();
        match &item.host_id {
            Some(set)
                if item.kind == MergeItemKind::Created
                    && whole_sets.contains(&(set.clone(), MergeItemKind::Created)) =>
            {
                pens_of_new_sets
                    .entry(set.clone())
                    .or_default()
                    .push(item.entity_id.clone());
                false
            }
            _ => true,
        }
    });
    for raw in &mut rows {
        let item = raw.item_mut();
        if let Some(pens) = pens_of_new_sets.remove(&item.entity_id) {
            item.members.extend(pens);
        }
        if item.kind == MergeItemKind::Deleted {
            item.shown.truncate(1);
        }
        item.parameter_changes = whole_file_kept(&item.parameter_changes);
    }
    let rank = |id: &str| {
        let path = sides
            .iter()
            .find_map(|parts| parts.get(id))
            .map(|record| record.path.as_path());
        match path {
            _ if id == PROJECT_SETTINGS => 0,
            Some(path) if path == Path::new(STOREYS_RECORD) => 1,
            Some(path) if cad_kind(path).is_some() => 2,
            Some(path) if is_record_without_host(path) => 3,
            _ => 4,
        }
    };
    rows.sort_by(|left, right| {
        rank(&left.item().entity_id)
            .cmp(&rank(&right.item().entity_id))
            .then_with(|| left.depth().cmp(&right.depth()))
            .then_with(|| left.item().entity_id.cmp(&right.item().entity_id))
    });
    rows
}

/// The changed parameters without the change of a whole file, which has the empty path.
fn whole_file_kept(
    changes: &[crate::record_diff::ParameterChange],
) -> Vec<crate::record_diff::ParameterChange> {
    changes
        .iter()
        .filter(|change| !change.path().is_empty())
        .cloned()
        .collect()
}

/// The parts of `snapshot` by ID, a Pen Set still with its pens; the kind of each Project
/// Record without host goes into `records_without_host`.
fn parts_of(
    snapshot: &ProjectSnapshot,
    records_without_host: &mut BTreeMap<String, EntityKind>,
) -> Records {
    let mut parts = Records::new();
    if let Some(record) = snapshot.record(PROJECT_SETTINGS)
        && let Some(json) = record.json()
    {
        parts.insert(
            PROJECT_SETTINGS.to_string(),
            Record {
                path: PathBuf::from(PROJECT_SETTINGS),
                json: json.clone(),
                text: Some(record.text().to_string()),
            },
        );
    }
    let storeys = snapshot
        .record(STOREYS_RECORD)
        .and_then(|record| record.json())
        .and_then(|json| json.get(STOREYS))
        .and_then(Value::as_array);
    for storey in storeys.into_iter().flatten() {
        if let Some(id) = string_field(storey, "id") {
            parts.entry(id.to_string()).or_insert_with(|| Record {
                path: PathBuf::from(STOREYS_RECORD),
                json: storey.clone(),
                text: None,
            });
        }
    }
    for attribute in snapshot.cad_attributes() {
        parts
            .entry(attribute.id().to_string())
            .or_insert_with(|| Record {
                path: attribute.record_path().to_path_buf(),
                json: attribute.json().clone(),
                text: None,
            });
    }
    // A record without host the kernel does not index by its ID (no valid JSON, a
    // duplicate) stays a file.
    let mut without_host = BTreeSet::new();
    for record in snapshot.records() {
        let path = record.relative_path();
        let Some(json) = record.json().filter(|_| is_record_without_host(path)) else {
            continue;
        };
        let Some(entry) = string_field(json, "id")
            .and_then(|id| snapshot.index().entity(id))
            .filter(|entry| entry.record_path() == path)
        else {
            continue;
        };
        records_without_host.insert(entry.id().to_string(), entry.kind());
        without_host.insert(path);
        parts.insert(
            entry.id().to_string(),
            Record {
                path: path.to_path_buf(),
                json: json.clone(),
                text: Some(record.text().to_string()),
            },
        );
    }
    for record in snapshot.records() {
        let path = record.relative_path();
        let known = without_host.contains(path)
            || path == Path::new(PROJECT_SETTINGS)
            || path == Path::new(STOREYS_RECORD)
            || path == Path::new(crate::id_counters::ID_COUNTERS_RECORD)
            || path == Path::new(BRANCH_CODES_RECORD)
            || path.starts_with("objects")
            || path.starts_with(PROVENANCE_FOLDER)
            || cad_kind(path).is_some();
        if !known {
            parts.insert(path_id(path), file_record(path, record.text()));
        }
    }
    parts
}

/// A file of the text `text` as a part.
fn file_record(path: &Path, text: &str) -> Record {
    Record {
        path: path.to_path_buf(),
        json: Value::from(text),
        text: Some(text.to_string()),
    }
}

/// The value a file that is no Project Record compares by: its text, or for one that is no
/// UTF-8 its length and a hash of its bytes.
fn file_value(bytes: &[u8]) -> Value {
    match std::str::from_utf8(bytes) {
        Ok(text) => Value::from(text),
        Err(_) => {
            // FNV-1a, enough to tell two versions of a file apart.
            let hash = bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
                (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
            });
            Value::from(format!("{} Bytes ({hash:016x})", bytes.len()))
        }
    }
}

/// The ID of a file part: its path, joined with `/`.
fn path_id(path: &Path) -> String {
    path.components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The kind of the CAD Attribute file at `path`.
fn cad_kind(path: &Path) -> Option<CadAttributeKind> {
    CadAttributeKind::ALL
        .into_iter()
        .find(|kind| path == Path::new(kind.record_path()))
}

/// Whether at `path` lies a Project Record without host: a Comment Thread, a Note, a Saved
/// View, a View or a View Override.
fn is_record_without_host(path: &Path) -> bool {
    RECORD_FOLDERS.iter().any(|folder| folder.holds(path))
        || is_view_record_path(path)
        || is_view_override_record_path(path)
}

/// The field with the entries of the file at `path`, if it holds parts by ID.
fn entries_field(path: &Path) -> Option<&'static str> {
    if path == Path::new(STOREYS_RECORD) {
        Some(STOREYS)
    } else {
        cad_kind(path).map(|_| ENTRIES)
    }
}

/// What the part `id` of `parts` is.
fn part_of(id: &str, record: &Record, parts: &Records) -> MergePart {
    if id == PROJECT_SETTINGS {
        return MergePart::ProjectSettings;
    }
    if record.path == Path::new(STOREYS_RECORD) {
        return MergePart::Storey;
    }
    let Some(kind) = cad_kind(&record.path) else {
        return MergePart::File;
    };
    let (entry, pen) = match record.host() {
        Some(set) => (
            parts.get(set).unwrap_or(record),
            record
                .json
                .get("number")
                .and_then(Value::as_u64)
                .and_then(|number| u32::try_from(number).ok()),
        ),
        None => (record, None),
    };
    MergePart::CadAttribute {
        kind,
        name: string_field(&entry.json, "name").unwrap_or("").to_string(),
        pen,
    }
}

/// `parts` with each Pen Set split: the set keeps `pens` with `null` in its place, and each
/// pen with a number is a part `<set>/pen-<number>` hosted by the set.
fn with_pens(parts: Records) -> Records {
    let mut split = Records::new();
    for (id, mut record) in parts {
        if cad_kind(&record.path) == Some(CadAttributeKind::PenSet)
            && let Some(pens) = record.json.get_mut(PENS).map(Value::take)
        {
            for pen in pens.as_array().into_iter().flatten() {
                let Some(number) = pen.get("number").and_then(Value::as_u64) else {
                    continue;
                };
                let mut json = pen.clone();
                if let Some(fields) = json.as_object_mut() {
                    fields.insert("references".to_string(), json!({ "hostRef": id }));
                }
                split.insert(
                    format!("{id}/pen-{number}"),
                    Record {
                        path: record.path.clone(),
                        json,
                        text: None,
                    },
                );
            }
        }
        split.insert(id, record);
    }
    split
}

/// The content of the file at `path` with the parts of `result` in its `field`: the entries
/// of the target's file `before` in their order, those without an ID as they are, then the
/// new ones; a Pen Set with its pens by number.
fn rebuilt(before: Option<&Value>, path: &Path, field: &str, result: &Records) -> Value {
    let mut file = before.cloned().unwrap_or_else(|| match field {
        STOREYS => {
            json!({ "recordSchemaVersion": RECORD_SCHEMA_VERSION, "type": "storeyCollection" })
        }
        _ => json!({ "recordSchemaVersion": RECORD_SCHEMA_VERSION }),
    });
    let entry = |id: &str, record: &Record| {
        let mut json = record.json.clone();
        if let Some(fields) = json.as_object_mut()
            && fields.contains_key(PENS)
        {
            let mut pens: Vec<&Record> = result
                .values()
                .filter(|pen| pen.path == path && pen.host() == Some(id))
                .collect();
            pens.sort_by_key(|pen| pen.json.get("number").and_then(Value::as_u64));
            let pens = pens
                .into_iter()
                .map(|pen| {
                    let mut pen = pen.json.clone();
                    if let Some(fields) = pen.as_object_mut() {
                        fields.remove("references");
                    }
                    pen
                })
                .collect();
            fields.insert(PENS.to_string(), Value::Array(pens));
        }
        json
    };
    let mut seen = BTreeSet::new();
    let mut entries = Vec::new();
    for old in file
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        match string_field(old, "id") {
            Some(id) => {
                if let Some(record) = result.get(id).filter(|record| record.path == path) {
                    entries.push(entry(id, record));
                    seen.insert(id.to_string());
                }
            }
            None => entries.push(old.clone()),
        }
    }
    for (id, record) in result {
        if record.path == path && record.host().is_none() && !seen.contains(id) {
            entries.push(entry(id, record));
        }
    }
    if let Some(fields) = file.as_object_mut() {
        fields.insert(field.to_string(), Value::Array(entries));
    }
    file
}

/// Whether the part `record` is an entity by its ID: an entry of `storeys.json` or of a CAD
/// Attribute file (no pen), or a Project Record without host.
pub(super) fn has_entity_id(record: &Record) -> bool {
    record.host().is_none()
        && (entries_field(&record.path).is_some() || is_record_without_host(&record.path))
}

/// Writes `files` below the project folder `root`, each with its bytes after (`reverse`:
/// before), or deletes it; if one fails, those written give their bytes back.
pub(super) fn write_files(
    root: &Path,
    files: &[ChangedFile],
    reverse: bool,
) -> Result<(), ProjectKernelError> {
    let write = |file: &ChangedFile, bytes: Option<&Vec<u8>>| -> io::Result<()> {
        let target = root.join(&file.path);
        match bytes {
            Some(bytes) => {
                if let Some(folder) = target.parent() {
                    fs::create_dir_all(folder)?;
                }
                fs::write(&target, bytes)
            }
            None => match fs::remove_file(&target) {
                Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
                _ => Ok(()),
            },
        }
    };
    fn sides(file: &ChangedFile, reverse: bool) -> (Option<&Vec<u8>>, Option<&Vec<u8>>) {
        if reverse {
            (file.before.as_ref(), file.after.as_ref())
        } else {
            (file.after.as_ref(), file.before.as_ref())
        }
    }
    for (index, file) in files.iter().enumerate() {
        if let Err(source) = write(file, sides(file, reverse).0) {
            for done in &files[..index] {
                let _ = write(done, sides(done, reverse).1);
            }
            return Err(ProjectKernelError::WritePath {
                path: root.join(&file.path),
                source,
            });
        }
    }
    Ok(())
}
