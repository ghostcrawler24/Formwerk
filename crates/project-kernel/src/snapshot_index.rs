//! Where in the lists of a [`ProjectSnapshot`](crate::ProjectSnapshot) a record, a Storey, a
//! 3D Object, a floor plan View or a CAD Attribute stands (#495), so that a lookup by path or
//! ID does not walk through them. The lists keep the order of the project; the index holds
//! positions in them.
//!
//! An ID may stand at several positions, which is a Validation Error but no reason not to
//! load: the index keeps them all, in the order of the list, so the first and the last stay
//! apart. It is built where the lists are ([`SnapshotIndex::build`] in
//! `ProjectSnapshot::from_records`) and neither changes after that, so it always fits them.
//! It is never written to the project.

use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use crate::floor_plan_view::is_floor_plan;
use crate::representation::{CadAttribute, Object3d, ProjectIndex, ProjectRecord, Storey, View};

#[derive(Debug)]
pub(crate) struct SnapshotIndex {
    records: Positions<PathBuf>,
    storeys: Positions<String>,
    objects: Positions<String>,
    /// The 3D Objects by the ID in their `references.hostRef`.
    hosted_objects: Positions<String>,
    /// The floor plan Views by the ID in their `storeyRef` (#577).
    floor_plan_views: Positions<String>,
    cad_attributes: Positions<String>,
    /// The ID of the one Project Entity of the Project Index in the record at a path; `None`
    /// for a record with several.
    only_entities: HashMap<PathBuf, Option<String>>,
}

impl SnapshotIndex {
    pub(crate) fn build(
        records: &[ProjectRecord],
        storeys: &[Storey],
        objects: &[Object3d],
        views: &[View],
        cad_attributes: &[CadAttribute],
        project_index: &ProjectIndex,
    ) -> Self {
        let mut only_entities = HashMap::new();
        for entity in project_index.entities() {
            only_entities
                .entry(entity.record_path().to_path_buf())
                .and_modify(|only| *only = None)
                .or_insert_with(|| Some(entity.id().to_string()));
        }
        Self {
            records: Positions::of(
                records
                    .iter()
                    .map(|record| Some(record.relative_path().to_path_buf())),
            ),
            storeys: Positions::of(storeys.iter().map(|storey| Some(storey.id().to_string()))),
            objects: Positions::of(objects.iter().map(|object| Some(object.id().to_string()))),
            hosted_objects: Positions::of(
                objects
                    .iter()
                    .map(|object| object.host_reference().map(str::to_string)),
            ),
            floor_plan_views: Positions::of(views.iter().map(|view| {
                view.storey_reference()
                    .filter(|_| is_floor_plan(view))
                    .map(str::to_string)
            })),
            cad_attributes: Positions::of(
                cad_attributes
                    .iter()
                    .map(|attribute| Some(attribute.id().to_string())),
            ),
            only_entities,
        }
    }

    pub(crate) fn records(&self, path: &Path) -> &[usize] {
        self.records.at(path)
    }

    pub(crate) fn storeys(&self, id: &str) -> &[usize] {
        self.storeys.at(id)
    }

    pub(crate) fn objects(&self, id: &str) -> &[usize] {
        self.objects.at(id)
    }

    /// The positions of the 3D Objects whose host is `host_id`.
    pub(crate) fn hosted_objects(&self, host_id: &str) -> &[usize] {
        self.hosted_objects.at(host_id)
    }

    /// The positions of the floor plan Views of the Storey `storey_id`.
    pub(crate) fn floor_plan_views(&self, storey_id: &str) -> &[usize] {
        self.floor_plan_views.at(storey_id)
    }

    pub(crate) fn cad_attributes(&self, id: &str) -> &[usize] {
        self.cad_attributes.at(id)
    }

    /// The ID of the Project Entity in the record at `path`; `None` without one and with
    /// several.
    pub(crate) fn only_entity(&self, path: &Path) -> Option<&str> {
        self.only_entities.get(path)?.as_deref()
    }
}

/// The positions of the entries of a list by a key of them, ascending.
#[derive(Debug)]
struct Positions<K>(HashMap<K, Vec<usize>>);

impl<K: Eq + Hash> Positions<K> {
    /// Of a list whose entries have the keys `keys`; one without a key is left out.
    fn of(keys: impl Iterator<Item = Option<K>>) -> Self {
        let mut positions = HashMap::<K, Vec<usize>>::new();
        for (position, key) in keys.enumerate() {
            if let Some(key) = key {
                positions.entry(key).or_default().push(position);
            }
        }
        Self(positions)
    }

    fn at<Q>(&self, key: &Q) -> &[usize]
    where
        K: std::borrow::Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.0.get(key).map_or(&[], Vec::as_slice)
    }
}
