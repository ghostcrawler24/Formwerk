//! Change Summary projection for two loaded project snapshots.
//!
//! Compatibility invariants:
//! - only indexed Project Entities are summarized; Project metadata and records without a
//!   Project Entity projection remain excluded;
//! - entities compare by meaning, not by text (M8): the JSON of the entity (its Project
//!   Record, its entry in `storeys.json` with all its fields, its entry of a CAD Attribute
//!   file) parameter by parameter, as [`crate::record_diff`] compares them, so formatting
//!   alone is no change. A record that is no JSON compares by its text;
//! - an updated entry lists its [`ParameterChange`]s; created and deleted entries list none;
//! - a CAD Attribute is named by its entry ([`ChangeEntry::attribute_name`]); of a Pen Set
//!   every changed, new or deleted pen is an entry of its own, `<Pen Set id>/pen-<number>`,
//!   not the Pen Set with its 255 pens as one parameter;
//! - a Saved View is named by its record ([`ChangeEntry::record_name`]);
//! - a deleted subblock whose host is deleted too has an entry of its own (#641); it stands in
//!   the entry of its topmost deleted host only in the short form, [`ChangeSummary::folded`];
//! - index lookup winner rules are inherited unchanged from representation, including duplicate
//!   IDs, record moves, and kind changes;
//! - created and updated entries use after-snapshot diagnostics, while deleted entries use
//!   before-snapshot diagnostics, attributed by Project Record path;
//! - wording and ordering are compatibility policies because callers render them directly.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cad_attributes::{CadAttributeKind, is_cad_record};
use crate::component_kind::ComponentKind;
use crate::record_diff::{ParameterChange, parameter_changes};
use crate::representation::{
    CadAttribute, EntityKind, ProjectIndexEntry, ProjectRecord, ProjectSnapshot, STOREYS_RECORD,
    string_field,
};
use crate::validation::{
    ValidationDiagnostic, ValidationReport, ValidationRuns, ValidationSeverity, ValidationStatus,
};
use crate::view_override::target_of;

/// The Change Summary from `before` to `after`, e.g. the Working Changes since the last
/// commit: like the Change Entries of one change ([`crate::ChangeOutcome::entries`]), one entry
/// per Project Entity, also for each one deleted with its host.
pub fn summarize_project_change(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
) -> ChangeSummary {
    summarize_project_change_with_runs(before, after).0
}

/// [`summarize_project_change`] with the validations it took.
pub fn summarize_project_change_with_runs(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
) -> (ChangeSummary, ValidationRuns) {
    let mut runs = ValidationRuns::default();
    let after_report = runs.validate(after, None);
    let summary = change_summary(before, &OnceCell::new(), after, &after_report, &mut runs);
    (summary, runs)
}

/// [`summarize_project_change`] with the validations already at hand, and the ones it still
/// took: `after_report` of `after`, and `before_report` of `before`, which is filled the first
/// time a deleted entry needs it and serves the next Change Summary from `before` (#500).
/// Compared are only the entities of the Project Records that are not the same in both states
/// (#629): the others are no change, and what a state shares with the other one costs nothing.
pub fn summarize_checked_change(
    before: &ProjectSnapshot,
    before_report: &OnceCell<ValidationReport>,
    after: &ProjectSnapshot,
    after_report: &ValidationReport,
) -> (ChangeSummary, ValidationRuns) {
    let mut runs = ValidationRuns::default();
    let entity_ids = entities_of_changed_records(before, after);
    let summary = summary_of(
        entity_ids,
        before,
        before_report,
        after,
        after_report,
        &mut runs,
    );
    (summary, runs)
}

/// The IDs of the entities that may be others in `after` than in `before`: those of the records
/// that are not the same in both, by path and text. Whether an entity changed is told by its own
/// record alone, also which of several with the same ID counts. Only a CAD Attribute is looked up
/// across the files of `cad/`, so with one of them all count.
fn entities_of_changed_records<'s>(
    before: &'s ProjectSnapshot,
    after: &'s ProjectSnapshot,
) -> BTreeSet<&'s str> {
    let paths: HashSet<&Path> = before
        .records_changed_to(after)
        .into_iter()
        .filter_map(|(was, is)| {
            let record = match (was, is) {
                (_, Some(position)) => &after.records()[position],
                (Some(position), None) => &before.records()[position],
                (None, None) => return None,
            };
            Some(record.relative_path())
        })
        .collect();
    if paths.is_empty() {
        return BTreeSet::new();
    }
    let cad_attributes = paths.iter().any(|path| is_cad_record(path));
    [before, after]
        .into_iter()
        .flat_map(|snapshot| snapshot.index().entities())
        .filter(|entry| {
            paths.contains(entry.record_path())
                || (cad_attributes && matches!(entry.kind(), EntityKind::CadAttribute(_)))
        })
        .map(ProjectIndexEntry::id)
        .collect()
}

/// [`summarize_project_change`] with the validation `after_report` of `after` already at
/// hand, as „Änderung anwenden“ has it; `before` is validated only for a deleted entry, into
/// `before_report` as one of `runs`, unless that holds it already.
pub(crate) fn change_summary(
    before: &ProjectSnapshot,
    before_report: &OnceCell<ValidationReport>,
    after: &ProjectSnapshot,
    after_report: &ValidationReport,
    runs: &mut ValidationRuns,
) -> ChangeSummary {
    let entity_ids = [before, after]
        .into_iter()
        .flat_map(|snapshot| snapshot.index().entities())
        .map(ProjectIndexEntry::id)
        .collect();
    summary_of(entity_ids, before, before_report, after, after_report, runs)
}

/// The [`change_summary`] of the entities `entity_ids`, as if there were no others.
fn summary_of(
    entity_ids: BTreeSet<&str>,
    before: &ProjectSnapshot,
    before_report: &OnceCell<ValidationReport>,
    after: &ProjectSnapshot,
    after_report: &ValidationReport,
    runs: &mut ValidationRuns,
) -> ChangeSummary {
    let after_diagnostics = OnceCell::new();
    let before_diagnostics = OnceCell::new();
    let mut entries = Vec::new();
    for entity_id in entity_ids {
        let before_entry = before.index().entity(entity_id);
        let after_entry = after.index().entity(entity_id);
        // An ID counts as soon as one of the two states reports it.
        if ![before_entry, after_entry]
            .into_iter()
            .flatten()
            .any(is_reported_change_entity)
        {
            continue;
        }
        let entity_id = entity_id.to_string();
        let (operation, parameter_changes) = match (before_entry, after_entry) {
            (None, Some(_)) => (ChangeOperation::Created, Vec::new()),
            (Some(_), None) => (ChangeOperation::Deleted, Vec::new()),
            (Some(before_entry), Some(after_entry)) => {
                match entity_update(before, after, before_entry, after_entry) {
                    Some(parameter_changes) => (ChangeOperation::Updated, parameter_changes),
                    None => continue,
                }
            }
            (None, None) => continue,
        };
        let entry = after_entry
            .or(before_entry)
            .expect("change operation has entry");
        let diagnostics = match operation {
            ChangeOperation::Created | ChangeOperation::Updated => {
                after_diagnostics.get_or_init(|| diagnostics_by_path(after_report))
            }
            ChangeOperation::Deleted => before_diagnostics.get_or_init(|| {
                diagnostics_by_path(
                    before_report.get_or_init(|| runs.validate(before, Some(after_report))),
                )
            }),
        }
        .get(entry.record_path())
        .map_or(&[][..], Vec::as_slice);

        let component_kind = match operation {
            ChangeOperation::Deleted => before.first_object(&entity_id),
            _ => after.first_object(&entity_id),
        }
        .filter(|_| entry.kind() == EntityKind::Object3d)
        .map(|object| object.kind().clone());

        let attribute = match operation {
            ChangeOperation::Deleted => before.cad_attribute(&entity_id),
            _ => after.cad_attribute(&entity_id),
        };
        let attribute_name = attribute.map(|attribute| attribute.name().to_string());
        let record_name = match operation {
            ChangeOperation::Deleted => record_name(before, entry),
            _ => record_name(after, entry),
        };
        let mut pen_entries = Vec::new();
        let mut parameter_changes = parameter_changes;
        if operation == ChangeOperation::Updated
            && entry.kind() == EntityKind::CadAttribute(CadAttributeKind::PenSet)
        {
            fn pens<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> BTreeMap<u32, &'s Value> {
                snapshot
                    .cad_attribute(id)
                    .map(|attribute| pens_by_number(attribute.json()))
                    .unwrap_or_default()
            }
            pen_entries = pen_changes(&pens(before, &entity_id), &pens(after, &entity_id));
            parameter_changes.retain(|change| change.path() != "pens");
        }
        let moved_or_changed = operation != ChangeOperation::Updated
            || !parameter_changes.is_empty()
            || pen_entries.is_empty()
            || before_entry.map(ProjectIndexEntry::record_path)
                != after_entry.map(ProjectIndexEntry::record_path);
        let set_id = entity_id.clone();
        let pen_validation = (
            validation_status_for_diagnostics(diagnostics),
            warning_references_for_diagnostics(diagnostics),
        );
        let record_paths = ChangeRecordPaths {
            before: before_entry.map(|entry| entry.record_path().to_path_buf()),
            after: after_entry.map(|entry| entry.record_path().to_path_buf()),
        };
        for (number, pen_operation, changes) in pen_entries {
            entries.push(ChangeEntry {
                entity_id: format!("{set_id}/pen-{number}"),
                entity_kind: entry.kind(),
                component_kind: None,
                host_id: None,
                operation: pen_operation,
                summary: format!(
                    "{} Pen {number} of Pen Set {set_id}",
                    pen_operation.past_tense_label()
                ),
                validation_status: pen_validation.0,
                warning_references: pen_validation.1.clone(),
                parameter_changes: changes,
                deleted_subblocks: Vec::new(),
                attribute_name: attribute_name.clone(),
                record_name: None,
                pen: Some(number),
                record_paths: record_paths.clone(),
            });
        }
        if !moved_or_changed {
            continue;
        }

        entries.push(ChangeEntry {
            entity_id,
            entity_kind: entry.kind(),
            component_kind,
            host_id: entry.host_reference().map(str::to_string),
            operation,
            summary: change_entry_summary(operation, entry),
            validation_status: validation_status_for_diagnostics(diagnostics),
            warning_references: warning_references_for_diagnostics(diagnostics),
            parameter_changes,
            deleted_subblocks: Vec::new(),
            attribute_name,
            record_name,
            pen: None,
            record_paths,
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

    /// The short form, for a text that names the changes in few words: a deleted subblock whose
    /// host is deleted too stands in the entry of its topmost deleted host („Deleted 3D Object
    /// wall-003 with window-004“, [`ChangeEntry::deleted_subblocks`]).
    pub fn folded(self) -> ChangeSummary {
        ChangeSummary {
            entries: fold_deleted_subblocks(self.entries),
        }
    }

    pub(crate) fn into_entries(self) -> Vec<ChangeEntry> {
        self.entries
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeEntry {
    entity_id: String,
    entity_kind: EntityKind,
    component_kind: Option<ComponentKind>,
    host_id: Option<String>,
    operation: ChangeOperation,
    summary: String,
    validation_status: ValidationStatus,
    warning_references: Vec<WarningReference>,
    parameter_changes: Vec<ParameterChange>,
    deleted_subblocks: Vec<String>,
    attribute_name: Option<String>,
    record_name: Option<String>,
    pen: Option<u32>,
    record_paths: ChangeRecordPaths,
}

impl ChangeEntry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn entity_kind(&self) -> EntityKind {
        self.entity_kind
    }

    /// The Component Kind of a 3D Object, e.g. a wall; `None` for other entities.
    pub fn component_kind(&self) -> Option<&ComponentKind> {
        self.component_kind.as_ref()
    }

    /// ID of the host of a subblock, e.g. `wall-001` for a window in it.
    pub fn host_id(&self) -> Option<&str> {
        self.host_id.as_deref()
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

    /// What changed in an updated entity, parameter by parameter, in the order of its
    /// fields before the change, then the new ones; empty for a created or deleted entity
    /// and for one that only moved to another record.
    pub fn parameter_changes(&self) -> &[ParameterChange] {
        &self.parameter_changes
    }

    /// IDs of the subblocks deleted with this deleted host, below it at any depth, in the
    /// order of their records; only in the short form, [`ChangeSummary::folded`].
    pub fn deleted_subblocks(&self) -> &[String] {
        &self.deleted_subblocks
    }

    /// `name` of the entry of a CAD Attribute, e.g. `Wand` for a Layer; `None` for other
    /// entities, empty if the entry has no name.
    pub fn attribute_name(&self) -> Option<&str> {
        self.attribute_name.as_deref()
    }

    /// `name` of a Saved View, e.g. `Umbau 1:50` (#578), or the ID of the component of a View
    /// Override, e.g. `wall-001` (#591), empty if its record has none; `None` for other
    /// entities.
    pub fn record_name(&self) -> Option<&str> {
        self.record_name.as_deref()
    }

    /// The number of the pen, if this entry is one pen of a Pen Set (its name is that of
    /// the Pen Set, [`Self::attribute_name`]).
    pub fn pen(&self) -> Option<u32> {
        self.pen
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

/// The parameter changes of an entity that is in both snapshots, or `None` if it did not
/// change. A change of kind or record is an update even without parameter changes.
fn entity_update(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    before_entry: &ProjectIndexEntry,
    after_entry: &ProjectIndexEntry,
) -> Option<Vec<ParameterChange>> {
    let moved = before_entry.kind() != after_entry.kind()
        || before_entry.record_path() != after_entry.record_path();
    match (
        entity_json(before, before_entry),
        entity_json(after, after_entry),
    ) {
        (Some(old), Some(new)) => {
            let changes = parameter_changes(old, new);
            (moved || !changes.is_empty()).then_some(changes)
        }
        // A record that is no JSON compares by its text.
        _ => {
            let text = |snapshot: &ProjectSnapshot, entry: &ProjectIndexEntry| {
                snapshot
                    .record(entry.record_path())
                    .map(ProjectRecord::text)
                    .map(str::to_string)
            };
            (moved || text(before, before_entry) != text(after, after_entry)).then(Vec::new)
        }
    }
}

/// The JSON of the entity `entry` in `snapshot`: its entry in `storeys.json` for a Storey,
/// its entry of the CAD Attribute file for a CAD Attribute (a file holds many entries; only
/// the entry itself counts), its Project Record for the others.
fn entity_json<'s>(snapshot: &'s ProjectSnapshot, entry: &ProjectIndexEntry) -> Option<&'s Value> {
    match entry.kind() {
        EntityKind::Storey => snapshot
            .record(STOREYS_RECORD)?
            .json()?
            .get("storeys")?
            .as_array()?
            .iter()
            .find(|storey| string_field(storey, "id") == Some(entry.id())),
        EntityKind::CadAttribute(_) => snapshot.cad_attribute(entry.id()).map(CadAttribute::json),
        _ => snapshot.record(entry.record_path())?.json(),
    }
}

/// The `name` in the record of a Saved View, the component of a View Override; `None` for other
/// entities.
fn record_name(snapshot: &ProjectSnapshot, entry: &ProjectIndexEntry) -> Option<String> {
    let json = entity_json(snapshot, entry)?;
    let name = match entry.kind() {
        EntityKind::SavedView => string_field(json, "name"),
        EntityKind::ViewOverride => target_of(json),
        _ => return None,
    };
    Some(name.unwrap_or("").to_string())
}

/// The pens of a Pen Set entry by number.
fn pens_by_number(entry: &Value) -> BTreeMap<u32, &Value> {
    entry
        .get("pens")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|pen| {
            let number = pen.get("number")?.as_u64()?;
            Some((u32::try_from(number).ok()?, pen))
        })
        .collect()
}

/// The pens that differ between two Pen Sets as (number, operation, changed fields), by
/// number; a field of a pen is a parameter below it, e.g. `color`.
fn pen_changes(
    before: &BTreeMap<u32, &Value>,
    after: &BTreeMap<u32, &Value>,
) -> Vec<(u32, ChangeOperation, Vec<ParameterChange>)> {
    let numbers = before.keys().chain(after.keys()).collect::<BTreeSet<_>>();
    numbers
        .into_iter()
        .filter_map(|number| match (before.get(number), after.get(number)) {
            (None, Some(_)) => Some((*number, ChangeOperation::Created, Vec::new())),
            (Some(_), None) => Some((*number, ChangeOperation::Deleted, Vec::new())),
            (Some(old), Some(new)) => {
                let changes = parameter_changes(old, new);
                (!changes.is_empty()).then_some((*number, ChangeOperation::Updated, changes))
            }
            (None, None) => None,
        })
        .collect()
}

/// The diagnostics of `report` by the path of their Project Record, each list in its order.
fn diagnostics_by_path(report: &ValidationReport) -> HashMap<&Path, Vec<&ValidationDiagnostic>> {
    let mut by_path: HashMap<&Path, Vec<&ValidationDiagnostic>> = HashMap::new();
    for diagnostic in report.diagnostics() {
        if let Some(path) = diagnostic.path() {
            by_path.entry(path).or_default().push(diagnostic);
        }
    }
    by_path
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

/// Moves every deleted entry whose host is deleted too into the entry of its topmost
/// deleted host, which takes over its errors and warnings and names it in its summary.
fn fold_deleted_subblocks(entries: Vec<ChangeEntry>) -> Vec<ChangeEntry> {
    let deleted_hosts = entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Deleted)
        .map(|entry| (entry.entity_id.clone(), entry.host_id.clone()))
        .collect::<BTreeMap<_, _>>();
    // The topmost deleted host above the deleted entity `id`; none if its host stays or the
    // hosts run in a circle.
    let topmost_deleted_host = |id: &str| {
        let mut visited = BTreeSet::from([id]);
        let mut topmost = None;
        let mut current = id;
        while let Some(Some(host)) = deleted_hosts.get(current) {
            if !deleted_hosts.contains_key(host) {
                break;
            }
            if !visited.insert(host) {
                return None;
            }
            topmost = Some(host.clone());
            current = host;
        }
        topmost
    };

    let mut kept = Vec::new();
    let mut folded = Vec::new();
    for entry in entries {
        match topmost_deleted_host(&entry.entity_id)
            .filter(|_| entry.operation == ChangeOperation::Deleted)
        {
            Some(host) => folded.push((host, entry)),
            None => kept.push(entry),
        }
    }
    for (host, subblock) in folded {
        let Some(host) = kept
            .iter_mut()
            .find(|entry| entry.operation == ChangeOperation::Deleted && entry.entity_id == host)
        else {
            continue;
        };
        if subblock.validation_status == ValidationStatus::Invalid {
            host.validation_status = ValidationStatus::Invalid;
        }
        host.warning_references.extend(subblock.warning_references);
        host.deleted_subblocks.push(subblock.entity_id);
    }
    for entry in &mut kept {
        if !entry.deleted_subblocks.is_empty() {
            entry.summary.push_str(" with ");
            entry.summary.push_str(&entry.deleted_subblocks.join(", "));
        }
    }
    kept
}

fn change_operation_rank(operation: ChangeOperation) -> u8 {
    match operation {
        ChangeOperation::Updated => 0,
        ChangeOperation::Created => 1,
        ChangeOperation::Deleted => 2,
    }
}
