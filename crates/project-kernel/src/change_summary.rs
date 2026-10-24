//! Change Summary projection for two loaded project snapshots.
//!
//! Compatibility invariants:
//! - only indexed Project Entities are summarized; Project metadata and records without a
//!   Project Entity projection remain excluded;
//! - Storeys compare their first projected value, while other entities compare their indexed
//!   Project Record's exact text, preserving the established formatting-only behavior;
//! - index lookup winner rules are inherited unchanged from representation, including duplicate
//!   IDs, record moves, and kind changes;
//! - created and updated entries use after-snapshot diagnostics, while deleted entries use
//!   before-snapshot diagnostics, attributed by Project Record path;
//! - wording and ordering are compatibility policies because callers render them directly.

use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::representation::{EntityKind, ProjectIndexEntry, ProjectRecord, ProjectSnapshot};
use crate::validation::{
    ValidationDiagnostic, ValidationReport, ValidationSeverity, ValidationStatus, validate_project,
};

pub fn summarize_project_change(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
) -> ChangeSummary {
    change_summary(before, after, &validate_project(after))
}

/// [`summarize_project_change`] with the validation `after_report` of `after` already at
/// hand, as „Änderung anwenden“ has it; `before` is validated only for a deleted entry.
pub(crate) fn change_summary(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    after_report: &ValidationReport,
) -> ChangeSummary {
    let before_report = OnceCell::new();
    let mut entity_ids = BTreeSet::new();

    for entry in before
        .index()
        .entities()
        .filter(|entry| is_reported_change_entity(entry))
    {
        entity_ids.insert(entry.id().to_string());
    }
    for entry in after
        .index()
        .entities()
        .filter(|entry| is_reported_change_entity(entry))
    {
        entity_ids.insert(entry.id().to_string());
    }

    let mut entries = Vec::new();
    for entity_id in entity_ids {
        let before_entry = before.index().entity(&entity_id);
        let after_entry = after.index().entity(&entity_id);
        let Some(operation) = change_operation(before, after, before_entry, after_entry) else {
            continue;
        };
        let entry = after_entry
            .or(before_entry)
            .expect("change operation has entry");
        let diagnostics = match operation {
            ChangeOperation::Created | ChangeOperation::Updated => {
                diagnostics_for_entry(after_report, entry)
            }
            ChangeOperation::Deleted => diagnostics_for_entry(
                before_report.get_or_init(|| validate_project(before)),
                entry,
            ),
        };

        entries.push(ChangeEntry {
            entity_id,
            entity_kind: entry.kind(),
            operation,
            summary: change_entry_summary(operation, entry),
            validation_status: validation_status_for_diagnostics(&diagnostics),
            warning_references: warning_references_for_diagnostics(&diagnostics),
            record_paths: ChangeRecordPaths {
                before: before_entry.map(|entry| entry.record_path().to_path_buf()),
                after: after_entry.map(|entry| entry.record_path().to_path_buf()),
            },
        });
    }

    entries.sort_by(|left, right| {
        change_operation_rank(left.operation)
            .cmp(&change_operation_rank(right.operation))
            .then_with(|| left.primary_record_path().cmp(right.primary_record_path()))
            .then_with(|| left.entity_id.cmp(&right.entity_id))
    });

    ChangeSummary { entries }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeSummary {
    entries: Vec<ChangeEntry>,
}

impl ChangeSummary {
    pub fn entries(&self) -> &[ChangeEntry] {
        &self.entries
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn into_entries(self) -> Vec<ChangeEntry> {
        self.entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeEntry {
    entity_id: String,
    entity_kind: EntityKind,
    operation: ChangeOperation,
    summary: String,
    validation_status: ValidationStatus,
    warning_references: Vec<WarningReference>,
    record_paths: ChangeRecordPaths,
}

impl ChangeEntry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn entity_kind(&self) -> EntityKind {
        self.entity_kind
    }

    pub fn operation(&self) -> ChangeOperation {
        self.operation
    }

    pub fn summary(&self) -> &str {
        &self.summary
    }

    pub fn validation_status(&self) -> ValidationStatus {
        self.validation_status
    }

    pub fn warning_references(&self) -> &[WarningReference] {
        &self.warning_references
    }

    pub fn record_paths(&self) -> &ChangeRecordPaths {
        &self.record_paths
    }

    fn primary_record_path(&self) -> &Path {
        self.record_paths
            .after
            .as_deref()
            .or(self.record_paths.before.as_deref())
            .unwrap_or_else(|| Path::new(""))
    }
}

/// What a change does to a Project Entity; in a file (the Provenance Log of the AI, #227)
/// `created`, `updated` or `deleted`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ChangeOperation {
    Created,
    Updated,
    Deleted,
}

impl ChangeOperation {
    pub fn label(self) -> &'static str {
        match self {
            ChangeOperation::Created => "created",
            ChangeOperation::Updated => "updated",
            ChangeOperation::Deleted => "deleted",
        }
    }

    fn past_tense_label(self) -> &'static str {
        match self {
            ChangeOperation::Created => "Created",
            ChangeOperation::Updated => "Updated",
            ChangeOperation::Deleted => "Deleted",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeRecordPaths {
    before: Option<PathBuf>,
    after: Option<PathBuf>,
}

impl ChangeRecordPaths {
    pub fn before(&self) -> Option<&Path> {
        self.before.as_deref()
    }

    pub fn after(&self) -> Option<&Path> {
        self.after.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarningReference {
    record_path: PathBuf,
    message: String,
}

impl WarningReference {
    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

fn is_reported_change_entity(entry: &ProjectIndexEntry) -> bool {
    entry.kind() != EntityKind::Project
}

fn change_operation(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    before_entry: Option<&ProjectIndexEntry>,
    after_entry: Option<&ProjectIndexEntry>,
) -> Option<ChangeOperation> {
    match (before_entry, after_entry) {
        (None, Some(_)) => Some(ChangeOperation::Created),
        (Some(_), None) => Some(ChangeOperation::Deleted),
        (Some(before_entry), Some(after_entry)) => {
            if project_entity_changed(before, after, before_entry, after_entry) {
                Some(ChangeOperation::Updated)
            } else {
                None
            }
        }
        (None, None) => None,
    }
}

fn project_entity_changed(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    before_entry: &ProjectIndexEntry,
    after_entry: &ProjectIndexEntry,
) -> bool {
    if before_entry.kind() != after_entry.kind()
        || before_entry.record_path() != after_entry.record_path()
    {
        return true;
    }

    let before_text = project_entity_fingerprint(before, before_entry);
    let after_text = project_entity_fingerprint(after, after_entry);

    before_text != after_text
}

fn project_entity_fingerprint(
    snapshot: &ProjectSnapshot,
    entry: &ProjectIndexEntry,
) -> Option<String> {
    match entry.kind() {
        EntityKind::Storey => snapshot
            .first_storey(entry.id())
            .map(|storey| format!("{storey:?}")),
        // A CAD Attribute file holds many entries; only the entry itself counts.
        EntityKind::CadAttribute(_) => snapshot
            .cad_attributes()
            .iter()
            .find(|attribute| attribute.id() == entry.id())
            .map(|attribute| attribute.json().to_string()),
        _ => snapshot
            .record(entry.record_path())
            .map(ProjectRecord::text)
            .map(str::to_string),
    }
}

fn diagnostics_for_entry<'report>(
    report: &'report ValidationReport,
    entry: &ProjectIndexEntry,
) -> Vec<&'report ValidationDiagnostic> {
    report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.path() == Some(entry.record_path()))
        .collect()
}

fn validation_status_for_diagnostics(diagnostics: &[&ValidationDiagnostic]) -> ValidationStatus {
    if diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
    {
        ValidationStatus::Invalid
    } else {
        ValidationStatus::Valid
    }
}

fn warning_references_for_diagnostics(
    diagnostics: &[&ValidationDiagnostic],
) -> Vec<WarningReference> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Warning)
        .map(|diagnostic| WarningReference {
            record_path: diagnostic.path().map(Path::to_path_buf).unwrap_or_default(),
            message: diagnostic.message().to_string(),
        })
        .collect()
}

fn change_entry_summary(operation: ChangeOperation, entry: &ProjectIndexEntry) -> String {
    let mut summary = format!(
        "{} {} {}",
        operation.past_tense_label(),
        entry.kind().label(),
        entry.id()
    );

    if let Some(host_reference) = entry.host_reference() {
        summary.push_str(" hosted by ");
        summary.push_str(host_reference);
    } else if !entry.asset_references().is_empty() {
        summary.push_str(if entry.asset_references().len() == 1 {
            " referencing Asset "
        } else {
            " referencing Assets "
        });
        summary.push_str(&entry.asset_references().join(", "));
    } else if let Some(view_reference) = entry.view_reference() {
        summary.push_str(" in View ");
        summary.push_str(view_reference);
    }

    summary
}

fn change_operation_rank(operation: ChangeOperation) -> u8 {
    match operation {
        ChangeOperation::Updated => 0,
        ChangeOperation::Created => 1,
        ChangeOperation::Deleted => 2,
    }
}
