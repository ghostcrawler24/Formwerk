//! Display mesh as three.js `BufferGeometry` JSON, the format `BufferGeometry.toJSON()`
//! writes and `BufferGeometryLoader` reads. The three.js editor imports such a file as a
//! mesh (File › Import).

use serde_json::{Value, json};

use crate::DisplayMesh;

impl DisplayMesh {
    /// The mesh as three.js `BufferGeometry` JSON (format version 4.7): `position` and
    /// `normal` as `Float32Array` attributes with three items per vertex, the triangles
    /// as `Uint32Array` index. The ID of the 3D Object becomes the geometry's name and
    /// `userData.entityId`.
    ///
    /// Coordinates stay project coordinates with Z up; three.js shows Y up, so the wall
    /// lies on its side until a viewport rotates it.
    pub fn to_buffer_geometry_json(&self) -> Value {
        json!({
            "metadata": {
                "version": 4.7,
                "type": "BufferGeometry",
                "generator": "formwerk-geometry",
            },
            "type": "BufferGeometry",
            "name": &self.entity_id,
            "userData": { "entityId": &self.entity_id },
            "data": {
                "attributes": {
                    "position": float32_attribute(&self.positions),
                    "normal": float32_attribute(&self.normals),
                },
                "index": { "type": "Uint32Array", "array": &self.indices },
            },
        })
    }
}

/// Attribute with x, y, z per vertex.
fn float32_attribute(values: &[f32]) -> Value {
    json!({
        "itemSize": 3,
        "type": "Float32Array",
        "array": values.iter().copied().map(float32_number).collect::<Vec<_>>(),
        "normalized": false,
    })
}

/// The `f32` as the shortest decimal that reads back as the same `f32`: 0.12 rather than
/// 0.11999999731779099, which `serde_json` writes for the `f32` widened to `f64`.
/// `Float32Array` turns both into the same value.
fn float32_number(value: f32) -> Value {
    value
        .to_string()
        .parse::<f64>()
        .map_or(Value::Null, Value::from)
}
