//! Engine without OpenCascade for the tests of `geometry`: [`PrismEngine`] fulfils the
//! contract of every engine (`tests/contract.rs`) and builds the display meshes of the
//! neutral wall code.

use geometry::{DisplayMesh, FaceGroup, GeometryEngine, GeometryError, Profile, Solid, contract};

/// Engine without OpenCascade. An extrusion becomes a prism over the profile, its arcs
/// split into chords no farther than a tenth of [`contract::CHORD_TOLERANCE`] from the
/// arc: one rectangle or parallelogram per chord, in the group of its segment's name, then
/// the bottom face and the top face (triangulated by ear clipping). Every face has its own
/// vertices, corners run counter-clockwise seen from outside and normals point outwards.
///
/// Booleans only for the cases of the contract: a union of solids that do not touch
/// keeps both meshes, and a difference whose subtracted solid lies inside the other adds
/// the subtracted mesh turned inside out, as the faces of a cavity.
pub struct PrismEngine;

impl GeometryEngine for PrismEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let mut mesh = GroupedMesh {
            groups: (solid.face_names().into_iter())
                .map(|name| (name.to_string(), Vec::new()))
                .collect(),
            ..GroupedMesh::default()
        };
        add_solid(&mut mesh, solid, false, contract::CHORD_TOLERANCE / 10.0);
        Ok(mesh.finish(entity_id))
    }
}

/// A display mesh being built: its vertices and, per name in the order of
/// [`Solid::face_names`], the triangles of that name.
#[derive(Default)]
struct GroupedMesh {
    positions: Vec<f32>,
    normals: Vec<f32>,
    groups: Vec<(String, Vec<u32>)>,
}

impl GroupedMesh {
    /// The display mesh with the triangles one group after the other, without empty
    /// groups.
    fn finish(self, entity_id: &str) -> DisplayMesh {
        let mut indices: Vec<u32> = Vec::new();
        let mut groups = Vec::new();
        for (name, triangles) in self.groups {
            if triangles.is_empty() {
                continue;
            }
            groups.push(FaceGroup {
                name,
                start: indices.len() as u32,
                count: triangles.len() as u32,
            });
            indices.extend(triangles);
        }
        DisplayMesh {
            entity_id: entity_id.to_string(),
            positions: self.positions,
            normals: self.normals,
            indices,
            groups,
        }
    }
}

/// Adds the faces of `solid` to `mesh`, turned inside out if `inverted`.
fn add_solid(mesh: &mut GroupedMesh, solid: &Solid, inverted: bool, chord_tolerance: f64) {
    match solid {
        Solid::Extrude {
            profile,
            vector,
            names,
        } => {
            // The corners of the chords and the segment each chord belongs to.
            let mut corners: Vec<[f64; 2]> = Vec::new();
            let mut segments: Vec<usize> = Vec::new();
            for (index, (from, segment)) in profile.edges().enumerate() {
                let single = Profile {
                    z: profile.z,
                    start: from,
                    segments: vec![segment],
                };
                for corner in single.polyline(chord_tolerance) {
                    corners.push(corner);
                    segments.push(index);
                }
            }
            if polygon_area(&corners) < 0.0 {
                // The chord from corner k to k + 1 of the reversed corners is the chord
                // from n - 2 - k to n - 1 - k of the original ones.
                let count = corners.len();
                corners.reverse();
                segments = (0..count)
                    .map(|chord| segments[(2 * count - 2 - chord) % count])
                    .collect();
            }
            let bottom: Vec<[f64; 3]> = corners.iter().map(|&[x, y]| [x, y, profile.z]).collect();
            let top: Vec<[f64; 3]> = bottom.iter().map(|&corner| add(corner, *vector)).collect();
            for corner in 0..corners.len() {
                let next = (corner + 1) % corners.len();
                add_face(
                    mesh,
                    &names.edges[segments[corner]],
                    &[bottom[corner], bottom[next], top[next], top[corner]],
                    inverted,
                );
            }
            for triangle in ear_clipping(&corners) {
                let [a, b, c] = triangle.map(|corner| bottom[corner]);
                add_face(mesh, &names.bottom, &[a, c, b], inverted);
            }
            for triangle in ear_clipping(&corners) {
                add_face(
                    mesh,
                    &names.top,
                    &triangle.map(|corner| top[corner]),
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

/// Adds a plane face with its own vertices and the normal of its corner order to the
/// group `name`.
fn add_face(mesh: &mut GroupedMesh, name: &str, face: &[[f64; 3]], inverted: bool) {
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
    let (_, triangles) = mesh
        .groups
        .iter_mut()
        .find(|(other, _)| other == name)
        .expect("every name of the solid has a group");
    for corner in 1..face.len() as u32 - 1 {
        triangles.extend([first, first + corner, first + corner + 1]);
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
