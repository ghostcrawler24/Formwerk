//! Contract of every geometry engine (ADR 0003, ADR 0006), run with an engine without
//! OpenCascade: [`PrismEngine`] builds each extrusion as a prism over the profile with its
//! arcs split into chords. `geometry-occt` runs the same contract with
//! `OpenCascadeEngine`. Engines that break one property each show that the contract
//! notices it.

use geometry::{DisplayMesh, GeometryEngine, GeometryError, Segment, Solid, contract};

#[test]
fn prism_engine_fulfils_the_contract() {
    contract::assert_fulfilled_by(&PrismEngine);
}

#[test]
#[should_panic(expected = "should become a display mesh")]
fn engine_that_rejects_a_solid_breaks_the_contract() {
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
fn mesh_beside_the_solid_breaks_the_contract() {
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
#[should_panic(expected = "volume")]
fn mesh_without_part_of_its_top_face_breaks_the_contract() {
    // Same vertices, so the same bounding box, but two triangles of the top face are
    // missing.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.indices.drain(..6);
    }));
}

#[test]
#[should_panic(expected = "bounding box of `extrude-oblique`")]
fn engine_that_extrudes_straight_up_breaks_the_contract() {
    contract::assert_fulfilled_by(&UprightEngine);
}

#[test]
#[should_panic(expected = "`extrude-arcs`")]
fn engine_that_builds_arcs_as_straight_lines_breaks_the_contract() {
    contract::assert_fulfilled_by(&ChordEngine);
}

#[test]
#[should_panic(expected = "volume of `difference`")]
fn engine_that_ignores_the_subtracted_solid_breaks_the_contract() {
    contract::assert_fulfilled_by(&KeepingEngine);
}

/// Engine without OpenCascade. An extrusion becomes a prism over the profile, its arcs
/// split into chords no farther than a tenth of [`contract::CHORD_TOLERANCE`] from the
/// arc: the top face first (triangulated by ear clipping), then the bottom face, then
/// one rectangle or parallelogram per edge. Every face has its own vertices, corners run
/// counter-clockwise seen from outside and normals point outwards.
///
/// Booleans only for the cases of the contract: a union of solids that do not touch
/// keeps both meshes, and a difference whose subtracted solid lies inside the other adds
/// the subtracted mesh turned inside out, as the faces of a cavity.
struct PrismEngine;

impl GeometryEngine for PrismEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let mut mesh = empty_mesh(entity_id);
        add_solid(&mut mesh, solid, false, contract::CHORD_TOLERANCE / 10.0);
        Ok(mesh)
    }
}

fn empty_mesh(entity_id: &str) -> DisplayMesh {
    DisplayMesh {
        entity_id: entity_id.to_string(),
        positions: Vec::new(),
        normals: Vec::new(),
        indices: Vec::new(),
    }
}

/// Adds the faces of `solid` to `mesh`, turned inside out if `inverted`.
fn add_solid(mesh: &mut DisplayMesh, solid: &Solid, inverted: bool, chord_tolerance: f64) {
    match solid {
        Solid::Extrude { profile, vector } => {
            let mut corners = profile.polyline(chord_tolerance);
            if polygon_area(&corners) < 0.0 {
                corners.reverse();
            }
            let bottom: Vec<[f64; 3]> = corners.iter().map(|&[x, y]| [x, y, profile.z]).collect();
            let top: Vec<[f64; 3]> = bottom.iter().map(|&corner| add(corner, *vector)).collect();
            for triangle in ear_clipping(&corners) {
                add_face(mesh, &triangle.map(|corner| top[corner]), inverted);
            }
            for triangle in ear_clipping(&corners) {
                let [a, b, c] = triangle.map(|corner| bottom[corner]);
                add_face(mesh, &[a, c, b], inverted);
            }
            for corner in 0..corners.len() {
                let next = (corner + 1) % corners.len();
                add_face(
                    mesh,
                    &[bottom[corner], bottom[next], top[next], top[corner]],
                    inverted,
                );
            }
        }
        Solid::Union(first, second) => {
            add_solid(mesh, first, inverted, chord_tolerance);
            add_solid(mesh, second, inverted, chord_tolerance);
        }
        Solid::Difference(kept, subtracted) => {
            add_solid(mesh, kept, inverted, chord_tolerance);
            add_solid(mesh, subtracted, !inverted, chord_tolerance);
        }
    }
}

/// Adds a plane face with its own vertices and the normal of its corner order.
fn add_face(mesh: &mut DisplayMesh, face: &[[f64; 3]], inverted: bool) {
    let mut face = face.to_vec();
    if inverted {
        face.reverse();
    }
    let normal = unit(cross(
        difference(face[1], face[0]),
        difference(face[2], face[0]),
    ));
    let first = (mesh.positions.len() / 3) as u32;
    for corner in &face {
        mesh.positions.extend(corner.map(|value| value as f32));
        mesh.normals.extend(normal.map(|value| value as f32));
    }
    for corner in 1..face.len() as u32 - 1 {
        mesh.indices
            .extend([first, first + corner, first + corner + 1]);
    }
}

/// Triangles of a simple polygon running counter-clockwise, as corner indices.
fn ear_clipping(corners: &[[f64; 2]]) -> Vec<[usize; 3]> {
    let mut remaining: Vec<usize> = (0..corners.len()).collect();
    let mut triangles = Vec::new();
    while remaining.len() > 3 {
        let count = remaining.len();
        let ear = (0..count)
            .find(|&position| {
                let [a, b, c] =
                    [count - 1, 0, 1].map(|offset| corners[remaining[(position + offset) % count]]);
                turn(a, b, c) > 0.0
                    && remaining.iter().all(|&other| {
                        let point = corners[other];
                        point == a
                            || point == b
                            || point == c
                            || !(turn(a, b, point) >= 0.0
                                && turn(b, c, point) >= 0.0
                                && turn(c, a, point) >= 0.0)
                    })
            })
            .expect("a simple polygon has an ear");
        triangles.push([count - 1, 0, 1].map(|offset| remaining[(ear + offset) % count]));
        remaining.remove(ear);
    }
    triangles.push([remaining[0], remaining[1], remaining[2]]);
    triangles
}

/// Positive if `a`, `b`, `c` turn counter-clockwise.
fn turn(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Signed area of a polygon, positive counter-clockwise.
fn polygon_area(corners: &[[f64; 2]]) -> f64 {
    (0..corners.len())
        .map(|corner| {
            let [x1, y1] = corners[corner];
            let [x2, y2] = corners[(corner + 1) % corners.len()];
            x1 * y2 - x2 * y1
        })
        .sum::<f64>()
        / 2.0
}

/// [`PrismEngine`] with one change to every display mesh.
struct BrokenEngine(fn(&mut DisplayMesh));

impl GeometryEngine for BrokenEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let mut mesh = PrismEngine.tessellate(solid, entity_id)?;
        (self.0)(&mut mesh);
        Ok(mesh)
    }
}

/// [`PrismEngine`] that extrudes every profile straight up by the vector's height.
struct UprightEngine;

impl GeometryEngine for UprightEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        PrismEngine.tessellate(&map_extrusions(solid, &upright), entity_id)
    }
}

fn upright(solid: &Solid) -> Solid {
    match solid {
        Solid::Extrude { profile, vector } => Solid::Extrude {
            profile: profile.clone(),
            vector: [0.0, 0.0, vector[2]],
        },
        other => other.clone(),
    }
}

/// [`PrismEngine`] that replaces every arc by two straight lines through its three points.
struct ChordEngine;

impl GeometryEngine for ChordEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        PrismEngine.tessellate(&map_extrusions(solid, &chords), entity_id)
    }
}

fn chords(solid: &Solid) -> Solid {
    match solid {
        Solid::Extrude { profile, vector } => {
            let mut profile = profile.clone();
            profile.segments = profile
                .segments
                .iter()
                .flat_map(|segment| match *segment {
                    Segment::Arc { through, end } => {
                        vec![Segment::Line { end: through }, Segment::Line { end }]
                    }
                    line => vec![line],
                })
                .collect();
            Solid::Extrude {
                profile,
                vector: *vector,
            }
        }
        other => other.clone(),
    }
}

/// The solid with `change` applied to each of its extrusions.
fn map_extrusions(solid: &Solid, change: &dyn Fn(&Solid) -> Solid) -> Solid {
    match solid {
        Solid::Extrude { .. } => change(solid),
        Solid::Union(first, second) => Solid::Union(
            Box::new(map_extrusions(first, change)),
            Box::new(map_extrusions(second, change)),
        ),
        Solid::Difference(kept, subtracted) => Solid::Difference(
            Box::new(map_extrusions(kept, change)),
            Box::new(map_extrusions(subtracted, change)),
        ),
    }
}

/// [`PrismEngine`] that builds a difference as its first solid only.
struct KeepingEngine;

impl GeometryEngine for KeepingEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        match solid {
            Solid::Difference(kept, _) => PrismEngine.tessellate(kept, entity_id),
            other => PrismEngine.tessellate(other, entity_id),
        }
    }
}

/// Engine that builds no solid.
struct RejectingEngine;

impl GeometryEngine for RejectingEngine {
    fn tessellate(&self, _solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        Err(GeometryError::Engine {
            entity_id: entity_id.to_string(),
            message: "no solids today".to_string(),
        })
    }
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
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
