//! Engine without OpenCascade for the tests of `geometry`: [`PrismEngine`] fulfils the
//! contract of every engine (`tests/contract.rs`) and builds the display meshes of the
//! neutral wall code.

use geometry::{
    DisplayMesh, FaceGroup, GeometryEngine, GeometryError, Plane, Profile, Solid, contract,
};

/// Largest distance between two points of a trim's cut that count as one corner of its cut
/// face (metres).
const CORNER_TOLERANCE: f64 = 1e-9;

/// Engine without OpenCascade. An extrusion becomes a prism over the profile, its arcs
/// split into chords no farther than a tenth of [`contract::CHORD_TOLERANCE`] from the
/// arc: one rectangle or parallelogram per chord, in the group of its segment's name, then
/// the bottom face and the top face. Every face has its own vertices, corners run
/// counter-clockwise seen from outside, normals point outwards, and each face is
/// triangulated by ear clipping.
///
/// Booleans only for the cases of the contract: a union of solids that do not touch
/// keeps both meshes, and a difference whose subtracted solid lies inside the other adds
/// the subtracted mesh turned inside out, as the faces of a cavity. A trim clips every face
/// at the plane and closes the cut with the cut face, for planes through no corner of the
/// solid that leave every face in one piece and cut it without a hole. A placed solid moves
/// the corners of its faces into place.
pub struct PrismEngine;

impl GeometryEngine for PrismEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let mut mesh = GroupedMesh {
            groups: (solid.face_names().into_iter())
                .map(|name| (name.to_string(), Vec::new()))
                .collect(),
            ..GroupedMesh::default()
        };
        let mut faces = Vec::new();
        add_solid(&mut faces, solid, false, contract::CHORD_TOLERANCE / 10.0);
        for face in &faces {
            mesh.add_face(face);
        }
        Ok(mesh.finish(entity_id))
    }
}

/// A plane face of the solid: the name of its group and its corners, counter-clockwise
/// seen from outside.
struct Face {
    name: String,
    corners: Vec<[f64; 3]>,
}

/// A straight edge from its first point to its second.
type Edge = ([f64; 3], [f64; 3]);

/// A display mesh being built: its vertices and, per name in the order of
/// [`Solid::face_names`], the triangles of that name.
#[derive(Default)]
struct GroupedMesh {
    positions: Vec<f32>,
    normals: Vec<f32>,
    groups: Vec<(String, Vec<u32>)>,
}

impl GroupedMesh {
    /// Adds a plane face with its own vertices and the normal of its corner order to the
    /// group of its name; a face without area adds nothing.
    fn add_face(&mut self, face: &Face) {
        let Some(normal) = try_unit(newell_normal(&face.corners)) else {
            return;
        };
        let first = (self.positions.len() / 3) as u32;
        for corner in &face.corners {
            self.positions.extend(corner.map(|value| value as f32));
            self.normals.extend(normal.map(|value| value as f32));
        }
        let (_, triangles) = self
            .groups
            .iter_mut()
            .find(|(other, _)| *other == face.name)
            .expect("every name of the solid has a group");
        for triangle in ear_clipping(&projected(&face.corners, normal)) {
            triangles.extend(triangle.map(|corner| first + corner as u32));
        }
    }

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

/// Adds the faces of `solid` to `faces`, turned inside out if `inverted`.
fn add_solid(faces: &mut Vec<Face>, solid: &Solid, inverted: bool, chord_tolerance: f64) {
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
            let mut add_face = |name: &str, mut corners: Vec<[f64; 3]>| {
                if inverted {
                    corners.reverse();
                }
                faces.push(Face {
                    name: name.to_string(),
                    corners,
                });
            };
            for corner in 0..corners.len() {
                let next = (corner + 1) % corners.len();
                add_face(
                    &names.edges[segments[corner]],
                    vec![bottom[corner], bottom[next], top[next], top[corner]],
                );
            }
            add_face(&names.bottom, bottom.iter().rev().copied().collect());
            add_face(&names.top, top);
        }
        Solid::Union(first, second) => {
            add_solid(faces, first, inverted, chord_tolerance);
            add_solid(faces, second, inverted, chord_tolerance);
        }
        Solid::Difference(kept, subtracted) => {
            add_solid(faces, kept, inverted, chord_tolerance);
            add_solid(faces, subtracted, !inverted, chord_tolerance);
        }
        Solid::Placed { solid, placement } => {
            let mut placed = Vec::new();
            add_solid(&mut placed, solid, inverted, chord_tolerance);
            faces.extend(placed.into_iter().map(|face| {
                Face {
                    corners: face
                        .corners
                        .iter()
                        .map(|&corner| placement.point(corner))
                        .collect(),
                    ..face
                }
            }));
        }
        Solid::Trim { solid, plane, name } => {
            let mut trimmed = Vec::new();
            add_solid(&mut trimmed, solid, inverted, chord_tolerance);
            // The cut runs along the plane from where a face leaves the kept side to where
            // it comes back; the cut face runs the other way round along the same edges.
            let mut cut_edges = Vec::new();
            for face in trimmed {
                let (corners, edges) = clipped(&face.corners, plane);
                cut_edges.extend(
                    edges
                        .into_iter()
                        .map(|(leaving, entering)| (entering, leaving)),
                );
                if corners.len() >= 3 {
                    faces.push(Face { corners, ..face });
                }
            }
            for corners in loops(cut_edges) {
                faces.push(Face {
                    name: name.clone(),
                    corners,
                });
            }
        }
    }
}

/// The part of the face with the given corners behind the plane (Sutherland–Hodgman), and
/// the edges of that part on the plane, each from where the face leaves the kept side to
/// where it comes back.
fn clipped(corners: &[[f64; 3]], plane: &Plane) -> (Vec<[f64; 3]>, Vec<Edge>) {
    let distances: Vec<f64> = corners
        .iter()
        .map(|&corner| plane.signed_distance(corner))
        .collect();
    // Starting at a kept corner, the face leaves the kept side before it comes back.
    let Some(first) = distances.iter().position(|&distance| distance < 0.0) else {
        return (Vec::new(), Vec::new());
    };
    let mut kept = Vec::new();
    let (mut leaving, mut edges) = (None, Vec::new());
    for step in 0..corners.len() {
        let index = (first + step) % corners.len();
        let next = (index + 1) % corners.len();
        let (a, b) = (corners[index], corners[next]);
        let (da, db) = (distances[index], distances[next]);
        if da <= 0.0 {
            kept.push(a);
        }
        if (da < 0.0 && db > 0.0) || (da > 0.0 && db < 0.0) {
            let crossing = [0, 1, 2].map(|axis| a[axis] + (b[axis] - a[axis]) * da / (da - db));
            kept.push(crossing);
            if da < 0.0 {
                leaving = Some(crossing);
            } else if let Some(from) = leaving.take() {
                edges.push((from, crossing));
            }
        }
    }
    (kept, edges)
}

/// The closed loops the edges form, each as its corners.
fn loops(mut edges: Vec<Edge>) -> Vec<Vec<[f64; 3]>> {
    let mut loops = Vec::new();
    while let Some((start, mut end)) = edges.pop() {
        let mut corners = vec![start];
        while distance(end, start) > CORNER_TOLERANCE {
            let next = edges
                .iter()
                .position(|&(from, _)| distance(from, end) <= CORNER_TOLERANCE)
                .expect("the cut of a closed solid is closed");
            corners.push(end);
            end = edges.swap_remove(next).1;
        }
        loops.push(corners);
    }
    loops
}

/// The corners of a plane face in 2D, seen against its normal so that they run
/// counter-clockwise: the coordinate axis the normal runs along most is dropped.
fn projected(corners: &[[f64; 3]], normal: [f64; 3]) -> Vec<[f64; 2]> {
    let dropped = (0..3)
        .max_by(|&a, &b| normal[a].abs().total_cmp(&normal[b].abs()))
        .unwrap_or(2);
    let (mut first, mut second) = ((dropped + 1) % 3, (dropped + 2) % 3);
    if normal[dropped] < 0.0 {
        std::mem::swap(&mut first, &mut second);
    }
    corners
        .iter()
        .map(|corner| [corner[first], corner[second]])
        .collect()
}

/// Normal of a plane polygon (Newell's method), as long as twice its area.
fn newell_normal(corners: &[[f64; 3]]) -> [f64; 3] {
    let mut normal = [0.0; 3];
    for (index, &a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        normal = add(normal, cross(a, b));
    }
    normal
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

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    [0, 1, 2]
        .map(|axis| (a[axis] - b[axis]).powi(2))
        .iter()
        .sum::<f64>()
        .sqrt()
}

/// The vector with unit length, or `None` if it has no length.
fn try_unit(vector: [f64; 3]) -> Option<[f64; 3]> {
    let length = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
    (length > 0.0).then(|| vector.map(|value| value / length))
}
