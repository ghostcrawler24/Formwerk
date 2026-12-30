use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::Value;

use crate::DerivedModel;
use crate::component::cache_inputs::{input_text, output_inputs};
use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::derivation::{DerivedOutputKind, DerivedOutputMetadata};
use crate::host_chain::HostChain;
use crate::representation::{
    Object3d, ProjectRecord, ProjectSnapshot, deduplicate_preserving_order, string_field,
    view_object_reference_groups,
};

pub fn derive_project_outputs(snapshot: &ProjectSnapshot) -> DerivedProjectOutputs {
    let derived = DerivedModel::of(snapshot);
    let mut bounding_geometry = Vec::new();
    let mut quantity_summaries = Vec::new();
    let mut generated_view_geometry = Vec::new();

    for object in snapshot.objects() {
        let Some(record) = snapshot.record(object.record_path()) else {
            continue;
        };
        let Some(json) = record.json() else {
            continue;
        };
        let input_text = object_derivation_input(snapshot, object);

        if let Some(bounding_box) = derive_object_bounding_box(snapshot, object, json) {
            bounding_geometry.push(ObjectBoundingGeometry {
                entity_id: object.id().to_string(),
                object_type: object.object_type().to_string(),
                bounding_box,
                metadata: DerivedOutputMetadata::new(
                    object.id(),
                    DerivedOutputKind::ObjectBoundingGeometry,
                    &input_text,
                ),
            });
        }

        let quantities = derive_object_quantities(snapshot, object, json, &derived);
        if !quantities.is_empty() {
            quantity_summaries.push(QuantitySummary {
                entity_id: object.id().to_string(),
                object_type: object.object_type().to_string(),
                quantities,
                metadata: DerivedOutputMetadata::new(
                    object.id(),
                    DerivedOutputKind::QuantitySummary,
                    &input_text,
                ),
            });
        }
    }

    for view in snapshot.views() {
        let Some(record) = snapshot.record(view.record_path()) else {
            continue;
        };
        let Some(json) = record.json() else {
            continue;
        };
        let object_references = view_object_references(snapshot, json);
        let input_text = view_derivation_input(snapshot, record, &object_references);

        generated_view_geometry.push(GeneratedViewGeometry {
            entity_id: view.id().to_string(),
            view_type: view.view_type().to_string(),
            display_style: json
                .get("display")
                .and_then(|display| string_field(display, "style"))
                .map(str::to_string),
            projected_object_count: object_references.len(),
            object_references,
            metadata: DerivedOutputMetadata::new(
                view.id(),
                DerivedOutputKind::GeneratedViewGeometry,
                &input_text,
            ),
        });
    }

    DerivedProjectOutputs {
        bounding_geometry,
        generated_view_geometry,
        quantity_summaries,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DerivedProjectOutputs {
    bounding_geometry: Vec<ObjectBoundingGeometry>,
    generated_view_geometry: Vec<GeneratedViewGeometry>,
    quantity_summaries: Vec<QuantitySummary>,
}

impl DerivedProjectOutputs {
    pub fn bounding_geometry(&self) -> &[ObjectBoundingGeometry] {
        &self.bounding_geometry
    }

    pub fn generated_view_geometry(&self) -> &[GeneratedViewGeometry] {
        &self.generated_view_geometry
    }

    pub fn quantity_summaries(&self) -> &[QuantitySummary] {
        &self.quantity_summaries
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectBoundingGeometry {
    entity_id: String,
    object_type: String,
    bounding_box: BoundingBox,
    metadata: DerivedOutputMetadata,
}

impl ObjectBoundingGeometry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn object_type(&self) -> &str {
        &self.object_type
    }

    pub fn bounding_box(&self) -> &BoundingBox {
        &self.bounding_box
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedViewGeometry {
    entity_id: String,
    view_type: String,
    display_style: Option<String>,
    object_references: Vec<String>,
    projected_object_count: usize,
    metadata: DerivedOutputMetadata,
}

impl GeneratedViewGeometry {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn view_type(&self) -> &str {
        &self.view_type
    }

    pub fn display_style(&self) -> Option<&str> {
        self.display_style.as_deref()
    }

    pub fn object_references(&self) -> &[String] {
        &self.object_references
    }

    pub fn projected_object_count(&self) -> usize {
        self.projected_object_count
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct QuantitySummary {
    entity_id: String,
    object_type: String,
    quantities: BTreeMap<String, f64>,
    metadata: DerivedOutputMetadata,
}

impl QuantitySummary {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    pub fn object_type(&self) -> &str {
        &self.object_type
    }

    pub fn quantities(&self) -> &BTreeMap<String, f64> {
        &self.quantities
    }

    pub fn quantity(&self, name: &str) -> Option<f64> {
        self.quantities.get(name).copied()
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundingBox {
    pub(crate) min: [f64; 3],
    pub(crate) max: [f64; 3],
}

impl BoundingBox {
    pub fn min(&self) -> &[f64; 3] {
        &self.min
    }

    pub fn max(&self) -> &[f64; 3] {
        &self.max
    }
}

/// The bounding box of `object` by the module of its kind; `None` for an unknown kind.
fn derive_object_bounding_box(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    json: &Value,
) -> Option<BoundingBox> {
    component_module(object.kind())?.bounding_box(snapshot, json)
}

/// The quantities ([`QuantitySummary::quantities`]) of every 3D Object of `snapshot` of one of
/// the `kinds`, by its ID, without the rest of the Derived Outputs. Where several 3D Objects
/// have the ID, they are those of the first one with a readable record, whatever its kind.
/// `derived` is the derived model of `snapshot`, so nothing typed is derived again (#497).
pub fn component_quantities(
    snapshot: &ProjectSnapshot,
    derived: &DerivedModel,
    kinds: &[ComponentKind],
) -> HashMap<String, BTreeMap<String, f64>> {
    let mut quantities = HashMap::new();
    let of_kinds = snapshot
        .objects()
        .iter()
        .filter(|object| kinds.contains(object.kind()));
    for id in of_kinds.map(Object3d::id) {
        if quantities.contains_key(id) {
            continue;
        }
        let first = snapshot.objects_with_id(id).find_map(|object| {
            let json = snapshot.record(object.record_path())?.json()?;
            Some(derive_object_quantities(snapshot, object, json, derived))
        });
        quantities.extend(first.map(|first| (id.to_string(), first)));
    }
    quantities
}

/// The quantities of `object`: `count` 1 and those of the module of its kind.
fn derive_object_quantities(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    json: &Value,
    derived: &DerivedModel,
) -> BTreeMap<String, f64> {
    let mut quantities = BTreeMap::new();
    quantities.insert("count".to_string(), 1.0);
    if let Some(module) = component_module(object.kind()) {
        quantities.extend(module.quantities(snapshot, json, derived));
    }
    quantities
}

/// The text whose hash is the cache key of the bounding box and the quantities of `object`: its
/// Project Record and what the module of its kind names; an unknown kind has what every
/// component has.
fn object_derivation_input(snapshot: &ProjectSnapshot, object: &Object3d) -> String {
    let Some(record) = snapshot.record(object.record_path()) else {
        return String::new();
    };
    let inputs = record.json().map_or_else(Vec::new, |json| {
        component_module(object.kind()).map_or_else(
            || output_inputs(snapshot, json),
            |module| module.output_inputs(snapshot, json),
        )
    });
    input_text(record.text(), &inputs)
}

fn view_derivation_input(
    snapshot: &ProjectSnapshot,
    view_record: &ProjectRecord,
    object_references: &[String],
) -> String {
    let mut input = view_record.text().to_string();

    for object_reference in object_references {
        if let Some(object) = snapshot.first_object(object_reference) {
            if let Some(record) = snapshot.record(object.record_path()) {
                input.push_str("\n# object ");
                input.push_str(object_reference);
                input.push('\n');
                input.push_str(record.text());
            }
        }
    }

    input
}

fn view_object_references(snapshot: &ProjectSnapshot, view_json: &Value) -> Vec<String> {
    let reference_groups = view_object_reference_groups(view_json);
    let mut references = reference_groups.dependency_objects().to_vec();

    let excluded = reference_groups
        .excluded_objects()
        .iter()
        .map(String::as_str)
        .collect::<BTreeSet<_>>();

    if !reference_groups.dependency_storeys().is_empty() {
        for object in snapshot.objects() {
            // A Subblock stands on the Storeys of its topmost Block and goes with its hosts.
            let chain = HostChain::of(snapshot, object);
            let standing = chain.top().unwrap_or(object);
            let on_storey = standing.storey_references().iter().any(|storey_reference| {
                reference_groups
                    .dependency_storeys()
                    .contains(storey_reference)
            });
            let host_excluded = chain
                .hosts()
                .iter()
                .any(|host| excluded.contains(host.id()));
            if on_storey && !host_excluded {
                references.push(object.id().to_string());
            }
        }
    }

    references.extend_from_slice(reference_groups.included_objects());
    references.retain(|reference| !excluded.contains(reference.as_str()));

    deduplicate_preserving_order(references)
}
