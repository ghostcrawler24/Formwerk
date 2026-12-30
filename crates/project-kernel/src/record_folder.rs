//! Project Records without host (#383): Project Entities that are no 3D Object and stand in
//! no other record, one file per entity in a folder of their own, `<folder>/<id>.json`, with
//! an ID prefix and a counter in `id-counters.json` of their own, e.g. the Comment Threads
//! under `comments/`. They are loaded, checked and written like every Project Record, so
//! they get Undo, the Working Changes and the merge without a way of their own; the merge
//! takes a record of each kind in [`RECORD_FOLDERS`] per field as an entry without host (#395).
//!
//! A kind of them is one [`RecordFolder`]: where its files lie, the `type` and the prefix of
//! its records, the checks every such record gets ([`RecordFolder::validate`]), how a new one
//! is written ([`RecordFolder::create`]) and an existing one found
//! ([`RecordFolder::existing`]). What a record holds beyond that is up to its own module, e.g.
//! `comment_thread.rs`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::id_counters::IdAssignment;
use crate::id_scheme::has_id_prefix;
use crate::representation::string_field;
use crate::validation::{RECORD_SCHEMA_VERSION, ValidationDiagnostic, require_schema_version};
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectRecord, ProjectSnapshot};

/// A kind of Project Record without host, see the module.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RecordFolder {
    /// The folder below the project folder, e.g. `comments`.
    pub(crate) folder: &'static str,
    /// `type` of its records, e.g. `commentThread`.
    pub(crate) record_type: &'static str,
    /// The prefix of its IDs and the key of its counter in `id-counters.json`, e.g.
    /// `comment` for `comment-001`.
    pub(crate) prefix: &'static str,
    /// What messages call one of them, e.g. „Comment Thread“.
    pub(crate) label: &'static str,
}

/// The Comment Threads (#383), `comments/comment-001.json`.
pub(crate) const COMMENT_THREADS: RecordFolder = RecordFolder {
    folder: "comments",
    record_type: "commentThread",
    prefix: "comment",
    label: "Comment Thread",
};

/// The Notes (#384), `notes/note-001.json`.
pub(crate) const NOTES: RecordFolder = RecordFolder {
    folder: "notes",
    record_type: "note",
    prefix: "note",
    label: "Note",
};

/// The Saved Views (#578), `saved-views/saved-view-001.json`.
pub(crate) const SAVED_VIEWS: RecordFolder = RecordFolder {
    folder: "saved-views",
    record_type: "savedView",
    prefix: "saved-view",
    label: "Saved View",
};

impl RecordFolder {
    /// Path of the record of `id`, relative to the project folder: `<folder>/<id>.json`.
    pub(crate) fn record_path(&self, id: &str) -> PathBuf {
        PathBuf::from(format!("{}/{id}.json", self.folder))
    }

    /// Whether `path` (relative to the project folder) is a record of this kind: a JSON
    /// file directly in its folder.
    pub(crate) fn holds(&self, path: &Path) -> bool {
        path.starts_with(self.folder)
            && path.components().count() == 2
            && path.extension().and_then(|extension| extension.to_str()) == Some("json")
    }

    /// A new record of this kind in `snapshot`: the next ID of its counter, the record with
    /// `id`, `recordSchemaVersion` and `type` and then the fields of `fields` (a JSON object)
    /// in their order, and `id-counters.json` with the counter. Returns the new ID and both
    /// records.
    pub(crate) fn create(
        self,
        snapshot: &ProjectSnapshot,
        fields: Value,
    ) -> (String, Vec<ChangedRecord>) {
        let mut ids = IdAssignment::new(snapshot);
        let id = ids.next_id(self.prefix);
        let mut record = json!({
            "id": id,
            "recordSchemaVersion": RECORD_SCHEMA_VERSION,
            "type": self.record_type,
        });
        if let (Some(record), Value::Object(fields)) = (record.as_object_mut(), fields) {
            record.extend(fields);
        }
        let mut records = vec![ChangedRecord::new(
            snapshot,
            self.record_path(&id),
            Some(format_project_record(&record)),
        )];
        records.extend(ids.changed_record());
        (id, records)
    }

    /// The record of `id` of this kind in `snapshot`: its path and its JSON to change; `None`
    /// if there is none, or its file is no valid JSON.
    pub(crate) fn existing(self, snapshot: &ProjectSnapshot, id: &str) -> Option<(PathBuf, Value)> {
        let path = self.record_path(id);
        let json = snapshot.record(&path)?.json()?.clone();
        Some((path, json))
    }

    /// Its records in `records`, with their JSON; a file that is no valid JSON is left out
    /// (validation reports it).
    pub(crate) fn records<'r>(
        self,
        records: &'r [ProjectRecord],
    ) -> impl Iterator<Item = (&'r ProjectRecord, &'r Value)> + 'r {
        records
            .iter()
            .filter(move |record| self.holds(record.relative_path()))
            .filter_map(|record| Some((record, record.json()?)))
    }

    /// The checks of every record of this kind in `snapshot`, with the JSON of each for the
    /// checks of its own module: `recordSchemaVersion` 1, its `type`, an `id` with the
    /// prefix of the kind that is the name of its file.
    pub(crate) fn validate<'s>(
        self,
        snapshot: &'s ProjectSnapshot,
        diagnostics: &mut Vec<ValidationDiagnostic>,
    ) -> Vec<(&'s ProjectRecord, &'s Value)> {
        let records = self.records(snapshot.records()).collect::<Vec<_>>();
        for (record, json) in &records {
            let error = |message: String| {
                ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
            };
            require_schema_version(record, json, diagnostics);
            if string_field(json, "type") != Some(self.record_type) {
                diagnostics.push(error(format!(
                    "{} records must identify their type as {}",
                    self.label, self.record_type
                )));
            }
            let Some(id) = string_field(json, "id") else {
                diagnostics.push(error(format!("{} record must have an id", self.label)));
                continue;
            };
            if record
                .relative_path()
                .file_stem()
                .and_then(|stem| stem.to_str())
                != Some(id)
            {
                diagnostics.push(error(format!(
                    "{} id {id} must match its stable record filename",
                    self.label
                )));
            }
            if !has_id_prefix(id, self.prefix) {
                diagnostics.push(
                    error(format!(
                        "{} id {id} must begin with {}-",
                        self.label, self.prefix
                    ))
                    .with_code("idPrefixMismatch"),
                );
            }
        }
        records
    }
}

/// Every kind of Project Record without host, e.g. for the merge, which takes each record of
/// them as an entry without host by its ID (#395).
pub(crate) const RECORD_FOLDERS: [RecordFolder; 3] = [COMMENT_THREADS, NOTES, SAVED_VIEWS];
