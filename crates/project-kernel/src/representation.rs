//! Private ownership boundary for the persisted Project representation.
//!
//! Raw Project Records retain source evidence even when interpretation fails.
//! Forgiving projections omit records that lack the identity needed for a
//! Project Entity, while the Project Index is a lossy, last-inserted lookup that
//! does not replace the projection collections as evidence. This module also
//! owns record classification, reference interpretation, record attribution,
//! and the intentionally distinct first- and last-match identity lookups used
//! by consumers. Where they stand in the collections, the positions of
//! `snapshot_index.rs` tell (#495). Every method that answers from the lists of a
//! snapshot notes what it is asked for (`snapshot_reads.rs`, #632).
//!
//! Validation still owns rules, diagnostics, and report construction. Change
//! summarization still owns comparison and diagnostic attachment by path, and
//! derivation still owns input selection, mathematics, and cache policy.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use crate::appearance::Appearance;
use crate::cad_attributes::CadAttributeKind;
use crate::comment_thread::{CommentThread, parse_comment_threads};
use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::id_scheme::IdScheme;
use crate::note::{Note, parse_notes};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::Point;
use crate::provenance::{self, InvalidProvenanceLine, ProvenanceEntry};
use crate::saved_view::{SavedView, parse_saved_views};
use crate::snapshot_index::{Kept, SnapshotIndex};
use crate::snapshot_reads::{LookUp, note};
use crate::{ChangedRecord, format_project_record_path};

pub fn load_project(source: impl AsRef<Path>) -> Result<ProjectSnapshot, ProjectKernelError> {
    let root = source.as_ref().to_path_buf();
    require_directory(&root)?;

    let mut records = Vec::new();
    visit_record_files(&root, &mut |path| {
        let text = fs::read_to_string(path).map_err(read_path_error(&root, path))?;
        records.push(ProjectRecord::new(project_relative_path(&root, path), text));
        Ok(())
    })?;

    Ok(ProjectSnapshot::from_records(root, records))
}

/// A state of a project: its Project Records and what is read from them. The lists are shared,
/// so that a clone costs nothing, and a state made from another one ([`Self::with_changes`],
/// [`Self::as_loaded_from`]) shares every list the changed records leave as it was (#631).
#[derive(Debug, Clone)]
pub struct ProjectSnapshot {
    root: PathBuf,
    /// By path.
    records: Arc<Vec<ProjectRecord>>,
    projections: Projections,
    index: Arc<ProjectIndex>,
    /// Positions in the lists by path and ID (#495). They change only together with them.
    positions: SnapshotIndex,
    /// How changes on this state give out new IDs (ADR 0019); `None` after loading, which
    /// gives out IDs like *Main* but does not make a Branch ID an error (#457).
    id_scheme: Option<IdScheme>,
}

/// The lists read from the Project Records, each in the order of the records.
#[derive(Debug, Clone)]
pub(crate) struct Projections {
    project_metadata: Arc<Option<ProjectMetadata>>,
    pub(crate) storeys: Arc<Vec<Storey>>,
    assets: Arc<Vec<Asset>>,
    pub(crate) objects: Arc<Vec<Object3d>>,
    pub(crate) views: Arc<Vec<View>>,
    annotation_objects: Arc<Vec<AnnotationObject>>,
    pub(crate) view_overrides: Arc<Vec<ViewOverride>>,
    provenance_logs: Arc<Vec<ProvenanceLog>>,
    pub(crate) cad_attributes: Arc<Vec<CadAttribute>>,
    comment_threads: Arc<Vec<CommentThread>>,
    notes: Arc<Vec<Note>>,
    pub(crate) saved_views: Arc<Vec<SavedView>>,
}

impl Projections {
    /// Of `records`, which are in the order of their paths.
    fn of(records: &[ProjectRecord]) -> Self {
        Self {
            project_metadata: Arc::new(parse_project_metadata(records)),
            storeys: Arc::new(parse_storeys(records)),
            assets: Arc::new(parse_assets(records)),
            objects: Arc::new(parse_objects(records)),
            views: Arc::new(parse_views(records)),
            annotation_objects: Arc::new(parse_annotation_objects(records)),
            view_overrides: Arc::new(parse_view_overrides(records)),
            provenance_logs: Arc::new(parse_provenance_logs(records)),
            cad_attributes: Arc::new(parse_cad_attributes(records)),
            comment_threads: Arc::new(parse_comment_threads(records)),
            notes: Arc::new(parse_notes(records)),
            saved_views: Arc::new(parse_saved_views(records)),
        }
    }

    /// Those of `records`, which differ from the records of these only at the paths `changed`
    /// and hold `written` there (both in their order): only `written` is read again, and a list
    /// it does not change is shared.
    fn after(
        &self,
        changed: &[&Path],
        written: &[ProjectRecord],
        records: &[ProjectRecord],
    ) -> Self {
        let is_changed = |path: &str| changed.binary_search(&Path::new(path)).is_ok();
        let cad_files = CadAttributeKind::ALL.map(CadAttributeKind::record_path);
        Self {
            project_metadata: if is_changed(PROJECT_RECORD) {
                or_shared(&self.project_metadata, parse_project_metadata(records))
            } else {
                self.project_metadata.clone()
            },
            storeys: if is_changed(STOREYS_RECORD) {
                or_shared(&self.storeys, parse_storeys(records))
            } else {
                self.storeys.clone()
            },
            cad_attributes: if cad_files.into_iter().any(is_changed) {
                or_shared(&self.cad_attributes, parse_cad_attributes(records))
            } else {
                self.cad_attributes.clone()
            },
            assets: list_after(
                &self.assets,
                Asset::record_path,
                changed,
                parse_assets(written),
            ),
            objects: list_after(
                &self.objects,
                Object3d::record_path,
                changed,
                parse_objects(written),
            ),
            views: list_after(
                &self.views,
                View::record_path,
                changed,
                parse_views(written),
            ),
            annotation_objects: list_after(
                &self.annotation_objects,
                AnnotationObject::record_path,
                changed,
                parse_annotation_objects(written),
            ),
            view_overrides: list_after(
                &self.view_overrides,
                ViewOverride::record_path,
                changed,
                parse_view_overrides(written),
            ),
            provenance_logs: list_after(
                &self.provenance_logs,
                ProvenanceLog::record_path,
                changed,
                parse_provenance_logs(written),
            ),
            comment_threads: list_after(
                &self.comment_threads,
                CommentThread::record_path,
                changed,
                parse_comment_threads(written),
            ),
            notes: list_after(
                &self.notes,
                Note::record_path,
                changed,
                parse_notes(written),
            ),
            saved_views: list_after(
                &self.saved_views,
                SavedView::record_path,
                changed,
                parse_saved_views(written),
            ),
        }
    }

    /// Whether the Project Index of these and of `other` is the same, because they share every
    /// list it is made of: all but the Provenance Logs, which are no Project Entities.
    fn share_entities_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.project_metadata, &other.project_metadata)
            && Arc::ptr_eq(&self.storeys, &other.storeys)
            && Arc::ptr_eq(&self.assets, &other.assets)
            && Arc::ptr_eq(&self.objects, &other.objects)
            && Arc::ptr_eq(&self.views, &other.views)
            && Arc::ptr_eq(&self.annotation_objects, &other.annotation_objects)
            && Arc::ptr_eq(&self.view_overrides, &other.view_overrides)
            && Arc::ptr_eq(&self.cad_attributes, &other.cad_attributes)
            && Arc::ptr_eq(&self.comment_threads, &other.comment_threads)
            && Arc::ptr_eq(&self.notes, &other.notes)
            && Arc::ptr_eq(&self.saved_views, &other.saved_views)
    }
}

/// `after`, but shared with `before` if both are the same.
fn or_shared<T: PartialEq>(before: &Arc<T>, after: T) -> Arc<T> {
    if **before == after {
        before.clone()
    } else {
        Arc::new(after)
    }
}

/// The list `before`, whose entries are in the order of their paths `path_of`, with the entries
/// `written` in place of those at the paths `changed`; shared if they are the same.
fn list_after<T: Clone + PartialEq>(
    before: &Arc<Vec<T>>,
    path_of: impl Fn(&T) -> &Path,
    changed: &[&Path],
    written: Vec<T>,
) -> Arc<Vec<T>> {
    let replaced = |path: &Path| {
        let start = before.partition_point(|entry| path_of(entry) < path);
        let length = before[start..]
            .iter()
            .take_while(|entry| path_of(entry) == path)
            .count();
        start..start + length
    };
    let replaced: Vec<_> = changed.iter().map(|path| replaced(path)).collect();
    if written
        .iter()
        .eq(replaced.iter().flat_map(|range| &before[range.clone()]))
    {
        return before.clone();
    }
    let mut after = Vec::with_capacity(before.len() + written.len());
    let mut written = written.into_iter().peekable();
    let mut taken = 0;
    for (path, range) in changed.iter().zip(replaced) {
        after.extend_from_slice(&before[taken..range.start]);
        after.extend(std::iter::from_fn(|| {
            written.next_if(|entry| path_of(entry) == *path)
        }));
        taken = range.end;
    }
    after.extend_from_slice(&before[taken..]);
    Arc::new(after)
}

impl ProjectSnapshot {
    /// A project without any Project Record in the folder `root`, e.g. the state before the
    /// first commit, against which the Working Changes compare.
    pub fn empty(root: impl Into<PathBuf>) -> Self {
        Self::from_records(root.into(), Vec::new())
    }

    /// Builds projections, Project Index and the positions of the lookups from `records`, in
    /// any order. Every snapshot comes from here or, made from another one, from
    /// [`Self::with_texts`], which gives the same.
    fn from_records(root: PathBuf, mut records: Vec<ProjectRecord>) -> Self {
        records.sort_by(|left, right| left.relative_path().cmp(right.relative_path()));

        let projections = Projections::of(&records);
        let index = ProjectIndex::build(&projections);
        let positions = SnapshotIndex::build(&records, &projections, &index);

        Self {
            root,
            records: Arc::new(records),
            projections,
            index: Arc::new(index),
            positions,
            id_scheme: None,
        }
    }

    /// The project state after `changes`, built in memory exactly as if it had been loaded
    /// from the project folder: each changed record gets its text after the change, or is
    /// gone if the change deletes it. Of several changes of one record the last counts.
    pub(crate) fn with_changes(&self, changes: &[ChangedRecord]) -> Self {
        let texts: HashMap<&Path, Option<&str>> = changes
            .iter()
            .map(|change| (change.path(), change.after()))
            .collect();
        self.with_texts(texts)
            .with_optional_id_scheme(self.id_scheme.clone())
    }

    /// The state with the records of this one, except for `texts`: by path the text of a record,
    /// or `None` for one that is gone; without an ID-Schema. Exactly what
    /// [`Self::from_records`] makes of all records, but only `texts` are read, and what they
    /// leave as it was is shared (#631).
    fn with_texts(&self, texts: HashMap<&Path, Option<&str>>) -> Self {
        note(LookUp::Lists);
        let mut changed: Vec<&Path> = texts.keys().copied().collect();
        changed.sort_unstable();
        let written: Vec<ProjectRecord> = changed
            .iter()
            .filter_map(|path| {
                let text = texts[path]?.to_string();
                Some(ProjectRecord::new(path.to_path_buf(), text))
            })
            .collect();
        if self.records.is_empty() {
            return Self::from_records(self.root.clone(), written);
        }

        let mut records = Vec::with_capacity(self.records.len() + written.len());
        let mut same_paths = true;
        let mut taken = 0;
        let mut next_written = written.iter().peekable();
        for path in &changed {
            let start = self
                .records
                .partition_point(|record| record.relative_path() < *path);
            let was_there = self
                .records
                .get(start)
                .is_some_and(|record| record.relative_path() == *path);
            let is_there = next_written.next_if(|record| record.relative_path() == *path);
            records.extend_from_slice(&self.records[taken..start]);
            records.extend(is_there.cloned());
            same_paths &= was_there == is_there.is_some();
            taken = start + usize::from(was_there);
        }
        records.extend_from_slice(&self.records[taken..]);

        let projections = self.projections.after(&changed, &written, &records);
        let same_entities = projections.share_entities_with(&self.projections);
        let index = if same_entities {
            self.index.clone()
        } else {
            Arc::new(ProjectIndex::build(&projections))
        };
        let same_slabs = same_entities
            && !projections.objects.iter().any(|object| {
                object.kind == ComponentKind::Slab
                    && changed.binary_search(&object.record_path()).is_ok()
            });
        let positions = self.positions.after(
            Kept {
                paths: same_paths,
                entities: same_entities,
                slabs: same_slabs,
            },
            &records,
            &projections,
            &index,
        );
        Self {
            root: self.root.clone(),
            records: Arc::new(records),
            projections,
            index,
            positions,
            id_scheme: None,
        }
    }

    /// [`Self::with_changes`], but the state itself if `changes` is empty, so that looking at
    /// what a change would leave costs nothing where it changes nothing.
    pub(crate) fn after_changes(&self, changes: &[ChangedRecord]) -> Cow<'_, Self> {
        if changes.is_empty() {
            Cow::Borrowed(self)
        } else {
            Cow::Owned(self.with_changes(changes))
        }
    }

    /// The state [`load_project`] gives for a folder `root` with the records of this state,
    /// except for `texts`: by path relative to the folder (joined with `/`) the text a record
    /// has there, or `None` for one that is missing there. Nothing is read, the folder need not
    /// exist; as after loading, the state has no ID-Schema.
    pub fn as_loaded_from(
        &self,
        root: impl Into<PathBuf>,
        texts: &[(PathBuf, Option<String>)],
    ) -> Self {
        let texts: HashMap<&Path, Option<&str>> = texts
            .iter()
            .map(|(path, text)| (path.as_path(), text.as_deref()))
            .collect();
        let mut state = if texts.is_empty() {
            self.clone()
        } else {
            self.with_texts(texts)
        };
        state.root = root.into();
        state.id_scheme = None;
        state
    }

    /// The project state of only those records whose path `keeps`, built like a loaded
    /// project, e.g. the components of the Zwischenablage (`clipboard.rs`).
    pub(crate) fn only(&self, keeps: impl Fn(&Path) -> bool) -> Self {
        let records = self
            .records
            .iter()
            .filter(|record| keeps(record.relative_path()))
            .cloned()
            .collect();
        Self::from_records(self.root.clone(), records)
            .with_optional_id_scheme(self.id_scheme.clone())
    }

    /// This state with the ID-Schema `scheme` (ADR 0019): the changes checked on it, and on
    /// the states after them, give out new IDs by it.
    pub fn with_id_scheme(mut self, scheme: IdScheme) -> Self {
        self.id_scheme = Some(scheme);
        self
    }

    /// [`Self::with_id_scheme`], or without an ID-Schema as after loading for `None`.
    pub fn with_optional_id_scheme(mut self, scheme: Option<IdScheme>) -> Self {
        self.id_scheme = scheme;
        self
    }

    /// How changes on this state give out new IDs; *Main* unless
    /// [`with_id_scheme`](Self::with_id_scheme) set another.
    pub fn id_scheme(&self) -> &IdScheme {
        static MAIN: IdScheme = IdScheme::Main;
        note(LookUp::IdScheme);
        self.id_scheme.as_ref().unwrap_or(&MAIN)
    }

    /// Whether [`with_id_scheme`](Self::with_id_scheme) set *Main* explicitly, as the
    /// Application Orchestrator does for the open state on `main`; only then is a Branch ID an
    /// error (`branchIdOnMain`). A loaded state, e.g. a merge result, has no scheme.
    pub fn is_explicitly_main(&self) -> bool {
        note(LookUp::IsMain);
        matches!(self.id_scheme, Some(IdScheme::Main))
    }

    pub fn root(&self) -> &Path {
        note(LookUp::Root);
        &self.root
    }

    pub fn records(&self) -> &[ProjectRecord] {
        note(LookUp::Lists);
        &self.records
    }

    /// Whether this state has the same Project Records as `other`, by path and text: then
    /// both are the same state of the project, up to their ID-Schema.
    pub fn has_records_of(&self, other: &Self) -> bool {
        note(LookUp::Lists);
        self.records.len() == other.records.len()
            && self
                .records
                .iter()
                .zip(other.records.iter())
                .all(|(own, other)| own.is_same(other))
    }

    /// The positions in [`Self::records`] of the records that are not the same here and in
    /// `after`, by path and text, each with that of its record there: `None` where one has none.
    pub(crate) fn records_changed_to(&self, after: &Self) -> Vec<(Option<usize>, Option<usize>)> {
        let (mut own, mut other) = (0, 0);
        let mut changed = Vec::new();
        while own < self.records.len() || other < after.records.len() {
            let records = (self.records.get(own), after.records.get(other));
            let order = match records {
                (Some(record), Some(next)) if record.is_same(next) => {
                    own += 1;
                    other += 1;
                    continue;
                }
                (Some(record), Some(next)) => record.relative_path().cmp(next.relative_path()),
                (Some(_), None) => Ordering::Less,
                (None, _) => Ordering::Greater,
            };
            changed.push((order.is_le().then_some(own), order.is_ge().then_some(other)));
            own += usize::from(order.is_le());
            other += usize::from(order.is_ge());
        }
        changed
    }

    pub fn record_count(&self) -> usize {
        note(LookUp::Lists);
        self.records.len()
    }

    pub fn record(&self, relative_path: impl AsRef<Path>) -> Option<&ProjectRecord> {
        note(LookUp::Record(relative_path.as_ref()));
        let position = self.positions.records(relative_path.as_ref()).first()?;
        Some(&self.records[*position])
    }

    pub fn project_metadata(&self) -> Option<&ProjectMetadata> {
        note(LookUp::Record(Path::new(PROJECT_RECORD)));
        (*self.projections.project_metadata).as_ref()
    }

    pub fn storeys(&self) -> &[Storey] {
        note(LookUp::Lists);
        &self.projections.storeys
    }

    pub fn assets(&self) -> &[Asset] {
        note(LookUp::Assets);
        &self.projections.assets
    }

    pub fn objects(&self) -> &[Object3d] {
        note(LookUp::Lists);
        &self.projections.objects
    }

    pub fn views(&self) -> &[View] {
        note(LookUp::Lists);
        &self.projections.views
    }

    pub fn annotation_objects(&self) -> &[AnnotationObject] {
        note(LookUp::Lists);
        &self.projections.annotation_objects
    }

    pub fn view_overrides(&self) -> &[ViewOverride] {
        note(LookUp::Lists);
        &self.projections.view_overrides
    }

    /// The View Overrides of the View `view_id`, by path.
    pub fn view_overrides_of(&self, view_id: &str) -> impl Iterator<Item = &ViewOverride> {
        note(LookUp::Lists);
        self.positions
            .view_overrides(view_id)
            .iter()
            .map(|position| &self.projections.view_overrides[*position])
    }

    pub fn provenance_logs(&self) -> &[ProvenanceLog] {
        note(LookUp::Lists);
        &self.projections.provenance_logs
    }

    /// The entries of the CAD Attribute files under `cad/`, file by file in the order of
    /// [`CadAttributeKind::ALL`] and in file order within a file. Entries without an `id`
    /// are left out.
    pub fn cad_attributes(&self) -> &[CadAttribute] {
        note(LookUp::Lists);
        &self.projections.cad_attributes
    }

    /// The Comment Threads under `comments/` (#383), by path. Records without an `id` are
    /// left out.
    pub fn comment_threads(&self) -> &[CommentThread] {
        note(LookUp::Lists);
        &self.projections.comment_threads
    }

    /// The Notes under `notes/` (#384), by path. Records without an `id` are left out.
    pub fn notes(&self) -> &[Note] {
        note(LookUp::Lists);
        &self.projections.notes
    }

    /// The Saved Views under `saved-views/` (#578), by path. Records without an `id` are left
    /// out.
    pub fn saved_views(&self) -> &[SavedView] {
        note(LookUp::Lists);
        &self.projections.saved_views
    }

    /// The Saved Views of the View `view_id`, by path.
    pub fn saved_views_of(&self, view_id: &str) -> impl Iterator<Item = &SavedView> {
        note(LookUp::Lists);
        self.positions
            .saved_views(view_id)
            .iter()
            .map(|position| &self.projections.saved_views[*position])
    }

    pub fn index(&self) -> &ProjectIndex {
        note(LookUp::Lists);
        &self.index
    }

    pub(crate) fn json_records(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.records()
            .iter()
            .filter(|record| record.classification().is_json())
    }

    pub(crate) fn asset_records(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.records_of_kind(ProjectRecordKind::Asset)
    }

    pub(crate) fn object_records(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.records_of_kind(ProjectRecordKind::Object)
    }

    pub(crate) fn view_records(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.records_of_kind(ProjectRecordKind::View)
    }

    pub(crate) fn annotation_object_records(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.records_of_kind(ProjectRecordKind::AnnotationObject)
    }

    pub(crate) fn view_override_records(&self) -> impl Iterator<Item = &ProjectRecord> {
        self.records_of_kind(ProjectRecordKind::ViewOverride)
    }

    fn records_of_kind(&self, kind: ProjectRecordKind) -> impl Iterator<Item = &ProjectRecord> {
        self.records()
            .iter()
            .filter(move |record| record.classification().kind == kind)
    }

    /// Resolves the first matching Storey projection, preserving collection order.
    pub fn first_storey(&self, id: &str) -> Option<&Storey> {
        note(LookUp::Storey(id));
        let position = self.positions.storeys(id).first()?;
        Some(&self.projections.storeys[*position])
    }

    /// The floor plan View of the Storey `storey_id` (#577), the first by path if several name
    /// it, which is a Validation Error; `None` for a Storey without one, as in a project from
    /// before.
    pub fn floor_plan_view(&self, storey_id: &str) -> Option<&View> {
        self.floor_plan_views(storey_id).next()
    }

    /// Every floor plan View that names the Storey `storey_id`, by path.
    pub(crate) fn floor_plan_views(&self, storey_id: &str) -> impl Iterator<Item = &View> {
        note(LookUp::Lists);
        self.positions
            .floor_plan_views(storey_id)
            .iter()
            .map(|position| &self.projections.views[*position])
    }

    /// Resolves the first matching CAD Attribute projection of any kind, preserving
    /// collection order.
    pub fn cad_attribute(&self, id: &str) -> Option<&CadAttribute> {
        self.cad_attributes_with_id(id).next()
    }

    /// Resolves the first matching CAD Attribute projection of `kind`, preserving collection
    /// order; an ID of another kind is none.
    pub fn cad_attribute_of(&self, kind: CadAttributeKind, id: &str) -> Option<&CadAttribute> {
        self.cad_attributes_with_id(id)
            .find(|attribute| attribute.kind == kind)
    }

    fn cad_attributes_with_id(&self, id: &str) -> impl Iterator<Item = &CadAttribute> {
        note(LookUp::CadAttribute(id));
        self.positions
            .cad_attributes(id)
            .iter()
            .map(|position| &self.projections.cad_attributes[*position])
    }

    /// Resolves the first matching 3D Object projection, preserving collection order.
    pub fn first_object(&self, id: &str) -> Option<&Object3d> {
        self.objects_with_id(id).next()
    }

    /// Resolves the last matching 3D Object projection, as validation historically does.
    pub fn last_object(&self, id: &str) -> Option<&Object3d> {
        self.objects_with_id(id).next_back()
    }

    /// The Project Record of the 3D Object `object` with its JSON, which it was read from.
    pub(crate) fn object_record(&self, object: &Object3d) -> Option<(&ProjectRecord, &Value)> {
        let record = self.record(object.record_path())?;
        Some((record, record.json()?))
    }

    /// Whether every 3D Object has an ID of its own; two with the same are a Validation Error.
    pub(crate) fn object_ids_are_unique(&self) -> bool {
        note(LookUp::Lists);
        self.positions.object_ids_are_unique()
    }

    /// The position in [`Self::objects`] of the 3D Object of the record at `path`.
    pub(crate) fn object_position_at(&self, path: &Path) -> Option<usize> {
        let objects = self.objects();
        let position = objects.partition_point(|object| object.record_path() < path);
        (objects.get(position)?.record_path() == path).then_some(position)
    }

    /// Every 3D Object projection with the ID `id`, in collection order; more than one only
    /// with a duplicate ID, which is a Validation Error.
    pub fn objects_with_id(&self, id: &str) -> impl DoubleEndedIterator<Item = &Object3d> {
        note(LookUp::Objects(id));
        self.positions
            .objects(id)
            .iter()
            .map(|position| &self.projections.objects[*position])
    }

    /// The 3D Objects that sit in one of `hosts` through `references.hostRef`, e.g. the
    /// windows and doors of a wall, each once and in collection order.
    pub fn objects_hosted_by<'h>(
        &self,
        hosts: impl IntoIterator<Item = &'h str>,
    ) -> impl Iterator<Item = &Object3d> {
        let positions: BTreeSet<usize> = hosts
            .into_iter()
            .inspect(|host| note(LookUp::HostedBy(host)))
            .flat_map(|host| self.positions.hosted_objects(host))
            .copied()
            .collect();
        positions
            .into_iter()
            .map(|position| &self.projections.objects[position])
    }

    /// The slabs with the Base Storey `storey_id` that may hold `point` in plan, in collection
    /// order: every one that does, and few others.
    pub(crate) fn slabs_near(
        &self,
        storey_id: &str,
        point: Point,
    ) -> impl Iterator<Item = &Object3d> {
        note(LookUp::Slabs(storey_id));
        self.positions
            .slabs_near(storey_id, point)
            .map(|position| &self.projections.objects[position])
    }

    /// Attributes a record only when its indexed entity is unique at that path.
    /// Ambiguous paths then fall back to the raw record's top-level ID, if present.
    pub(crate) fn project_entity_id_for_record_path(&self, path: &Path) -> Option<String> {
        note(LookUp::Lists);
        if let Some(id) = self.positions.only_entity(path) {
            return Some(id.to_string());
        }

        self.record(path)
            .and_then(ProjectRecord::json)
            .and_then(|json| string_field(json, "id"))
            .map(str::to_string)
    }
}

/// A Project Record as it was read. Its content never changes, so a clone shares it: a state
/// made from another one holds the same content of every record that did not change (#631).
#[derive(Debug, Clone)]
pub struct ProjectRecord(Arc<RecordContent>);

#[derive(Debug)]
struct RecordContent {
    classification: ProjectRecordClassification,
    relative_path: PathBuf,
    text: String,
    json: Option<Value>,
}

impl ProjectRecord {
    /// A record with the text `text` at `relative_path` (joined with `/`). JSON records are
    /// parsed here, so invalid JSON keeps its text and lacks only the parsed value.
    pub(crate) fn new(relative_path: PathBuf, text: String) -> Self {
        let json = if relative_path
            .extension()
            .and_then(|extension| extension.to_str())
            == Some("json")
        {
            serde_json::from_str(&text).ok()
        } else {
            None
        };

        Self(Arc::new(RecordContent {
            classification: ProjectRecordClassification::for_path(&relative_path),
            relative_path,
            text,
            json,
        }))
    }

    pub fn relative_path(&self) -> &Path {
        &self.0.relative_path
    }

    pub fn text(&self) -> &str {
        &self.0.text
    }

    pub fn json(&self) -> Option<&Value> {
        self.0.json.as_ref()
    }

    /// Whether this is the same record as `other`, by path and text.
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (self.0.text == other.0.text && self.0.relative_path == other.0.relative_path)
    }

    /// Whether it is the record of a 3D Object, as those of [`ProjectSnapshot::object_records`].
    pub(crate) fn is_object_record(&self) -> bool {
        self.classification().kind == ProjectRecordKind::Object
    }

    pub(crate) fn is_main_object_record(&self) -> bool {
        self.classification().is_main_object
    }

    fn classification(&self) -> ProjectRecordClassification {
        self.0.classification
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ProjectRecordClassification {
    kind: ProjectRecordKind,
    is_main_object: bool,
    is_json: bool,
}

impl ProjectRecordClassification {
    fn for_path(path: &Path) -> Self {
        Self {
            kind: project_record_kind(path),
            is_main_object: is_main_object_record_path(path),
            is_json: path.extension().and_then(|extension| extension.to_str()) == Some("json"),
        }
    }

    fn is_json(self) -> bool {
        self.is_json
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProjectRecordKind {
    Other,
    Asset,
    Object,
    View,
    AnnotationObject,
    ViewOverride,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectMetadata {
    id: String,
    name: String,
    record_path: PathBuf,
}

impl ProjectMetadata {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Storey {
    id: String,
    name: String,
    elevation: f64,
    height: f64,
    record_path: PathBuf,
}

impl Storey {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn elevation(&self) -> f64 {
        self.elevation
    }

    /// Storey height in metres: the distance to the next Storey above, free for the top
    /// one. Without a numeric `height` in `storeys.json`, as in projects from before it, it
    /// is derived: the distance to the next Storey in the file, rounded to 1e-9 m, or
    /// [`DEFAULT_STOREY_HEIGHT`] for the top one.
    pub fn height(&self) -> f64 {
        self.height
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    id: String,
    name: Option<String>,
    record_path: PathBuf,
}

impl Asset {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Object3d {
    id: String,
    kind: ComponentKind,
    role: String,
    name: Option<String>,
    record_path: PathBuf,
    storey_references: Vec<String>,
    host_reference: Option<String>,
    asset_references: Vec<String>,
}

impl Object3d {
    pub fn id(&self) -> &str {
        &self.id
    }

    /// The text of the field `type` of its record, for messages; rules ask
    /// [`Object3d::kind`].
    pub fn object_type(&self) -> &str {
        self.kind.record_text()
    }

    /// The Component Kind, read from the field `type` of its record when the project loaded.
    pub fn kind(&self) -> &ComponentKind {
        &self.kind
    }

    pub fn role(&self) -> &str {
        &self.role
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    pub fn storey_references(&self) -> &[String] {
        &self.storey_references
    }

    pub fn host_reference(&self) -> Option<&str> {
        self.host_reference.as_deref()
    }

    pub fn asset_references(&self) -> &[String] {
        &self.asset_references
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    id: String,
    view_type: String,
    name: Option<String>,
    record_path: PathBuf,
    storey_reference: Option<String>,
    dependency_references: Vec<String>,
}

impl View {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn view_type(&self) -> &str {
        &self.view_type
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// The Storey a floor plan View shows, its `storeyRef` (#577); `None` for a View without
    /// one, such as one in the old format.
    pub fn storey_reference(&self) -> Option<&str> {
        self.storey_reference.as_deref()
    }

    pub fn dependency_references(&self) -> &[String] {
        &self.dependency_references
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotationObject {
    id: String,
    annotation_type: String,
    record_path: PathBuf,
    view_reference: Option<String>,
    related_object_reference: Option<String>,
}

impl AnnotationObject {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn annotation_type(&self) -> &str {
        &self.annotation_type
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    pub fn view_reference(&self) -> Option<&str> {
        self.view_reference.as_deref()
    }

    pub fn related_object_reference(&self) -> Option<&str> {
        self.related_object_reference.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewOverride {
    id: String,
    override_type: String,
    record_path: PathBuf,
    view_reference: Option<String>,
    related_object_reference: Option<String>,
    appearance: Appearance,
}

impl ViewOverride {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn override_type(&self) -> &str {
        &self.override_type
    }

    /// The ID of the View it lies under, that of the folder `views/<view-id>/`; empty for a
    /// folder name that is no text.
    pub fn view_id(&self) -> &str {
        self.record_path
            .components()
            .nth(1)
            .and_then(|folder| folder.as_os_str().to_str())
            .unwrap_or_default()
    }

    /// How it draws its component (#591), its `parameters`.
    pub fn appearance(&self) -> &Appearance {
        &self.appearance
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    pub fn view_reference(&self) -> Option<&str> {
        self.view_reference.as_deref()
    }

    pub fn related_object_reference(&self) -> Option<&str> {
        self.related_object_reference.as_deref()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProvenanceLog {
    record_path: PathBuf,
    entry_count: usize,
    entries: Vec<ProvenanceEntry>,
    invalid_lines: Vec<InvalidProvenanceLine>,
}

impl ProvenanceLog {
    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// The number of nonblank lines.
    pub fn entry_count(&self) -> usize {
        self.entry_count
    }

    /// The lines of a Provenance Log of the AI (`provenance/ai/`, #227) that are valid
    /// entries, in their order; none for any other Provenance Log, which stays free-form.
    pub fn entries(&self) -> &[ProvenanceEntry] {
        &self.entries
    }

    /// The lines of a Provenance Log of the AI that are no valid entry; each is a Validation
    /// Warning.
    pub fn invalid_lines(&self) -> &[InvalidProvenanceLine] {
        &self.invalid_lines
    }
}

/// One entry of a CAD Attribute file under `cad/`, e.g. a Layer in `cad/layers.json`.
#[derive(Debug, Clone, PartialEq)]
pub struct CadAttribute {
    id: String,
    kind: CadAttributeKind,
    name: String,
    record_path: PathBuf,
    json: Value,
}

impl CadAttribute {
    /// `json` as an entry of `kind` in the file at `record_path`; `None` without an `id`.
    pub(crate) fn of(kind: CadAttributeKind, record_path: PathBuf, json: Value) -> Option<Self> {
        Some(Self {
            id: string_field(&json, "id")?.to_string(),
            kind,
            name: string_field(&json, "name").unwrap_or("").to_string(),
            record_path,
            json,
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn kind(&self) -> CadAttributeKind {
        self.kind
    }

    /// `name` of the entry; empty if it has none.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// The entry as it stands in its file.
    pub fn json(&self) -> &Value {
        &self.json
    }

    /// Whether the entry is for the use `use_with`, one of [`CadAttributeKind::uses`]
    /// (#181): its list `useWith` names it, and an entry without the list is for every use.
    pub fn is_used_with(&self, use_with: &str) -> bool {
        crate::cad_attributes::lists_use(self.json.get("useWith"), use_with)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectIndex {
    entities: BTreeMap<String, ProjectIndexEntry>,
}

impl ProjectIndex {
    fn build(projections: &Projections) -> Self {
        let Projections {
            project_metadata,
            storeys,
            assets,
            objects,
            views,
            annotation_objects,
            view_overrides,
            provenance_logs: _,
            cad_attributes,
            comment_threads,
            notes,
            saved_views,
        } = projections;
        let mut entities = BTreeMap::new();

        if let Some(project_metadata) = &**project_metadata {
            entities.insert(
                project_metadata.id.clone(),
                ProjectIndexEntry {
                    id: project_metadata.id.clone(),
                    kind: EntityKind::Project,
                    record_path: project_metadata.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: Vec::new(),
                },
            );
        }

        for storey in storeys.iter() {
            entities.insert(
                storey.id.clone(),
                ProjectIndexEntry {
                    id: storey.id.clone(),
                    kind: EntityKind::Storey,
                    record_path: storey.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: Vec::new(),
                },
            );
        }

        for asset in assets.iter() {
            entities.insert(
                asset.id.clone(),
                ProjectIndexEntry {
                    id: asset.id.clone(),
                    kind: EntityKind::Asset,
                    record_path: asset.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: Vec::new(),
                },
            );
        }

        for object in objects.iter() {
            entities.insert(
                object.id.clone(),
                ProjectIndexEntry {
                    id: object.id.clone(),
                    kind: EntityKind::Object3d,
                    record_path: object.record_path.clone(),
                    storey_references: object.storey_references.clone(),
                    host_reference: object.host_reference.clone(),
                    asset_references: object.asset_references.clone(),
                    view_reference: None,
                    dependency_references: Vec::new(),
                },
            );
        }

        for view in views.iter() {
            entities.insert(
                view.id.clone(),
                ProjectIndexEntry {
                    id: view.id.clone(),
                    kind: EntityKind::View,
                    record_path: view.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: view.dependency_references.clone(),
                },
            );
        }

        for annotation_object in annotation_objects.iter() {
            entities.insert(
                annotation_object.id.clone(),
                ProjectIndexEntry {
                    id: annotation_object.id.clone(),
                    kind: EntityKind::AnnotationObject,
                    record_path: annotation_object.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: annotation_object.view_reference.clone(),
                    dependency_references: annotation_object
                        .related_object_reference
                        .iter()
                        .cloned()
                        .collect(),
                },
            );
        }

        for view_override in view_overrides.iter() {
            entities.insert(
                view_override.id.clone(),
                ProjectIndexEntry {
                    id: view_override.id.clone(),
                    kind: EntityKind::ViewOverride,
                    record_path: view_override.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: view_override.view_reference.clone(),
                    dependency_references: view_override
                        .related_object_reference
                        .iter()
                        .cloned()
                        .collect(),
                },
            );
        }

        for cad_attribute in cad_attributes.iter() {
            entities.insert(
                cad_attribute.id.clone(),
                ProjectIndexEntry {
                    id: cad_attribute.id.clone(),
                    kind: EntityKind::CadAttribute(cad_attribute.kind),
                    record_path: cad_attribute.record_path.clone(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: Vec::new(),
                },
            );
        }

        for thread in comment_threads.iter() {
            entities.insert(
                thread.id().to_string(),
                ProjectIndexEntry {
                    id: thread.id().to_string(),
                    kind: EntityKind::CommentThread,
                    record_path: thread.record_path().to_path_buf(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: thread.object_refs().to_vec(),
                },
            );
        }

        for note in notes.iter() {
            entities.insert(
                note.id().to_string(),
                ProjectIndexEntry {
                    id: note.id().to_string(),
                    kind: EntityKind::Note,
                    record_path: note.record_path().to_path_buf(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: None,
                    dependency_references: Vec::new(),
                },
            );
        }

        for saved_view in saved_views.iter() {
            entities.insert(
                saved_view.id().to_string(),
                ProjectIndexEntry {
                    id: saved_view.id().to_string(),
                    kind: EntityKind::SavedView,
                    record_path: saved_view.record_path().to_path_buf(),
                    storey_references: Vec::new(),
                    host_reference: None,
                    asset_references: Vec::new(),
                    view_reference: saved_view.view_reference().map(str::to_string),
                    dependency_references: Vec::new(),
                },
            );
        }

        Self { entities }
    }

    pub fn entity(&self, id: &str) -> Option<&ProjectIndexEntry> {
        self.entities.get(id)
    }

    pub fn entities(&self) -> impl Iterator<Item = &ProjectIndexEntry> {
        self.entities.values()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectIndexEntry {
    id: String,
    kind: EntityKind,
    record_path: PathBuf,
    storey_references: Vec<String>,
    host_reference: Option<String>,
    asset_references: Vec<String>,
    view_reference: Option<String>,
    dependency_references: Vec<String>,
}

impl ProjectIndexEntry {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn kind(&self) -> EntityKind {
        self.kind
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    pub fn storey_references(&self) -> &[String] {
        &self.storey_references
    }

    pub fn host_reference(&self) -> Option<&str> {
        self.host_reference.as_deref()
    }

    pub fn asset_references(&self) -> &[String] {
        &self.asset_references
    }

    pub fn view_reference(&self) -> Option<&str> {
        self.view_reference.as_deref()
    }

    pub fn dependency_references(&self) -> &[String] {
        &self.dependency_references
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntityKind {
    Project,
    Storey,
    Asset,
    Object3d,
    View,
    AnnotationObject,
    ViewOverride,
    /// An entry of a CAD Attribute file under `cad/`.
    CadAttribute(CadAttributeKind),
    /// A Comment Thread under `comments/` (#383).
    CommentThread,
    /// A Note under `notes/` (#384).
    Note,
    /// A Saved View under `saved-views/` (#578).
    SavedView,
}

impl EntityKind {
    pub fn label(self) -> &'static str {
        match self {
            EntityKind::CadAttribute(kind) => kind.label(),
            EntityKind::Project => "Project",
            EntityKind::Storey => "Storey",
            EntityKind::Asset => "Asset",
            EntityKind::Object3d => "3D Object",
            EntityKind::View => "View",
            EntityKind::AnnotationObject => "Annotation Object",
            EntityKind::ViewOverride => "View Override",
            EntityKind::CommentThread => "Comment Thread",
            EntityKind::Note => "Note",
            EntityKind::SavedView => "Saved View",
        }
    }
}

#[derive(Debug)]
pub enum ProjectKernelError {
    NotDirectory {
        path: PathBuf,
    },
    ReadPath {
        path: PathBuf,
        source: io::Error,
    },
    DirectoryNotEmpty {
        path: PathBuf,
    },
    WritePath {
        path: PathBuf,
        source: io::Error,
    },
    /// A record to restore does not have the expected text on disk, so it was changed
    /// outside the kernel; nothing was written. `path` is relative to the project folder,
    /// joined with `/`.
    RestoreConflict {
        path: PathBuf,
    },
    /// The change cannot be applied as given, e.g. it names an unknown ID or a record it may
    /// not touch; it was not validated and nothing was written. `reason` says why, naming
    /// the ID or path.
    InvalidChange {
        reason: String,
    },
    /// The change is refused for a reason the user can act on, e.g. „Aus Branch übernehmen“ of
    /// a window whose wall the current branch lacks (#389); `message` is meant for the user,
    /// in German, and shown as it is, without the prefix of an invalid change. Nothing was
    /// written.
    Refused {
        message: String,
    },
    /// The criteria of „nach Kriterien auswählen“ are invalid (see
    /// [`crate::select_by_criteria`]); `reason` names the criterion by its position from 1
    /// and says what is wrong with it.
    InvalidCriteria {
        reason: String,
    },
}

impl ProjectKernelError {
    /// [`ProjectKernelError::InvalidChange`] with `reason`.
    pub(crate) fn invalid_change(reason: impl Into<String>) -> Self {
        ProjectKernelError::InvalidChange {
            reason: reason.into(),
        }
    }
}

impl fmt::Display for ProjectKernelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProjectKernelError::NotDirectory { path } => {
                write!(formatter, "{} is not a project directory", path.display())
            }
            ProjectKernelError::ReadPath { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            ProjectKernelError::DirectoryNotEmpty { path } => {
                write!(formatter, "{} is not an empty directory", path.display())
            }
            ProjectKernelError::WritePath { path, source } => {
                write!(formatter, "could not write {}: {source}", path.display())
            }
            ProjectKernelError::RestoreConflict { path } => write!(
                formatter,
                "could not restore {}: it was changed since",
                format_project_record_path(path)
            ),
            ProjectKernelError::InvalidChange { reason } => {
                write!(formatter, "invalid change: {reason}")
            }
            ProjectKernelError::InvalidCriteria { reason } => {
                write!(formatter, "invalid criteria: {reason}")
            }
            ProjectKernelError::Refused { message } => formatter.write_str(message),
        }
    }
}

impl Error for ProjectKernelError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            ProjectKernelError::NotDirectory { .. }
            | ProjectKernelError::DirectoryNotEmpty { .. }
            | ProjectKernelError::RestoreConflict { .. }
            | ProjectKernelError::InvalidChange { .. }
            | ProjectKernelError::InvalidCriteria { .. }
            | ProjectKernelError::Refused { .. } => None,
            ProjectKernelError::ReadPath { source, .. }
            | ProjectKernelError::WritePath { source, .. } => Some(source),
        }
    }
}

/// `Ok` if `path` is a folder: [`ProjectKernelError::ReadPath`] if it cannot be read, e.g.
/// because it does not exist, [`ProjectKernelError::NotDirectory`] if it is something else.
pub(crate) fn require_directory(path: &Path) -> Result<(), ProjectKernelError> {
    let metadata = fs::metadata(path).map_err(|source| ProjectKernelError::ReadPath {
        path: path.to_path_buf(),
        source,
    })?;
    if metadata.is_dir() {
        Ok(())
    } else {
        Err(ProjectKernelError::NotDirectory {
            path: path.to_path_buf(),
        })
    }
}

/// Path of the record of the project with its Project Settings, relative to the project folder.
pub(crate) const PROJECT_RECORD: &str = "project.json";

/// Path of the Storey collection, relative to the project folder.
pub(crate) const STOREYS_RECORD: &str = "storeys.json";

/// The file name of the record of a Block in its folder.
pub(crate) const BLOCK_RECORD: &str = "object.json";

/// Path of the record of the Block `block_id`, relative to the project folder:
/// `objects/<block_id>/object.json`.
pub(crate) fn block_record_path(block_id: &str) -> PathBuf {
    block_folder_path(block_id, BLOCK_RECORD)
}

/// Path of the file `file_name` in the folder of the Block `block_id`, relative to the
/// project folder: `objects/<block_id>/<file_name>`, e.g. a Subblock of it at any depth,
/// which lie flat beside the record of the Block.
pub(crate) fn block_folder_path(block_id: &str, file_name: &str) -> PathBuf {
    PathBuf::from(format!("objects/{block_id}/{file_name}"))
}

/// The file name of the Subblock `id`, whose record lies or lay at `path`: it keeps its own, but
/// `<id>.json` for a component that was a Block, whose record is an `object.json`.
pub(crate) fn subblock_file_name(id: &str, path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name != BLOCK_RECORD)
        .unwrap_or_else(|| format!("{id}.json"))
}

/// Storey height of the top Storey without a `height`, and of the ground Storey of a new
/// project, in metres.
pub(crate) const DEFAULT_STOREY_HEIGHT: f64 = 3.0;

/// Folders without Project Records, skipped at any depth while loading: `.cache/`
/// holds derived outputs, `.git/` the Git repository that every project is.
const SKIPPED_DIRECTORIES: &[&str] = &[".cache", ".git"];

/// The folder of the JSON Schemas of the Agent-Doku (#288) in the project folder, skipped
/// there only while loading: the schemas are no Project Records.
pub const AGENT_SCHEMA_FOLDER: &str = "schema";

/// Whether [`load_project`] reads the file `relative_path` (joined with `/`) of a project folder,
/// e.g. of a commit that is in no folder.
pub fn is_project_record(relative_path: &str) -> bool {
    let path = Path::new(relative_path);
    let mut folders = path.parent().into_iter().flat_map(Path::iter).enumerate();
    !folders.any(|(depth, name)| is_skipped_directory(name, depth == 0))
        && is_project_record_path(path)
}

/// Whether loading skips a folder of the name `name`, `in_project_folder` directly or below.
fn is_skipped_directory(name: &OsStr, in_project_folder: bool) -> bool {
    (in_project_folder && name == AGENT_SCHEMA_FOLDER)
        || SKIPPED_DIRECTORIES.iter().any(|skipped| name == *skipped)
}

/// Hands every file in the project folder `root` that is a Project Record to `visit`, in no
/// particular order: the files [`load_project`] reads.
fn visit_record_files(
    root: &Path,
    visit: &mut dyn FnMut(&Path) -> Result<(), ProjectKernelError>,
) -> Result<(), ProjectKernelError> {
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let found = record_files_in(root, &folder)?;
        for file in &found.files {
            visit(&file.path())?;
        }
        folders.extend(found.folders);
    }
    Ok(())
}

/// What is in one folder of a project folder.
pub(crate) struct FolderContent {
    /// The files that are Project Records.
    pub(crate) files: Vec<fs::DirEntry>,
    /// The folders in it that may have Project Records.
    pub(crate) folders: Vec<PathBuf>,
}

/// The Project Records in the folder `folder` of the project folder `root`, without those in
/// the folders below it.
pub(crate) fn record_files_in(
    root: &Path,
    folder: &Path,
) -> Result<FolderContent, ProjectKernelError> {
    let mut content = FolderContent {
        files: Vec::new(),
        folders: Vec::new(),
    };
    for entry in fs::read_dir(folder).map_err(read_path_error(root, folder))? {
        let entry = entry.map_err(read_path_error(root, folder))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(read_path_error(root, &path))?;
        if file_type.is_dir() {
            if !is_skipped_directory(&entry.file_name(), folder == root) {
                content.folders.push(path);
            }
        } else if is_project_record_path(&path) {
            content.files.push(entry);
        }
    }
    Ok(content)
}

/// The Agent-Doku in the project folder (#288), no Project Record and not merged: it stays
/// as the target of a merge has it.
const AGENT_GUIDE_FILE: &str = "AGENTS.md";

/// The files of the project folder `source` that are no Project Records, by their path
/// relative to it (joined with `/`), with their bytes, e.g. a `notizen.txt` for the merge
/// (#370): every file [`load_project`] does not read, without `.cache/`, `.git/`, the JSON
/// Schemas and the Agent-Doku `AGENTS.md`.
pub fn load_other_files(
    source: impl AsRef<Path>,
) -> Result<BTreeMap<PathBuf, Vec<u8>>, ProjectKernelError> {
    let root = source.as_ref().to_path_buf();
    require_directory(&root)?;
    let mut files = BTreeMap::new();
    collect_other_files(&root, &root, &mut files)?;
    Ok(files)
}

fn collect_other_files(
    root: &Path,
    current: &Path,
    files: &mut BTreeMap<PathBuf, Vec<u8>>,
) -> Result<(), ProjectKernelError> {
    for entry in fs::read_dir(current).map_err(read_path_error(root, current))? {
        let entry = entry.map_err(read_path_error(root, current))?;
        let path = entry.path();
        let file_type = entry.file_type().map_err(read_path_error(root, &path))?;
        let file_name = entry.file_name();
        if file_type.is_dir() {
            if !is_skipped_directory(&file_name, current == root) {
                collect_other_files(root, &path, files)?;
            }
            continue;
        }
        let guide = current == root && file_name == AGENT_GUIDE_FILE;
        if !guide && !is_project_record_path(&path) {
            let bytes = fs::read(&path).map_err(read_path_error(root, &path))?;
            files.insert(project_relative_path(root, &path), bytes);
        }
    }
    Ok(())
}

/// Path of a file or folder relative to the project folder, joined with `/` on
/// every operating system, so record paths in projections, the Project Index,
/// diagnostics and Change Entries are identical on Windows and Linux.
pub(crate) fn project_relative_path(root: &Path, path: &Path) -> PathBuf {
    match path.strip_prefix(root) {
        Ok(relative_path) => PathBuf::from(format_project_record_path(relative_path)),
        Err(_) => path.to_path_buf(),
    }
}

/// Absolute path for messages: the project folder keeps the operating system's
/// form, the part inside the project is joined with `/`.
fn displayed_project_path(root: &Path, path: &Path) -> PathBuf {
    if path == root {
        return root.to_path_buf();
    }
    root.join(project_relative_path(root, path))
}

/// `map_err` adapter for a failed read inside the project: the `ReadPath` error
/// names the path as [`displayed_project_path`] shows it.
pub(crate) fn read_path_error(
    root: &Path,
    path: &Path,
) -> impl FnOnce(io::Error) -> ProjectKernelError {
    move |source| ProjectKernelError::ReadPath {
        path: displayed_project_path(root, path),
        source,
    }
}

fn is_project_record_path(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("json" | "jsonl")
    )
}

fn parse_project_metadata(records: &[ProjectRecord]) -> Option<ProjectMetadata> {
    let record = record_by_path(records, PROJECT_RECORD)?;
    let json = record.json()?;

    Some(ProjectMetadata {
        id: string_field(json, "id")?.to_string(),
        name: string_field(json, "name").unwrap_or("").to_string(),
        record_path: record.relative_path().to_path_buf(),
    })
}

fn parse_storeys(records: &[ProjectRecord]) -> Vec<Storey> {
    let Some(record) = record_by_path(records, STOREYS_RECORD) else {
        return Vec::new();
    };
    let Some(storeys) = record
        .json()
        .and_then(|json| json.get("storeys"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    let elevations = storeys
        .iter()
        .map(|storey| storey.get("elevation").and_then(Value::as_f64))
        .collect::<Vec<_>>();
    storeys
        .iter()
        .enumerate()
        .filter_map(|(index, storey)| {
            let elevation = elevations[index].unwrap_or_default();
            let height = storey
                .get("height")
                .and_then(Value::as_f64)
                .unwrap_or_else(|| {
                    elevations[index + 1..]
                        .iter()
                        .flatten()
                        .next()
                        .map_or(DEFAULT_STOREY_HEIGHT, |next| {
                            round_coordinate(next - elevation)
                        })
                });
            Some(Storey {
                id: string_field(storey, "id")?.to_string(),
                name: string_field(storey, "name").unwrap_or("").to_string(),
                elevation,
                height,
                record_path: record.relative_path().to_path_buf(),
            })
        })
        .collect()
}

fn parse_assets(records: &[ProjectRecord]) -> Vec<Asset> {
    records
        .iter()
        .filter(|record| is_asset_record_path(record.relative_path()))
        .filter_map(|record| {
            let json = record.json()?;
            Some(Asset {
                id: string_field(json, "id")?.to_string(),
                name: string_field(json, "name").map(str::to_string),
                record_path: record.relative_path().to_path_buf(),
            })
        })
        .collect()
}

fn parse_objects(records: &[ProjectRecord]) -> Vec<Object3d> {
    records
        .iter()
        .filter(|record| is_object_record_path(record.relative_path()))
        .filter_map(|record| {
            let json = record.json()?;
            let kind = ComponentKind::of_record(json);
            Some(Object3d {
                id: string_field(json, "id")?.to_string(),
                role: string_field(json, "role").unwrap_or("").to_string(),
                name: string_field(json, "name").map(str::to_string),
                record_path: record.relative_path().to_path_buf(),
                storey_references: storey_references(json),
                host_reference: object_host_reference(json).map(str::to_string),
                asset_references: component_module(&kind)
                    .map(|module| module.asset_references(json))
                    .unwrap_or_default(),
                kind,
            })
        })
        .collect()
}

fn parse_views(records: &[ProjectRecord]) -> Vec<View> {
    records
        .iter()
        .filter(|record| is_view_record_path(record.relative_path()))
        .filter_map(|record| {
            let json = record.json()?;
            Some(View {
                id: string_field(json, "id")?.to_string(),
                view_type: string_field(json, "viewType").unwrap_or("").to_string(),
                name: string_field(json, "name").map(str::to_string),
                record_path: record.relative_path().to_path_buf(),
                storey_reference: string_field(json, "storeyRef").map(str::to_string),
                dependency_references: view_dependency_references(json),
            })
        })
        .collect()
}

fn parse_annotation_objects(records: &[ProjectRecord]) -> Vec<AnnotationObject> {
    records
        .iter()
        .filter(|record| is_annotation_object_record_path(record.relative_path()))
        .filter_map(|record| {
            let json = record.json()?;
            Some(AnnotationObject {
                id: string_field(json, "id")?.to_string(),
                annotation_type: string_field(json, "annotationType")
                    .unwrap_or("")
                    .to_string(),
                record_path: record.relative_path().to_path_buf(),
                view_reference: view_reference(json).map(str::to_string),
                related_object_reference: documentation_object_reference(json).map(str::to_string),
            })
        })
        .collect()
}

fn parse_view_overrides(records: &[ProjectRecord]) -> Vec<ViewOverride> {
    records
        .iter()
        .filter(|record| is_view_override_record_path(record.relative_path()))
        .filter_map(|record| {
            let json = record.json()?;
            Some(ViewOverride {
                id: string_field(json, "id")?.to_string(),
                override_type: string_field(json, "overrideType").unwrap_or("").to_string(),
                record_path: record.relative_path().to_path_buf(),
                view_reference: view_reference(json).map(str::to_string),
                related_object_reference: documentation_object_reference(json).map(str::to_string),
                appearance: json
                    .get("parameters")
                    .map(Appearance::of_override)
                    .unwrap_or_default(),
            })
        })
        .collect()
}

fn parse_provenance_logs(records: &[ProjectRecord]) -> Vec<ProvenanceLog> {
    records
        .iter()
        .filter(|record| is_provenance_log_record_path(record.relative_path()))
        .map(|record| {
            let (entries, invalid_lines) = if provenance::is_ai_log_path(record.relative_path()) {
                provenance::read_lines(record.text())
            } else {
                (Vec::new(), Vec::new())
            };
            ProvenanceLog {
                record_path: record.relative_path().to_path_buf(),
                entry_count: record
                    .text()
                    .lines()
                    .filter(|line| !line.trim().is_empty())
                    .count(),
                entries,
                invalid_lines,
            }
        })
        .collect()
}

fn parse_cad_attributes(records: &[ProjectRecord]) -> Vec<CadAttribute> {
    CadAttributeKind::ALL
        .into_iter()
        .filter_map(|kind| Some((kind, record_by_path(records, kind.record_path())?)))
        .flat_map(|(kind, record)| {
            cad_entries(record)
                .iter()
                .filter_map(move |entry| {
                    CadAttribute::of(kind, record.relative_path().to_path_buf(), entry.clone())
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// The `entries` of a CAD Attribute file; none if it has no such array.
pub(crate) fn cad_entries(record: &ProjectRecord) -> &[Value] {
    record
        .json()
        .and_then(|json| json.get("entries"))
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// The record at `relative_path` of `records`, which are in the order of their paths.
fn record_by_path<'a>(
    records: &'a [ProjectRecord],
    relative_path: &str,
) -> Option<&'a ProjectRecord> {
    let relative_path = Path::new(relative_path);
    let position = records.partition_point(|record| record.relative_path() < relative_path);
    records
        .get(position)
        .filter(|record| record.relative_path() == relative_path)
}

pub(crate) fn string_field<'a>(json: &'a Value, field_name: &str) -> Option<&'a str> {
    json.get(field_name).and_then(Value::as_str)
}

fn storey_references(json: &Value) -> Vec<String> {
    let Some(references) = json.get("references") else {
        return Vec::new();
    };

    ["baseStorey", "topStorey"]
        .into_iter()
        .filter_map(|field_name| string_field(references, field_name).map(str::to_string))
        .collect()
}

/// The JSON of the record of the 3D Object `id` of `snapshot`.
pub(crate) fn object_json<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s Value> {
    let object = snapshot.first_object(id)?;
    snapshot.record(object.record_path())?.json()
}

pub(crate) fn object_host_reference(json: &Value) -> Option<&str> {
    json.get("references")
        .and_then(|references| string_field(references, "hostRef"))
}

fn view_dependency_references(json: &Value) -> Vec<String> {
    let mut references = Vec::new();

    references.extend(string_field(json, "storeyRef").map(str::to_string));
    if let Some(dependencies) = json.get("dependencies") {
        references.extend(string_array_field(dependencies, "storeyRefs"));
        references.extend(string_array_field(dependencies, "objectRefs"));
    }

    if let Some(filters) = json.get("filters") {
        references.extend(string_array_field(filters, "includeObjectRefs"));
        references.extend(string_array_field(filters, "excludeObjectRefs"));
    }

    deduplicate_preserving_order(references)
}

fn string_array_field(json: &Value, field_name: &str) -> Vec<String> {
    json.get(field_name)
        .and_then(Value::as_array)
        .map(|values| {
            values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn deduplicate_preserving_order(values: Vec<String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    let mut deduplicated = Vec::new();

    for value in values {
        if seen.insert(value.clone()) {
            deduplicated.push(value);
        }
    }

    deduplicated
}

fn view_reference(json: &Value) -> Option<&str> {
    json.get("references")
        .and_then(|references| string_field(references, "viewRef"))
}

pub(crate) fn documentation_object_reference(json: &Value) -> Option<&str> {
    json.get("references").and_then(|references| {
        string_field(references, "relatedObjectRef")
            .or_else(|| string_field(references, "targetObjectRef"))
    })
}

pub(crate) struct ViewObjectReferenceGroups {
    dependency_objects: Vec<String>,
    dependency_storeys: Vec<String>,
    included_objects: Vec<String>,
    excluded_objects: Vec<String>,
}

impl ViewObjectReferenceGroups {
    pub(crate) fn dependency_objects(&self) -> &[String] {
        &self.dependency_objects
    }

    pub(crate) fn dependency_storeys(&self) -> &[String] {
        &self.dependency_storeys
    }

    pub(crate) fn included_objects(&self) -> &[String] {
        &self.included_objects
    }

    pub(crate) fn excluded_objects(&self) -> &[String] {
        &self.excluded_objects
    }
}

pub(crate) fn view_object_reference_groups(view_json: &Value) -> ViewObjectReferenceGroups {
    let dependencies = view_json.get("dependencies");
    let filters = view_json.get("filters");

    ViewObjectReferenceGroups {
        dependency_objects: dependencies
            .map(|value| string_array_field(value, "objectRefs"))
            .unwrap_or_default(),
        dependency_storeys: string_field(view_json, "storeyRef")
            .map(str::to_string)
            .into_iter()
            .chain(
                dependencies
                    .map(|value| string_array_field(value, "storeyRefs"))
                    .unwrap_or_default(),
            )
            .collect(),
        included_objects: filters
            .map(|value| string_array_field(value, "includeObjectRefs"))
            .unwrap_or_default(),
        excluded_objects: filters
            .map(|value| string_array_field(value, "excludeObjectRefs"))
            .unwrap_or_default(),
    }
}

fn is_object_record_path(path: &Path) -> bool {
    path.starts_with("objects")
        && path.extension().and_then(|extension| extension.to_str()) == Some("json")
        && path.components().count() == 3
}

fn is_main_object_record_path(path: &Path) -> bool {
    is_object_record_path(path) && path.ends_with("object.json")
}

fn is_asset_record_path(path: &Path) -> bool {
    path.starts_with("assets")
        && path.ends_with("asset.json")
        && path.extension().and_then(|extension| extension.to_str()) == Some("json")
        && path.components().count() == 3
}

pub(crate) fn is_view_record_path(path: &Path) -> bool {
    path.starts_with("views")
        && path.ends_with("view.json")
        && path.extension().and_then(|extension| extension.to_str()) == Some("json")
        && path.components().count() == 3
}

fn is_annotation_object_record_path(path: &Path) -> bool {
    path.starts_with("views")
        && path.extension().and_then(|extension| extension.to_str()) == Some("json")
        && path.components().count() == 4
        && path
            .components()
            .nth(2)
            .and_then(|component| component.as_os_str().to_str())
            == Some("annotations")
}

pub(crate) fn is_view_override_record_path(path: &Path) -> bool {
    path.starts_with("views")
        && path.extension().and_then(|extension| extension.to_str()) == Some("json")
        && path.components().count() == 4
        && path
            .components()
            .nth(2)
            .and_then(|component| component.as_os_str().to_str())
            == Some("overrides")
}

fn is_provenance_log_record_path(path: &Path) -> bool {
    path == Path::new("provenance.jsonl")
        || (path.starts_with("provenance")
            && path.extension().and_then(|extension| extension.to_str()) == Some("jsonl"))
}

fn project_record_kind(path: &Path) -> ProjectRecordKind {
    if is_asset_record_path(path) {
        ProjectRecordKind::Asset
    } else if is_object_record_path(path) {
        ProjectRecordKind::Object
    } else if is_view_record_path(path) {
        ProjectRecordKind::View
    } else if is_annotation_object_record_path(path) {
        ProjectRecordKind::AnnotationObject
    } else if is_view_override_record_path(path) {
        ProjectRecordKind::ViewOverride
    } else {
        ProjectRecordKind::Other
    }
}
