//! Contract every [`GeometryEngine`] must fulfil (ADR 0003, ADR 0006, ADR 0007): the tests
//! of each engine crate call [`assert_fulfilled_by`] with their engine, so another engine
//! provably delivers what OpenCascade delivers. `geometry` runs it with an engine without
//! OpenCascade.
//!
//! The contract tessellates a few [`Solid`]s, one per operation and kind of profile:
//! extrusions upwards and oblique, a profile with arcs, a profile running clockwise, a
//! union, a difference, two trims (a box cut by a slope across its top and by a plane
//! cutting off a corner) and a placed extrusion (an arched profile upright in a wall, #439). It checks every display mesh: it carries the given entity ID,
//! every index points at a vertex, every normal has unit length, and its bounding box and
//! enclosed volume are the solid's. Its triangles are grouped by the names of the faces
//! they lie on: exactly one group per name in the order of [`Solid::face_names`], every
//! triangle in one group, each group with the area and centroid of the faces of its name;
//! a union and a difference keep the names of both solids, a trim those of the faces it
//! keeps and the name of its cut face, whose normals are the plane's. The expected values
//! are worked out by hand for each solid, those of plane faces from their corners.
//!
//! Its model edges come as segments of two ends, every end lies on a triangle, and together
//! they are as long as the edges of the solid without those between faces that meet at less
//! than [`CREASE_ANGLE`] (where the arch of the arched profile runs on into its jambs), so
//! none is missing and none runs across a face.

use crate::{DisplayMesh, FaceNames, GeometryEngine, Placement, Plane, Profile, Segment, Solid};

/// Allowed deviation of the `f32` vertices from a bounding box with plane faces only
/// (metres).
const COORDINATE_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the enclosed volume of a solid with plane faces only.
const VOLUME_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the area of a plane face.
const AREA_TOLERANCE: f64 = 1e-5;
/// Allowed relative deviation of the length of all straight edges together.
const EDGE_LENGTH_TOLERANCE: f64 = 1e-5;
/// Allowed deviation of a normal's length from 1.
const NORMAL_TOLERANCE: f64 = 1e-5;

/// Largest distance between a curved face and the triangles that approximate it
/// (metres). An engine triangulates an arc at least this finely, so a mesh of a profile
/// with arcs may miss its bounding box and its volume by this much.
pub const CHORD_TOLERANCE: f64 = 0.001;

/// Smallest angle (degrees) between the normals of two faces at their common edge for the edge
/// to belong to [`DisplayMesh::edges`]: below it the faces run on into each other.
pub const CREASE_ANGLE: f64 = 1.0;

/// Tessellates every contract solid with the engine and panics with the first property a
/// mesh violates.
pub fn assert_fulfilled_by(engine: &dyn GeometryEngine) {
    for expected in contract_solids() {
        let entity_id = expected.entity_id;
        let mesh = engine
            .tessellate(&expected.solid, entity_id)
            .unwrap_or_else(|error| panic!("`{entity_id}` should become a display mesh: {error}"));
        assert_eq!(
            mesh.entity_id, entity_id,
            "the display mesh of `{entity_id}` should carry its entity ID"
        );
        assert_indices_in_range(&mesh);
        assert_unit_normals(&mesh);
        assert_bounding_box(&mesh, &expected);
        assert_volume(&mesh, &expected);
        assert_groups(&mesh, &expected);
        assert_edges(&mesh, &expected);
    }
}

/// A solid of the contract with the bounding box, volume and groups of its display mesh
/// and how far the mesh may miss them.
struct ContractSolid {
    entity_id: &'static str,
    solid: Solid,
    min: [f64; 3],
    max: [f64; 3],
    /// Allowed deviation of the bounding box and of the centroid of a group.
    coordinate_tolerance: f64,
    volume: f64,
    /// Allowed absolute deviation of the enclosed volume.
    volume_tolerance: f64,
    /// The groups of the display mesh in their order.
    groups: Vec<ExpectedGroup>,
    /// Length of all model edges together.
    edge_length: f64,
    /// Allowed absolute deviation of that length.
    edge_length_tolerance: f64,
}

impl ContractSolid {
    /// A solid with plane faces only: its mesh is exact up to `f32`.
    fn plane(
        entity_id: &'static str,
        solid: Solid,
        [min, max]: [[f64; 3]; 2],
        volume: f64,
        groups: Vec<ExpectedGroup>,
        edge_length: f64,
    ) -> Self {
        Self {
            entity_id,
            solid,
            min,
            max,
            coordinate_tolerance: COORDINATE_TOLERANCE,
            volume,
            volume_tolerance: VOLUME_TOLERANCE * volume,
            groups,
            edge_length,
            edge_length_tolerance: EDGE_LENGTH_TOLERANCE * edge_length,
        }
    }
}

/// A group of a contract solid's display mesh: the name, the area of the faces of that
/// name, their centroid, how far the area of the group's triangles may miss it and, for
/// the cut face of a trim, the unit normal of each of its vertices.
#[derive(Debug, Clone)]
struct ExpectedGroup {
    name: String,
    area: f64,
    centroid: [f64; 3],
    area_tolerance: f64,
    normal: Option<[f64; 3]>,
}

impl ExpectedGroup {
    /// A group of plane faces: its triangles are exact up to `f32`.
    fn plane(name: &str, area: f64, centroid: [f64; 3]) -> Self {
        Self {
            name: name.to_string(),
            area,
            centroid,
            area_tolerance: AREA_TOLERANCE * area,
            normal: None,
        }
    }

    /// A group of one convex plane face with the given corners.
    fn polygon(name: &str, corners: &[[f64; 3]]) -> Self {
        let (mut area, mut moment) = (0.0, [0.0; 3]);
        for pair in corners[1..].windows(2) {
            let [a, b, c] = [corners[0], pair[0], pair[1]];
            let triangle_area = length(cross(difference(b, a), difference(c, a))) / 2.0;
            area += triangle_area;
            moment = [0, 1, 2]
                .map(|axis| moment[axis] + triangle_area * (a[axis] + b[axis] + c[axis]) / 3.0);
        }
        Self::plane(name, area, moment.map(|value| value / area))
    }

    /// The cut face of a trim by `plane`, one convex face with the given corners: its
    /// vertices carry the plane's unit normal.
    fn cut_face(name: &str, corners: &[[f64; 3]], plane: &Plane) -> Self {
        let normal = plane.normal.map(|value| value / length(plane.normal));
        Self {
            normal: Some(normal),
            ..Self::polygon(name, corners)
        }
    }
}

/// Names of the faces of an extrusion.
fn names(edges: &[&str], bottom: &str, top: &str) -> FaceNames {
    FaceNames {
        edges: edges.iter().map(|edge| edge.to_string()).collect(),
        bottom: bottom.to_string(),
        top: top.to_string(),
    }
}

/// Extrusion of the polygon with the given corners at height `z` along `vector`.
fn prism(z: f64, corners: &[[f64; 2]], vector: [f64; 3], names: FaceNames) -> Solid {
    Solid::Extrude {
        profile: Profile::polygon(z, corners),
        vector,
        names,
    }
}

/// The groups of the display mesh of [`prism`]: a parallelogram per edge of the polygon,
/// spanned by the edge and the vector, then the polygon at the bottom and moved by the
/// vector at the top.
fn prism_groups(
    z: f64,
    corners: &[[f64; 2]],
    vector: [f64; 3],
    names: &FaceNames,
) -> Vec<ExpectedGroup> {
    let mut groups: Vec<ExpectedGroup> = Vec::new();
    for (index, name) in names.edges.iter().enumerate() {
        let [from, to] = [corners[index], corners[(index + 1) % corners.len()]];
        let edge = [to[0] - from[0], to[1] - from[1], 0.0];
        let middle = [(from[0] + to[0]) / 2.0, (from[1] + to[1]) / 2.0, z];
        groups.push(ExpectedGroup::plane(
            name,
            length(cross(edge, vector)),
            [0, 1, 2].map(|axis| middle[axis] + vector[axis] / 2.0),
        ));
    }
    // Area and centroid of the polygon (shoelace formula).
    let (mut doubled_area, mut x, mut y) = (0.0, 0.0, 0.0);
    for (index, &[x1, y1]) in corners.iter().enumerate() {
        let [x2, y2] = corners[(index + 1) % corners.len()];
        let cross = x1 * y2 - x2 * y1;
        doubled_area += cross;
        x += (x1 + x2) * cross;
        y += (y1 + y2) * cross;
    }
    let centroid = [x / (3.0 * doubled_area), y / (3.0 * doubled_area), z];
    let area = doubled_area.abs() / 2.0;
    let top = [0, 1, 2].map(|axis| centroid[axis] + vector[axis]);
    merged(
        groups,
        vec![
            ExpectedGroup::plane(&names.bottom, area, centroid),
            ExpectedGroup::plane(&names.top, area, top),
        ],
    )
}

/// The groups of two solids together: a name of both solids is one group, at the place of
/// the first, with the area of both and their common centroid.
fn merged(mut first: Vec<ExpectedGroup>, second: Vec<ExpectedGroup>) -> Vec<ExpectedGroup> {
    for group in second {
        match first.iter_mut().find(|other| other.name == group.name) {
            Some(other) => {
                let area = other.area + group.area;
                other.centroid = [0, 1, 2].map(|axis| {
                    (other.centroid[axis] * other.area + group.centroid[axis] * group.area) / area
                });
                other.area = area;
                other.area_tolerance += group.area_tolerance;
                other.normal = other.normal.or(group.normal);
            }
            None => first.push(group),
        }
    }
    first
}

/// Axis-parallel box from `min` to `max`, extruded upwards, and its groups. Its edges run
/// along the faces at `min[1]`, `max[0]`, `max[1]` and `min[0]`.
fn cuboid(min: [f64; 3], max: [f64; 3], names: FaceNames) -> (Solid, Vec<ExpectedGroup>) {
    let corners = [
        [min[0], min[1]],
        [max[0], min[1]],
        [max[0], max[1]],
        [min[0], max[1]],
    ];
    let vector = [0.0, 0.0, max[2] - min[2]];
    let groups = prism_groups(min[2], &corners, vector, &names);
    (prism(min[2], &corners, vector, names), groups)
}

/// Length of the twelve edges of a box or parallelepiped with the edges `a`, `b` and `c` at
/// one corner.
fn box_edge_length(a: f64, b: f64, c: f64) -> f64 {
    4.0 * (a + b + c)
}

fn contract_solids() -> Vec<ContractSolid> {
    // Half a ring around the origin: outer radius 2.12 m, inner 1.88 m, 2.8 m high, like a
    // 0.24 m wall bent by 180°. The outer arc passes its apex, the inner arc a point at
    // 60°, so the engine must work out the circle from three points.
    let (outer, inner, height) = (2.12, 1.88, 2.8);
    let inner_through = [
        inner * 60f64.to_radians().cos(),
        inner * 60f64.to_radians().sin(),
    ];
    let half_ring = Solid::Extrude {
        profile: Profile {
            z: 0.0,
            start: [outer, 0.0],
            segments: vec![
                Segment::Arc {
                    through: [0.0, outer],
                    end: [-outer, 0.0],
                },
                Segment::Line { end: [-inner, 0.0] },
                Segment::Arc {
                    through: inner_through,
                    end: [inner, 0.0],
                },
                Segment::Line { end: [outer, 0.0] },
            ],
        },
        vector: [0.0, 0.0, height],
        names: names(
            &["outer-arc", "west-end", "inner-arc", "east-end"],
            "bottom",
            "top",
        ),
    };
    let arc_lengths = std::f64::consts::PI * (outer + inner);
    let pi = std::f64::consts::PI;
    // A half cylinder of radius r has its centroid 2r/π from the axis; a half ring of the
    // radii R and r has it 4(R³ − r³) / (3π(R² − r²)) from the centre.
    let ring_area = pi / 2.0 * (outer * outer - inner * inner);
    let ring_centroid =
        4.0 * (outer.powi(3) - inner.powi(3)) / (3.0 * pi * (outer * outer - inner * inner));
    let curved = |name: &str, area: f64, centroid: [f64; 3]| ExpectedGroup {
        name: name.to_string(),
        area,
        centroid,
        area_tolerance: CHORD_TOLERANCE * arc_lengths,
        normal: None,
    };
    let half_ring_groups = vec![
        curved(
            "outer-arc",
            pi * outer * height,
            [0.0, 2.0 * outer / pi, height / 2.0],
        ),
        curved(
            "west-end",
            (outer - inner) * height,
            [-(outer + inner) / 2.0, 0.0, height / 2.0],
        ),
        curved(
            "inner-arc",
            pi * inner * height,
            [0.0, 2.0 * inner / pi, height / 2.0],
        ),
        curved(
            "east-end",
            (outer - inner) * height,
            [(outer + inner) / 2.0, 0.0, height / 2.0],
        ),
        curved("bottom", ring_area, [0.0, ring_centroid, 0.0]),
        curved("top", ring_area, [0.0, ring_centroid, height]),
    ];

    // Like wall-001 of the fixture projects, its faces named like the sides of a wall
    // running along x.
    let wall = [[0.0, -0.12], [4.0, -0.12], [4.0, 0.12], [0.0, 0.12]];
    let wall_names = names(&["right", "end", "left", "start"], "bottom", "top");
    // 5 m × 0.2 m in direction (0.6, 0.8) at 0.5 m, its corners clockwise seen from
    // above.
    let clockwise = [[1.08, 0.94], [0.92, 1.06], [3.92, 5.06], [4.08, 4.94]];
    let numbered = names(&["side-0", "side-1", "side-2", "side-3"], "bottom", "top");
    // Leaning 0.3 m towards +y over its height: a parallelepiped with the volume of
    // the upright wall.
    let oblique = [0.0, 0.3, 2.8];
    // Two boxes 1 m apart: 4 × 0.24 × 2.8 and 0.24 × 3 × 2.8, both with a bottom and a
    // top of the same names.
    let (first_box, first_groups) = cuboid(
        [0.0, 0.0, 0.0],
        [4.0, 0.24, 2.8],
        names(&["a-0", "a-1", "a-2", "a-3"], "bottom", "top"),
    );
    let (second_box, second_groups) = cuboid(
        [5.0, 0.0, 0.0],
        [5.24, 3.0, 2.8],
        names(&["b-0", "b-1", "b-2", "b-3"], "bottom", "top"),
    );
    // A 4 × 2 × 3 box with a 2 × 1 × 1 cavity inside: the outside stays, the volume
    // shrinks, and the faces of the cavity carry the names of the subtracted box.
    let (kept, kept_groups) = cuboid([0.0, 0.0, 0.0], [4.0, 2.0, 3.0], numbered.clone());
    let (cavity, cavity_groups) = cuboid(
        [1.0, 0.5, 1.0],
        [3.0, 1.5, 2.0],
        names(
            &["cavity-0", "cavity-1", "cavity-2", "cavity-3"],
            "cavity-bottom",
            "cavity-top",
        ),
    );

    // A 4 × 2 × 3 box trimmed by a slope of 50 % falling towards +x, 3.5 m high at x = 0:
    // it cuts the top at x = 1 and the face at x = 4 at 1.5 m. The box loses a wedge of
    // 3 × 2 × 1.5 / 2 above the slope.
    let slope = Plane {
        point: [0.0, 0.0, 3.5],
        normal: [0.5, 0.0, 1.0],
    };
    let (slope_box, _) = cuboid([0.0, 0.0, 0.0], [4.0, 2.0, 3.0], numbered.clone());
    let slope_side = |y: f64| {
        [
            [0.0, y, 0.0],
            [4.0, y, 0.0],
            [4.0, y, 1.5],
            [1.0, y, 3.0],
            [0.0, y, 3.0],
        ]
    };
    let slope_groups = vec![
        ExpectedGroup::polygon("side-0", &slope_side(0.0)),
        ExpectedGroup::polygon(
            "side-1",
            &[
                [4.0, 0.0, 0.0],
                [4.0, 2.0, 0.0],
                [4.0, 2.0, 1.5],
                [4.0, 0.0, 1.5],
            ],
        ),
        ExpectedGroup::polygon("side-2", &slope_side(2.0)),
        ExpectedGroup::plane("side-3", 2.0 * 3.0, [0.0, 1.0, 1.5]),
        ExpectedGroup::plane("bottom", 4.0 * 2.0, [2.0, 1.0, 0.0]),
        ExpectedGroup::plane("top", 1.0 * 2.0, [0.5, 1.0, 3.0]),
        ExpectedGroup::cut_face(
            "slope",
            &[
                [1.0, 0.0, 3.0],
                [4.0, 0.0, 1.5],
                [4.0, 2.0, 1.5],
                [1.0, 2.0, 3.0],
            ],
            &slope,
        ),
    ];
    // The same box with its corner at (4, 2, 3) cut off by the plane through the points
    // 1 m from it along each edge: a tetrahedron of 1/6 m³ goes, and the cut face is an
    // equilateral triangle facing (1, 1, 1).
    let chamfer = Plane {
        point: [4.0, 2.0, 2.0],
        normal: [1.0, 1.0, 1.0],
    };
    let (chamfer_box, _) = cuboid([0.0, 0.0, 0.0], [4.0, 2.0, 3.0], numbered.clone());
    let chamfer_groups = vec![
        ExpectedGroup::plane("side-0", 4.0 * 3.0, [2.0, 0.0, 1.5]),
        ExpectedGroup::polygon(
            "side-1",
            &[
                [4.0, 0.0, 0.0],
                [4.0, 2.0, 0.0],
                [4.0, 2.0, 2.0],
                [4.0, 1.0, 3.0],
                [4.0, 0.0, 3.0],
            ],
        ),
        ExpectedGroup::polygon(
            "side-2",
            &[
                [0.0, 2.0, 0.0],
                [4.0, 2.0, 0.0],
                [4.0, 2.0, 2.0],
                [3.0, 2.0, 3.0],
                [0.0, 2.0, 3.0],
            ],
        ),
        ExpectedGroup::plane("side-3", 2.0 * 3.0, [0.0, 1.0, 1.5]),
        ExpectedGroup::plane("bottom", 4.0 * 2.0, [2.0, 1.0, 0.0]),
        ExpectedGroup::polygon(
            "top",
            &[
                [0.0, 0.0, 3.0],
                [4.0, 0.0, 3.0],
                [4.0, 1.0, 3.0],
                [3.0, 2.0, 3.0],
                [0.0, 2.0, 3.0],
            ],
        ),
        ExpectedGroup::cut_face(
            "chamfer",
            &[[3.0, 2.0, 3.0], [4.0, 1.0, 3.0], [4.0, 2.0, 2.0]],
            &chamfer,
        ),
    ];

    // A round-arched window 1 m wide, its springline 1 m high, upright in a wall 0.24 m
    // thick along x: a profile in the placed x (along x) and y (up), extruded along the
    // placed z, which points to -y, from y = 0.24 to 0.
    let (arch_radius, depth) = (0.5, 0.24);
    let arch = Solid::Placed {
        solid: Box::new(Solid::Extrude {
            profile: Profile {
                z: 0.0,
                start: [0.0, 0.0],
                segments: vec![
                    Segment::Line { end: [1.0, 0.0] },
                    Segment::Line { end: [1.0, 1.0] },
                    Segment::Arc {
                        through: [0.5, 1.5],
                        end: [0.0, 1.0],
                    },
                    Segment::Line { end: [0.0, 0.0] },
                ],
            },
            vector: [0.0, 0.0, depth],
            names: names(&["sill", "jamb-end", "arch", "jamb-start"], "back", "front"),
        }),
        placement: Placement {
            origin: [0.0, depth, 0.0],
            x_axis: [1.0, 0.0, 0.0],
            y_axis: [0.0, 0.0, 1.0],
        },
    };
    let half_disc = pi * arch_radius * arch_radius / 2.0;
    let arch_face = 1.0 + half_disc;
    // The half disc has its centroid 4r / 3π above the springline.
    let arch_face_centroid = (0.5 + half_disc * (1.0 + 4.0 * arch_radius / (3.0 * pi))) / arch_face;
    let arch_curved = |name: &str, area: f64, centroid: [f64; 3]| ExpectedGroup {
        name: name.to_string(),
        area,
        centroid,
        area_tolerance: CHORD_TOLERANCE * pi * arch_radius * 2.0 * (1.0 + depth),
        normal: None,
    };
    let arch_groups = vec![
        ExpectedGroup::plane("sill", depth, [0.5, depth / 2.0, 0.0]),
        ExpectedGroup::plane("jamb-end", depth, [1.0, depth / 2.0, 0.5]),
        arch_curved(
            "arch",
            pi * arch_radius * depth,
            [0.5, depth / 2.0, 1.0 + 2.0 * arch_radius / pi],
        ),
        ExpectedGroup::plane("jamb-start", depth, [0.0, depth / 2.0, 0.5]),
        arch_curved("back", arch_face, [0.5, depth, arch_face_centroid]),
        arch_curved("front", arch_face, [0.5, 0.0, arch_face_centroid]),
    ];

    vec![
        ContractSolid::plane(
            "extrude-upwards",
            prism(0.0, &wall, [0.0, 0.0, 2.8], wall_names.clone()),
            [[0.0, -0.12, 0.0], [4.0, 0.12, 2.8]],
            4.0 * 0.24 * 2.8,
            prism_groups(0.0, &wall, [0.0, 0.0, 2.8], &wall_names),
            box_edge_length(4.0, 0.24, 2.8),
        ),
        ContractSolid::plane(
            "extrude-clockwise-profile",
            prism(0.5, &clockwise, [0.0, 0.0, 3.0], numbered.clone()),
            [[0.92, 0.94, 0.5], [4.08, 5.06, 3.5]],
            5.0 * 0.2 * 3.0,
            prism_groups(0.5, &clockwise, [0.0, 0.0, 3.0], &numbered),
            box_edge_length(5.0, 0.2, 3.0),
        ),
        ContractSolid::plane(
            "extrude-oblique",
            prism(0.0, &wall, oblique, numbered.clone()),
            [[0.0, -0.12, 0.0], [4.0, 0.42, 2.8]],
            4.0 * 0.24 * 2.8,
            prism_groups(0.0, &wall, oblique, &numbered),
            box_edge_length(4.0, 0.24, 0.3f64.hypot(2.8)),
        ),
        ContractSolid {
            entity_id: "extrude-arcs",
            solid: half_ring,
            min: [-outer, 0.0, 0.0],
            max: [outer, outer, height],
            coordinate_tolerance: CHORD_TOLERANCE + COORDINATE_TOLERANCE,
            volume: std::f64::consts::FRAC_PI_2 * (outer * outer - inner * inner) * height,
            volume_tolerance: CHORD_TOLERANCE * arc_lengths * height,
            groups: half_ring_groups,
            // The outline at the bottom and the top, and the four upright edges.
            edge_length: 2.0 * (arc_lengths + 2.0 * (outer - inner)) + 4.0 * height,
            edge_length_tolerance: CHORD_TOLERANCE * 4.0 * pi,
        },
        ContractSolid::plane(
            "union",
            Solid::Union(Box::new(first_box), Box::new(second_box)),
            [[0.0, 0.0, 0.0], [5.24, 3.0, 2.8]],
            (4.0 * 0.24 + 0.24 * 3.0) * 2.8,
            merged(first_groups, second_groups),
            box_edge_length(4.0, 0.24, 2.8) + box_edge_length(0.24, 3.0, 2.8),
        ),
        ContractSolid::plane(
            "difference",
            Solid::Difference(Box::new(kept), Box::new(cavity)),
            [[0.0, 0.0, 0.0], [4.0, 2.0, 3.0]],
            4.0 * 2.0 * 3.0 - 2.0 * 1.0 * 1.0,
            merged(kept_groups, cavity_groups),
            box_edge_length(4.0, 2.0, 3.0) + box_edge_length(2.0, 1.0, 1.0),
        ),
        ContractSolid::plane(
            "trim-slope",
            Solid::Trim {
                solid: Box::new(slope_box),
                plane: slope,
                name: "slope".to_string(),
            },
            [[0.0, 0.0, 0.0], [4.0, 2.0, 3.0]],
            4.0 * 2.0 * 3.0 - 3.0 * 2.0 * 1.5 / 2.0,
            slope_groups,
            // The five-sided outline on either side and the five edges between them.
            2.0 * (4.0 + 1.5 + 3f64.hypot(1.5) + 1.0 + 3.0) + 5.0 * 2.0,
        ),
        ContractSolid::plane(
            "trim-corner",
            Solid::Trim {
                solid: Box::new(chamfer_box),
                plane: chamfer,
                name: "chamfer".to_string(),
            },
            [[0.0, 0.0, 0.0], [4.0, 2.0, 3.0]],
            4.0 * 2.0 * 3.0 - 1.0 / 6.0,
            chamfer_groups,
            // 1 m less on the three edges at the corner, and the three sides of the cut.
            box_edge_length(4.0, 2.0, 3.0) - 3.0 + 3.0 * 2f64.sqrt(),
        ),
        ContractSolid {
            entity_id: "placed-arch",
            solid: arch,
            min: [0.0, 0.0, 0.0],
            max: [1.0, depth, 1.0 + arch_radius],
            coordinate_tolerance: CHORD_TOLERANCE + COORDINATE_TOLERANCE,
            volume: arch_face * depth,
            volume_tolerance: CHORD_TOLERANCE * pi * arch_radius * depth,
            groups: arch_groups,
            // The outline on either face and the two edges at the sill; the arch runs on into
            // the jambs without an edge.
            edge_length: 2.0 * (3.0 + pi * arch_radius) + 2.0 * depth,
            edge_length_tolerance: CHORD_TOLERANCE * 2.0 * pi,
        },
    ]
}

/// The sequences fit together, hold finite numbers, and every index points at a vertex.
fn assert_indices_in_range(mesh: &DisplayMesh) {
    let entity_id = &mesh.entity_id;
    assert_eq!(
        mesh.positions.len() % 3,
        0,
        "positions of `{entity_id}` should be x, y, z per vertex"
    );
    assert_eq!(
        mesh.normals.len(),
        mesh.positions.len(),
        "`{entity_id}` should have one normal per vertex"
    );
    assert!(
        !mesh.indices.is_empty() && mesh.indices.len() % 3 == 0,
        "indices of `{entity_id}` should form triangles"
    );
    assert!(
        mesh.positions
            .iter()
            .chain(&mesh.normals)
            .all(|value| value.is_finite()),
        "positions and normals of `{entity_id}` should be finite"
    );
    let vertex_count = mesh.positions.len() / 3;
    if let Some(index) = mesh
        .indices
        .iter()
        .find(|&&index| index as usize >= vertex_count)
    {
        panic!("index {index} of `{entity_id}` points beyond its {vertex_count} vertices");
    }
}

fn assert_unit_normals(mesh: &DisplayMesh) {
    for normal in vectors(&mesh.normals) {
        let length = dot(normal, normal).sqrt();
        assert!(
            (length - 1.0).abs() <= NORMAL_TOLERANCE,
            "normal {normal:?} of `{}` should have unit length, has {length}",
            mesh.entity_id
        );
    }
}

fn assert_bounding_box(mesh: &DisplayMesh, expected: &ContractSolid) {
    let (min, max) = vectors(&mesh.positions).fold(
        ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]),
        |(min, max), position| {
            (
                [0, 1, 2].map(|axis| min[axis].min(position[axis])),
                [0, 1, 2].map(|axis| max[axis].max(position[axis])),
            )
        },
    );
    let matches = |actual: [f64; 3], solid: [f64; 3]| {
        (0..3).all(|axis| (actual[axis] - solid[axis]).abs() <= expected.coordinate_tolerance)
    };
    assert!(
        matches(min, expected.min) && matches(max, expected.max),
        "bounding box of `{}` is {min:?}..{max:?}, the solid's is {:?}..{:?}",
        mesh.entity_id,
        expected.min,
        expected.max
    );
}

/// Enclosed volume from the triangles (divergence theorem), summed in `f64`. It is only
/// the solid's if the mesh is closed and its triangles face outwards.
fn assert_volume(mesh: &DisplayMesh, expected: &ContractSolid) {
    let positions: Vec<[f64; 3]> = vectors(&mesh.positions).collect();
    let volume: f64 = mesh
        .indices
        .chunks_exact(3)
        .map(|triangle| {
            let [a, b, c] = [0, 1, 2].map(|corner| positions[triangle[corner] as usize]);
            dot(a, cross(b, c)) / 6.0
        })
        .sum();
    assert!(
        (volume - expected.volume).abs() <= expected.volume_tolerance,
        "volume of `{}` is {volume}, the solid's is {}",
        mesh.entity_id,
        expected.volume
    );
}

/// The groups hold every triangle once, one after the other, carry exactly the expected
/// names in their order, and each has the area and centroid of the faces of its name.
fn assert_groups(mesh: &DisplayMesh, expected: &ContractSolid) {
    let entity_id = &mesh.entity_id;
    let ranges: Vec<(u32, u32)> = mesh
        .groups
        .iter()
        .map(|group| (group.start, group.count))
        .collect();
    let mut next = 0u64;
    let consecutive = mesh.groups.iter().all(|group| {
        let fits = u64::from(group.start) == next && group.count > 0 && group.count % 3 == 0;
        next += u64::from(group.count);
        fits
    });
    assert!(
        consecutive && next == mesh.indices.len() as u64,
        "every triangle of `{entity_id}` should lie in exactly one group: the groups \
         (start, count) {ranges:?} should cover its {} indices one after the other",
        mesh.indices.len()
    );
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    let expected_names: Vec<&str> = expected
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(
        names, expected_names,
        "the groups of `{entity_id}` should be named after the faces of the solid"
    );

    let positions: Vec<[f64; 3]> = vectors(&mesh.positions).collect();
    for (group, expected_group) in mesh.groups.iter().zip(&expected.groups) {
        let name = &group.name;
        let indices = &mesh.indices[group.start as usize..(group.start + group.count) as usize];
        let (mut area, mut moment) = (0.0, [0.0; 3]);
        for triangle in indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|corner| positions[triangle[corner] as usize]);
            let triangle_area = length(cross(difference(b, a), difference(c, a))) / 2.0;
            area += triangle_area;
            moment = [0, 1, 2]
                .map(|axis| moment[axis] + triangle_area * (a[axis] + b[axis] + c[axis]) / 3.0);
        }
        assert!(
            (area - expected_group.area).abs() <= expected_group.area_tolerance,
            "area of group `{name}` of `{entity_id}` is {area}, its faces' is {}",
            expected_group.area
        );
        let centroid = moment.map(|value| value / area);
        assert!(
            (0..3).all(
                |axis| (centroid[axis] - expected_group.centroid[axis]).abs()
                    <= expected.coordinate_tolerance
            ),
            "centroid of group `{name}` of `{entity_id}` is {centroid:?}, its faces' is {:?}",
            expected_group.centroid
        );
        if let Some(expected_normal) = expected_group.normal {
            let normals: Vec<[f64; 3]> = vectors(&mesh.normals).collect();
            for &index in indices {
                let normal = normals[index as usize];
                assert!(
                    (0..3).all(
                        |axis| (normal[axis] - expected_normal[axis]).abs() <= NORMAL_TOLERANCE
                    ),
                    "normals of group `{name}` of `{entity_id}` should be {expected_normal:?}, \
                     one is {normal:?}"
                );
            }
        }
    }
}

/// The model edges are segments of two ends that lie on the triangles, and together they are
/// as long as those of the solid. A chord over an arc of the angle φ is shorter than the arc
/// by at most φ · [`CHORD_TOLERANCE`] / 3.
fn assert_edges(mesh: &DisplayMesh, expected: &ContractSolid) {
    let entity_id = &mesh.entity_id;
    assert!(!mesh.edges.is_empty(), "`{entity_id}` should have edges");
    assert_eq!(
        mesh.edges.len() % 6,
        0,
        "edges of `{entity_id}` should be x, y, z of two ends per segment"
    );
    assert!(
        mesh.edges.iter().all(|value| value.is_finite()),
        "edges of `{entity_id}` should be finite"
    );
    let positions: Vec<[f64; 3]> = vectors(&mesh.positions).collect();
    let triangles: Vec<[[f64; 3]; 3]> = mesh
        .indices
        .chunks_exact(3)
        .map(|triangle| [0, 1, 2].map(|corner| positions[triangle[corner] as usize]))
        .collect();
    let ends: Vec<[f64; 3]> = vectors(&mesh.edges).collect();
    for &end in &ends {
        assert!(
            triangles
                .iter()
                .any(|&triangle| distance_from_triangle(end, triangle) <= COORDINATE_TOLERANCE),
            "the end {end:?} of an edge of `{entity_id}` should lie on its triangles"
        );
    }
    let edge_length: f64 = ends
        .chunks_exact(2)
        .map(|segment| length(difference(segment[1], segment[0])))
        .sum();
    assert!(
        (edge_length - expected.edge_length).abs() <= expected.edge_length_tolerance,
        "length of the edges of `{entity_id}` is {edge_length}, of the solid's {}",
        expected.edge_length
    );
}

/// Distance of `point` from the nearest point of the triangle.
fn distance_from_triangle(point: [f64; 3], [a, b, c]: [[f64; 3]; 3]) -> f64 {
    let normal = cross(difference(b, a), difference(c, a));
    let sides = [(a, b), (b, c), (c, a)];
    let above_or_below = length(normal) > 0.0
        && sides.iter().all(|&(from, to)| {
            dot(cross(difference(to, from), difference(point, from)), normal) >= 0.0
        });
    if above_or_below {
        return dot(difference(point, a), normal).abs() / length(normal);
    }
    sides
        .iter()
        .map(|&(from, to)| {
            let side = difference(to, from);
            let along = dot(difference(point, from), side) / dot(side, side).max(f64::MIN_POSITIVE);
            let along = along.clamp(0.0, 1.0);
            let nearest = [0, 1, 2].map(|axis| from[axis] + side[axis] * along);
            length(difference(point, nearest))
        })
        .fold(f64::INFINITY, f64::min)
}

/// Consecutive x, y, z as vectors in `f64`.
fn vectors(values: &[f32]) -> impl Iterator<Item = [f64; 3]> + '_ {
    values
        .chunks_exact(3)
        .map(|vector| [0, 1, 2].map(|axis| f64::from(vector[axis])))
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn difference(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn length(vector: [f64; 3]) -> f64 {
    dot(vector, vector).sqrt()
}
