//! Where in the lists of a [`ProjectSnapshot`](crate::ProjectSnapshot) a record, a Storey, a
//! 3D Object, a floor plan View, a View Override, a Saved View or a CAD Attribute stands (#495),
//! so that a lookup by path or ID does not walk through them. The lists keep the order of the project;
//! the index holds positions in them.
//!
//! An ID may stand at several positions, which is a Validation Error but no reason not to
//! load: the index keeps them all, in the order of the list, so the first and the last stay
//! apart. It is built where the lists are ([`SnapshotIndex::build`] in
//! `ProjectSnapshot::from_records`) and neither changes after that, so it always fits them.
//! It is never written to the project.

use std::collections::HashMap;
use std::hash::Hash;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::component::slab::outline::{outline_extent, slab_outline};
use crate::component_kind::ComponentKind;
use crate::floor_plan_view::is_floor_plan;
use crate::plane::Point;
use crate::representation::{
    CadAttribute, Object3d, ProjectIndex, ProjectRecord, Storey, View, ViewOverride, string_field,
};
use crate::saved_view::SavedView;

/// How far outside the bounds of its outline a slab still counts as near (metres): more than
/// the tolerance of the plan math, within which a point is on the outline, and than the
/// rounding of large coordinates.
const BOUNDS_MARGIN: f64 = 1e-6;

#[derive(Debug)]
pub(crate) struct SnapshotIndex {
    records: Positions<PathBuf>,
    storeys: Positions<String>,
    objects: Positions<String>,
    /// The 3D Objects by the ID in their `references.hostRef`.
    hosted_objects: Positions<String>,
    /// The floor plan Views by the ID in their `storeyRef` (#577).
    floor_plan_views: Positions<String>,
    /// The View Overrides by the ID of the View they lie under (#591).
    view_overrides: Positions<String>,
    /// The Saved Views by the ID in their `viewRef` (#578).
    saved_views: Positions<String>,
    /// The slabs by the ID in their `references.baseStorey`, in the order of the project.
    slabs: HashMap<String, Vec<SlabInPlan>>,
    cad_attributes: Positions<String>,
    /// The ID of the one Project Entity of the Project Index in the record at a path; `None`
    /// for a record with several.
    only_entities: HashMap<PathBuf, Option<String>>,
}

impl SnapshotIndex {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn build(
        records: &[ProjectRecord],
        storeys: &[Storey],
        objects: &[Object3d],
        views: &[View],
        view_overrides: &[ViewOverride],
        saved_views: &[SavedView],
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
        let record_positions = Positions::of(
            records
                .iter()
                .map(|record| Some(record.relative_path().to_path_buf())),
        );
        let mut slabs = HashMap::<String, Vec<SlabInPlan>>::new();
        for (position, object) in objects.iter().enumerate() {
            if object.kind() != &ComponentKind::Slab {
                continue;
            }
            let json = record_positions
                .at(object.record_path())
                .first()
                .and_then(|record| records[*record].json());
            if let Some((storey, slab)) = json.and_then(|json| SlabInPlan::of(position, json)) {
                slabs.entry(storey).or_default().push(slab);
            }
        }
        Self {
            records: record_positions,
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
            view_overrides: Positions::of(
                view_overrides
                    .iter()
                    .map(|view_override| Some(view_override.view_id().to_string())),
            ),
            saved_views: Positions::of(
                saved_views
                    .iter()
                    .map(|saved_view| saved_view.view_reference().map(str::to_string)),
            ),
            slabs,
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

    /// The positions of the View Overrides of the View `view_id`.
    pub(crate) fn view_overrides(&self, view_id: &str) -> &[usize] {
        self.view_overrides.at(view_id)
    }

    /// The positions of the Saved Views of the View `view_id`.
    pub(crate) fn saved_views(&self, view_id: &str) -> &[usize] {
        self.saved_views.at(view_id)
    }

    /// The positions of the slabs with the Base Storey `storey_id` that may hold `point` in
    /// plan: it lies in the bounds of their outline.
    pub(crate) fn slabs_near(&self, storey_id: &str, point: Point) -> impl Iterator<Item = usize> {
        self.slabs
            .get(storey_id)
            .into_iter()
            .flatten()
            .filter(move |slab| slab.may_hold(point))
            .map(|slab| slab.position)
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

/// Where a slab lies in plan, so that a search for the slab at a point reads and tests only
/// the few outlines round it.
#[derive(Debug)]
struct SlabInPlan {
    position: usize,
    /// The least and the greatest x and y of its outline with its arcs.
    min: Point,
    max: Point,
}

impl SlabInPlan {
    /// The ID of the Base Storey of the slab `json` at `position`, and where it lies; `None`
    /// without a Base Storey or a readable outline.
    fn of(position: usize, json: &Value) -> Option<(String, Self)> {
        let storey = string_field(json.get("references")?, "baseStorey")?;
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for point in outline_extent(&slab_outline(json)?) {
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        Some((storey.to_string(), Self { position, min, max }))
    }

    /// Whether `point` lies in the bounds, a little wider ([`BOUNDS_MARGIN`]).
    fn may_hold(&self, point: Point) -> bool {
        (0..2).all(|axis| {
            point[axis] >= self.min[axis] - BOUNDS_MARGIN
                && point[axis] <= self.max[axis] + BOUNDS_MARGIN
        })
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
