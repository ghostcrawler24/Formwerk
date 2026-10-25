use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use crate::cad_attributes::CadAttributeKind;
use crate::component_kind::ComponentKind;
use crate::derivation::{
    DerivedOutputKind, DerivedOutputMetadata, WallLayer, assembly_layers, cad_attribute,
    cad_derivation_input, faces_across_axis, number_array2_field, storey_derivation_input,
    total_thickness, wall_layers,
};
use crate::numerical_interpretation::{
    lean_across_axis, number_field, point3, resolved_wall_height, wall_axis, wall_axis_arc,
    wall_axis_length, wall_inclination, wall_reference_side,
};
use crate::representation::{
    EntityKind, Object3d, ProjectRecord, ProjectSnapshot, deduplicate_preserving_order,
    object_host_reference, string_field, view_object_reference_groups,
};

pub fn derive_project_outputs(snapshot: &ProjectSnapshot) -> DerivedProjectOutputs {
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

        let quantities = derive_object_quantities(snapshot, object, json);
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
    min: [f64; 3],
    max: [f64; 3],
}

impl BoundingBox {
    pub fn min(&self) -> &[f64; 3] {
        &self.min
    }

    pub fn max(&self) -> &[f64; 3] {
        &self.max
    }
}

fn derive_object_bounding_box(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    json: &Value,
) -> Option<BoundingBox> {
    match object.kind() {
        ComponentKind::Wall => wall_bounding_box(snapshot, json),
        ComponentKind::Slab => slab_bounding_box(snapshot, json),
        ComponentKind::GenericObject => generic_object_bounding_box(json),
        ComponentKind::Window | ComponentKind::Door => hosted_opening_bounding_box(snapshot, json),
        ComponentKind::Column => column_bounding_box(json),
        ComponentKind::Beam => beam_bounding_box(json),
        ComponentKind::Other(_) => None,
    }
}

fn derive_object_quantities(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    json: &Value,
) -> BTreeMap<String, f64> {
    let mut quantities = BTreeMap::new();
    quantities.insert("count".to_string(), 1.0);

    match object.kind() {
        ComponentKind::Wall => add_wall_quantities(snapshot, json, &mut quantities),
        ComponentKind::Slab => add_slab_quantities(snapshot, json, &mut quantities),
        ComponentKind::GenericObject => add_generic_object_quantities(json, &mut quantities),
        ComponentKind::Window | ComponentKind::Door => {
            add_opening_quantities(json, &mut quantities)
        }
        ComponentKind::Column => add_column_quantities(json, &mut quantities),
        ComponentKind::Beam => add_beam_quantities(json, &mut quantities),
        ComponentKind::Other(_) => {}
    }

    if object.kind().is_hosted_opening() {
        if let Some(host_ref) = object_host_reference(json) {
            if let Some(host) = snapshot.index().entity(host_ref) {
                quantities.insert(
                    "hostCount".to_string(),
                    if host.kind() == EntityKind::Object3d {
                        1.0
                    } else {
                        0.0
                    },
                );
            }
        }
    }

    quantities
}

fn wall_bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let [start, end] = wall_axis(json)?;
    let height = resolved_wall_height(snapshot, json)?;
    let [right_face, left_face] = wall_faces(snapshot, json)?;
    if let Some(arc) = wall_axis_arc(json)? {
        // Both long faces are arcs; the ends are radial lines between them.
        let (right_min, right_max) = arc.bounds(right_face);
        let (left_min, left_max) = arc.bounds(left_face);
        let z = start[2];
        return Some(BoundingBox {
            min: [
                right_min[0].min(left_min[0]),
                right_min[1].min(left_min[1]),
                z,
            ],
            max: [
                right_max[0].max(left_max[0]),
                right_max[1].max(left_max[1]),
                z + height,
            ],
        });
    }
    // The top of an inclined wall lies across the axis from its bottom.
    let lean = lean_across_axis(wall_inclination(json)?, height);
    let direction = normalized_vector(start, end)?;
    let normal = [-direction[1], direction[0], 0.0];
    let points = [
        offset_point(start, direction, normal, 0.0, right_face, 0.0),
        offset_point(start, direction, normal, 0.0, left_face, 0.0),
        offset_point(end, direction, normal, 0.0, right_face, 0.0),
        offset_point(end, direction, normal, 0.0, left_face, 0.0),
        offset_point(start, direction, normal, 0.0, right_face + lean, height),
        offset_point(start, direction, normal, 0.0, left_face + lean, height),
        offset_point(end, direction, normal, 0.0, right_face + lean, height),
        offset_point(end, direction, normal, 0.0, left_face + lean, height),
    ];

    Some(aabb_from_points(&points))
}

fn slab_bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let thickness = object_thickness(snapshot, json)?;
    let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);

    Some(BoundingBox {
        min: [0.0, 0.0, -thickness],
        max: [width, depth, 0.0],
    })
}

fn generic_object_bounding_box(json: &Value) -> Option<BoundingBox> {
    let parameters = json.get("parameters")?;

    match string_field(parameters, "kind") {
        Some("primitive") if string_field(parameters, "primitiveType") == Some("box") => {
            let [width, depth, height] = number_array3_field(parameters, "size")?;
            Some(BoundingBox {
                min: [0.0, 0.0, 0.0],
                max: [width, depth, height],
            })
        }
        Some("assetReference") => {
            let [width, depth, height] =
                number_array3_field(parameters, "scale").unwrap_or([1.0, 1.0, 1.0]);
            Some(BoundingBox {
                min: [0.0, 0.0, 0.0],
                max: [width, depth, height],
            })
        }
        _ => None,
    }
}

fn hosted_opening_bounding_box(snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
    let host_ref = object_host_reference(json)?;
    let host = snapshot.first_object(host_ref)?;
    let host_json = snapshot.record(host.record_path())?.json()?;
    let [start, end] = wall_axis(host_json)?;
    let [right_face, left_face] = wall_faces(snapshot, host_json)?;
    let opening = json.get("parameters")?.get("opening")?;
    let center_distance = number_field(opening, "centerDistanceAlongHost")?;
    let width = number_field(opening, "width")?;
    let height = number_field(opening, "height")?;
    let vertical_offset = number_field(json.get("parameters")?, "sillHeight")
        .or_else(|| number_field(json.get("parameters")?, "thresholdHeight"))?;
    if let Some(arc) = wall_axis_arc(host_json)? {
        // The opening follows the arc between its two ends along it.
        let [from, to] = [center_distance - width / 2.0, center_distance + width / 2.0];
        let (right_min, right_max) = arc.bounds_between(from, to, right_face);
        let (left_min, left_max) = arc.bounds_between(from, to, left_face);
        let z = start[2] + vertical_offset;
        return Some(BoundingBox {
            min: [
                right_min[0].min(left_min[0]),
                right_min[1].min(left_min[1]),
                z,
            ],
            max: [
                right_max[0].max(left_max[0]),
                right_max[1].max(left_max[1]),
                z + height,
            ],
        });
    }
    let direction = normalized_vector(start, end)?;
    let normal = [-direction[1], direction[0], 0.0];
    let center = [
        start[0] + direction[0] * center_distance,
        start[1] + direction[1] * center_distance,
        start[2] + direction[2] * center_distance,
    ];
    let half_width = width / 2.0;
    let points = [
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            right_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            left_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            right_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            left_face,
            vertical_offset,
        ),
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            right_face,
            vertical_offset + height,
        ),
        offset_point(
            center,
            direction,
            normal,
            -half_width,
            left_face,
            vertical_offset + height,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            right_face,
            vertical_offset + height,
        ),
        offset_point(
            center,
            direction,
            normal,
            half_width,
            left_face,
            vertical_offset + height,
        ),
    ];

    Some(aabb_from_points(&points))
}

fn column_bounding_box(json: &Value) -> Option<BoundingBox> {
    let parameters = json.get("parameters")?;
    let height = number_field(parameters, "height").unwrap_or(3.0);
    let [width, depth] = profile_size(json).unwrap_or([0.3, 0.3]);

    Some(BoundingBox {
        min: [-width / 2.0, -depth / 2.0, 0.0],
        max: [width / 2.0, depth / 2.0, height],
    })
}

fn beam_bounding_box(json: &Value) -> Option<BoundingBox> {
    let axis = json
        .get("placement")
        .and_then(|placement| placement.get("axis"))
        .and_then(Value::as_array);
    let (start, end) = axis
        .and_then(|axis| {
            let [start, end] = axis.as_slice() else {
                return None;
            };
            Some((point3(start)?, point3(end)?))
        })
        .unwrap_or(([0.0, 0.0, 0.0], [1.0, 0.0, 0.0]));
    let [width, depth] = profile_size(json).unwrap_or([0.3, 0.3]);

    Some(BoundingBox {
        min: [
            start[0].min(end[0]) - width / 2.0,
            start[1].min(end[1]) - width / 2.0,
            start[2].min(end[2]) - depth / 2.0,
        ],
        max: [
            start[0].max(end[0]) + width / 2.0,
            start[1].max(end[1]) + width / 2.0,
            start[2].max(end[2]) + depth / 2.0,
        ],
    })
}

fn add_wall_quantities(
    snapshot: &ProjectSnapshot,
    json: &Value,
    quantities: &mut BTreeMap<String, f64>,
) {
    let Some(length) = wall_axis_length(json) else {
        return;
    };
    quantities.insert("length".to_string(), round_quantity(length));

    if let Some(height) = resolved_wall_height(snapshot, json) {
        quantities.insert("height".to_string(), round_quantity(height));
        quantities.insert("grossSideArea".to_string(), round_quantity(length * height));

        if let Some(thickness) = object_thickness(snapshot, json) {
            quantities.insert("thickness".to_string(), round_quantity(thickness));
            // An arc wall's footprint is a ring sector, larger outside the bend.
            let footprint = match (wall_axis_arc(json).flatten(), wall_faces(snapshot, json)) {
                (Some(arc), Some([right_face, left_face])) => {
                    arc.area_between(right_face, left_face)
                }
                _ => length * thickness,
            };
            quantities.insert("volume".to_string(), round_quantity(footprint * height));
        }
    }
}

fn add_slab_quantities(
    snapshot: &ProjectSnapshot,
    json: &Value,
    quantities: &mut BTreeMap<String, f64>,
) {
    let [width, depth] = profile_size(json).unwrap_or([1.0, 1.0]);
    let area = width * depth;
    quantities.insert("area".to_string(), round_quantity(area));

    if let Some(thickness) = object_thickness(snapshot, json) {
        quantities.insert("thickness".to_string(), round_quantity(thickness));
        quantities.insert("volume".to_string(), round_quantity(area * thickness));
    }
}

fn add_generic_object_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(bounding_box) = generic_object_bounding_box(json) else {
        return;
    };
    let size = [
        bounding_box.max[0] - bounding_box.min[0],
        bounding_box.max[1] - bounding_box.min[1],
        bounding_box.max[2] - bounding_box.min[2],
    ];
    quantities.insert(
        "volume".to_string(),
        round_quantity(size[0] * size[1] * size[2]),
    );
}

fn add_opening_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(opening) = json
        .get("parameters")
        .and_then(|parameters| parameters.get("opening"))
    else {
        return;
    };
    let Some(width) = number_field(opening, "width") else {
        return;
    };
    let Some(height) = number_field(opening, "height") else {
        return;
    };

    quantities.insert("width".to_string(), round_quantity(width));
    quantities.insert("height".to_string(), round_quantity(height));
    quantities.insert("openingArea".to_string(), round_quantity(width * height));
}

fn add_column_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(bounding_box) = column_bounding_box(json) else {
        return;
    };
    add_box_quantities(&bounding_box, quantities);
}

fn add_beam_quantities(json: &Value, quantities: &mut BTreeMap<String, f64>) {
    let Some(bounding_box) = beam_bounding_box(json) else {
        return;
    };
    add_box_quantities(&bounding_box, quantities);
}

fn add_box_quantities(bounding_box: &BoundingBox, quantities: &mut BTreeMap<String, f64>) {
    let width = bounding_box.max[0] - bounding_box.min[0];
    let depth = bounding_box.max[1] - bounding_box.min[1];
    let height = bounding_box.max[2] - bounding_box.min[2];
    quantities.insert("volume".to_string(), round_quantity(width * depth * height));
}

fn object_derivation_input(snapshot: &ProjectSnapshot, object: &Object3d) -> String {
    let mut input = String::new();
    if let Some(record) = snapshot.record(object.record_path()) {
        input.push_str(record.text());
        if let Some(json) = record.json() {
            input.push_str(&cad_derivation_input(snapshot, json));
            if object.kind() == &ComponentKind::Wall {
                input.push_str(&storey_derivation_input(snapshot, json));
            }
        }
    }

    if let Some(host_reference) = object.host_reference() {
        if let Some(host) = snapshot.first_object(host_reference) {
            if let Some(host_record) = snapshot.record(host.record_path()) {
                input.push_str("\n# host\n");
                input.push_str(host_record.text());
                if let Some(host_json) = host_record.json() {
                    input.push_str(&cad_derivation_input(snapshot, host_json));
                }
            }
        }
    }

    input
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

    if !reference_groups.dependency_storeys().is_empty() {
        for object in snapshot.objects() {
            if object.storey_references().iter().any(|storey_reference| {
                reference_groups
                    .dependency_storeys()
                    .contains(storey_reference)
            }) {
                references.push(object.id().to_string());
            }
        }
    }

    references.extend_from_slice(reference_groups.included_objects());
    let excluded = reference_groups
        .excluded_objects()
        .iter()
        .collect::<BTreeSet<_>>();
    references.retain(|reference| !excluded.contains(reference));

    deduplicate_preserving_order(references)
}

/// [`faces_across_axis`] of the wall `json` by its layers and its Reference Side; `None`
/// if they are unreadable or the reference line lies outside the wall.
fn wall_faces(snapshot: &ProjectSnapshot, json: &Value) -> Option<[f64; 2]> {
    let thicknesses = wall_layers(snapshot, json)?
        .iter()
        .map(WallLayer::thickness)
        .collect::<Vec<_>>();
    let offset = wall_reference_side(json)?.offset_from_left_face(&thicknesses)?;
    Some(faces_across_axis(
        total_thickness(thicknesses.iter().copied()),
        offset,
    ))
}

/// Total thickness of a wall or slab: `parameters.thickness`, or the sum of the layers'
/// thicknesses of its Assembly (`parameters.assemblyRef`).
fn object_thickness(snapshot: &ProjectSnapshot, json: &Value) -> Option<f64> {
    let parameters = json.get("parameters")?;
    if let Some(thickness) = number_field(parameters, "thickness") {
        return Some(thickness);
    }
    let assembly = cad_attribute(
        snapshot,
        CadAttributeKind::Assembly,
        string_field(parameters, "assemblyRef")?,
    )?;
    let thicknesses = assembly_layers(assembly)?
        .iter()
        .map(|layer| number_field(layer, "thickness"))
        .collect::<Option<Vec<_>>>()?;
    Some(total_thickness(thicknesses))
}

fn profile_size(json: &Value) -> Option<[f64; 2]> {
    let parameters = json.get("parameters")?;
    number_array2_field(parameters, "size")
        .or_else(|| number_array2_field(parameters, "profileSize"))
}

fn number_array3_field(json: &Value, field_name: &str) -> Option<[f64; 3]> {
    let values = json.get(field_name)?.as_array()?;
    if values.len() != 3 {
        return None;
    }

    Some([
        values.first()?.as_f64()?,
        values.get(1)?.as_f64()?,
        values.get(2)?.as_f64()?,
    ])
}

fn normalized_vector(start: [f64; 3], end: [f64; 3]) -> Option<[f64; 3]> {
    let vector = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
    let length = (vector[0].powi(2) + vector[1].powi(2) + vector[2].powi(2)).sqrt();

    if length <= f64::EPSILON {
        return None;
    }

    Some([vector[0] / length, vector[1] / length, vector[2] / length])
}

fn offset_point(
    center: [f64; 3],
    direction: [f64; 3],
    normal: [f64; 3],
    along: f64,
    lateral: f64,
    z_offset: f64,
) -> [f64; 3] {
    [
        center[0] + direction[0] * along + normal[0] * lateral,
        center[1] + direction[1] * along + normal[1] * lateral,
        center[2] + z_offset,
    ]
}

fn aabb_from_points(points: &[[f64; 3]]) -> BoundingBox {
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];

    for point in points {
        for index in 0..3 {
            min[index] = min[index].min(point[index]);
            max[index] = max[index].max(point[index]);
        }
    }

    BoundingBox { min, max }
}

fn round_quantity(value: f64) -> f64 {
    (value * 1_000_000.0).round() / 1_000_000.0
}
