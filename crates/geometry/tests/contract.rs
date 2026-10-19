//! Contract of every geometry engine (ADR 0003), run with an engine without OpenCascade:
//! [`BoxEngine`] builds each wall as a box. `geometry-occt` runs the same contract with
//! `OpenCascadeEngine`. Engines that break one property each show that the contract
//! notices it.

use geometry::{DisplayMesh, GeometryEngine, GeometryError, ReferenceSide, StraightWall, contract};

#[test]
fn box_engine_fulfils_the_contract() {
    contract::assert_fulfilled_by(&BoxEngine);
}

#[test]
#[should_panic(expected = "should become a display mesh")]
fn engine_that_rejects_a_wall_breaks_the_contract() {
    contract::assert_fulfilled_by(&RejectingEngine);
}

#[test]
#[should_panic(expected = "entity ID")]
fn mesh_with_another_entity_id_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.entity_id = "wall-other".to_string();
    }));
}

#[test]
#[should_panic(expected = "beyond")]
fn index_beyond_the_vertices_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.indices[0] = (mesh.positions.len() / 3) as u32;
    }));
}

#[test]
#[should_panic(expected = "unit length")]
fn normals_without_unit_length_break_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.normals.iter_mut().for_each(|value| *value *= 2.0);
    }));
}

#[test]
#[should_panic(expected = "bounding box")]
fn mesh_beside_the_wall_breaks_the_contract() {
    // Shifted 0.1 m upwards: the same volume in the wrong place.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.positions
            .iter_mut()
            .skip(2)
            .step_by(3)
            .for_each(|z| *z += 0.1);
    }));
}

#[test]
#[should_panic(expected = "across its axis")]
fn engine_that_centres_every_wall_on_its_axis_breaks_the_contract() {
    contract::assert_fulfilled_by(&CentringEngine);
}

#[test]
#[should_panic(expected = "volume")]
fn mesh_without_its_top_face_breaks_the_contract() {
    // Same vertices, so the same bounding box, but the top face is missing.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.indices.drain(..6);
    }));
}

/// Engine without OpenCascade: builds each wall as a box from its axis, thickness, height
/// and Reference Side. Every face has four vertices of its own; the top face comes first, then the
/// bottom, then the sides. Corners run counter-clockwise seen from outside, normals point
/// outwards.
struct BoxEngine;

impl GeometryEngine for BoxEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        let [start_x, start_y, z] = wall.axis_start;
        let [end_x, end_y, _] = wall.axis_end;
        let length = (end_x - start_x).hypot(end_y - start_y);
        // Unit vector to the left of the axis, seen from above.
        let left = [-(end_y - start_y) / length, (end_x - start_x) / length];
        let [right_face, left_face] = wall.faces_across_axis();
        let beside = |[x, y]: [f64; 2], across: f64| [x + left[0] * across, y + left[1] * across];
        // Counter-clockwise seen from above: right of the start, right of the end, left of
        // the end, left of the start.
        let footprint = [
            beside([start_x, start_y], right_face),
            beside([end_x, end_y], right_face),
            beside([end_x, end_y], left_face),
            beside([start_x, start_y], left_face),
        ];
        let bottom = footprint.map(|[x, y]| [x, y, z]);
        let top = footprint.map(|[x, y]| [x, y, z + wall.height]);

        let mut faces = vec![top, [bottom[0], bottom[3], bottom[2], bottom[1]]];
        for corner in 0..4 {
            let next = (corner + 1) % 4;
            faces.push([bottom[corner], bottom[next], top[next], top[corner]]);
        }

        let mut mesh = DisplayMesh {
            entity_id: wall.entity_id.clone(),
            positions: Vec::new(),
            normals: Vec::new(),
            indices: Vec::new(),
        };
        for face in faces {
            let normal = unit(cross(
                difference(face[1], face[0]),
                difference(face[2], face[0]),
            ));
            let first = (mesh.positions.len() / 3) as u32;
            for corner in face {
                mesh.positions.extend(corner.map(|value| value as f32));
                mesh.normals.extend(normal.map(|value| value as f32));
            }
            mesh.indices
                .extend([0, 1, 2, 0, 2, 3].map(|corner| first + corner));
        }
        Ok(mesh)
    }
}

/// [`BoxEngine`] with one change to every display mesh.
struct BrokenEngine(fn(&mut DisplayMesh));

impl GeometryEngine for BrokenEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        let mut mesh = BoxEngine.wall_mesh(wall)?;
        (self.0)(&mut mesh);
        Ok(mesh)
    }
}

/// [`BoxEngine`] that ignores the Reference Side and centres every wall on its axis.
struct CentringEngine;

impl GeometryEngine for CentringEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        BoxEngine.wall_mesh(&StraightWall {
            reference_side: ReferenceSide::Center,
            ..wall.clone()
        })
    }
}

/// Engine that builds no wall.
struct RejectingEngine;

impl GeometryEngine for RejectingEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        Err(GeometryError::Engine {
            entity_id: wall.entity_id.clone(),
            message: "no walls today".to_string(),
        })
    }
}

fn difference(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn unit(vector: [f64; 3]) -> [f64; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
    vector.map(|value| value / length)
}
