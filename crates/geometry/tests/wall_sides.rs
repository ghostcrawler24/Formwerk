//! Element Sides of a wall in the neutral wall code of `geometry` (ADR 0007), through its
//! public interface and an engine without OpenCascade: the display mesh of each layer
//! groups its triangles by the names of the wall's sides. `left` lies on the left face of
//! the first layer, `right` on the right face of the last, `start`, `end`, `top` and
//! `bottom` on every layer, `boundary-<n>` between the layers n and n + 1 (counted from 1 at
//! the left face, like `referenceLayerBoundary`), `notch` where a wall butting into it at a
//! T joint cuts a layer away.

use std::collections::BTreeSet;
use std::f64::consts::PI;

use geometry::{DisplayMesh, WallBody, WallEnd, WallTee};

mod support;
use support::PrismEngine;

/// Allowed deviation of the `f32` vertices from a plane face (metres).
const TOLERANCE: f64 = 1e-5;

/// A wall on z = 0.5 from (0, 0) to (4, 0), 2.8 m high, with layers of 0.1, 0.2 and 0.05
/// from its left face, which is its axis: the faces lie at y = 0, -0.1, -0.3 and -0.35.
fn three_layers() -> WallBody {
    WallBody {
        openings: Vec::new(),
        entity_id: "wall-001".to_string(),
        axis_start: [0.0, 0.0, 0.5],
        axis_end: [4.0, 0.0, 0.5],
        arc_angle: 0.0,
        layer_thicknesses: vec![0.1, 0.2, 0.05],
        layer_materials: vec![None, None, None],
        layer_priorities: Vec::new(),
        height: 2.8,
        reference_offset: 0.0,
        corners: Vec::new(),
        tees: Vec::new(),
        layer_kinds: Vec::new(),
        inclination: 0.0,
    }
}

/// The display meshes of the wall's layers, from its left face to its right one.
fn layer_meshes(wall: &WallBody) -> Vec<DisplayMesh> {
    wall.display_meshes(&PrismEngine)
        .expect("every layer should become a display mesh")
}

/// The names of the mesh's groups.
fn names(mesh: &DisplayMesh) -> BTreeSet<&str> {
    mesh.groups
        .iter()
        .map(|group| group.name.as_str())
        .collect()
}

fn set<'a>(names: &[&'a str]) -> BTreeSet<&'a str> {
    names.iter().copied().collect()
}

/// The corners of the triangles of the group `name` and their total area.
fn side(mesh: &DisplayMesh, name: &str) -> (Vec<[f64; 3]>, f64) {
    let group = mesh
        .groups
        .iter()
        .find(|group| group.name == name)
        .unwrap_or_else(|| panic!("the layer should have the side `{name}`: {:?}", names(mesh)));
    let vertex = |index: u32| {
        let at = index as usize * 3;
        [0, 1, 2].map(|axis| f64::from(mesh.positions[at + axis]))
    };
    let indices = &mesh.indices[group.start as usize..(group.start + group.count) as usize];
    let mut corners = Vec::new();
    let mut area = 0.0;
    for triangle in indices.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|corner| vertex(triangle[corner]));
        let [u, v] = [b, c].map(|point| [0, 1, 2].map(|axis| point[axis] - a[axis]));
        let normal = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        area += normal.iter().map(|value| value * value).sum::<f64>().sqrt() / 2.0;
        corners.extend([a, b, c]);
    }
    (corners, area)
}

/// The side `name` of the mesh lies where `distance` is 0 and has the area `area`.
#[track_caller]
fn assert_side(
    mesh: &DisplayMesh,
    name: &str,
    distance: impl Fn([f64; 3]) -> f64,
    area: f64,
    tolerance: f64,
) {
    let (corners, actual) = side(mesh, name);
    if let Some(corner) = corners
        .iter()
        .find(|&&corner| distance(corner).abs() > tolerance)
    {
        panic!("the side `{name}` should not reach {corner:?}");
    }
    assert!(
        (actual - area).abs() <= tolerance * 100.0,
        "the side `{name}` should have the area {area}, has {actual}"
    );
}

#[test]
fn the_layers_of_a_straight_wall_carry_the_sides_of_the_wall() {
    let meshes = layer_meshes(&three_layers());

    assert_eq!(meshes.len(), 3);
    let [first, middle, last] = [&meshes[0], &meshes[1], &meshes[2]];
    assert_eq!(
        names(first),
        set(&["left", "boundary-1", "start", "end", "top", "bottom"])
    );
    assert_eq!(
        names(middle),
        set(&["boundary-1", "boundary-2", "start", "end", "top", "bottom"])
    );
    assert_eq!(
        names(last),
        set(&["boundary-2", "right", "start", "end", "top", "bottom"])
    );
    let (length, height) = (4.0, 2.8);
    assert_side(first, "left", |[_, y, _]| y, length * height, TOLERANCE);
    assert_side(
        first,
        "boundary-1",
        |[_, y, _]| y + 0.1,
        length * height,
        TOLERANCE,
    );
    assert_side(
        middle,
        "boundary-1",
        |[_, y, _]| y + 0.1,
        length * height,
        TOLERANCE,
    );
    assert_side(
        last,
        "right",
        |[_, y, _]| y + 0.35,
        length * height,
        TOLERANCE,
    );
    for (mesh, thickness) in meshes.iter().zip([0.1, 0.2, 0.05]) {
        assert_side(mesh, "start", |[x, _, _]| x, thickness * height, TOLERANCE);
        assert_side(
            mesh,
            "end",
            |[x, _, _]| x - 4.0,
            thickness * height,
            TOLERANCE,
        );
        assert_side(
            mesh,
            "bottom",
            |[_, _, z]| z - 0.5,
            thickness * length,
            TOLERANCE,
        );
        assert_side(
            mesh,
            "top",
            |[_, _, z]| z - 3.3,
            thickness * length,
            TOLERANCE,
        );
    }
}

#[test]
fn the_layers_of_an_arc_wall_carry_the_sides_of_the_wall() {
    // A half circle bulging to the left from (0, 0) to (4, 0) around (2, 0), layers of
    // 0.08 around its axis: the left face is outside the bend at radius 2.12, the right
    // one inside at 1.88.
    let wall = WallBody {
        arc_angle: 180.0,
        layer_thicknesses: vec![0.08, 0.08, 0.08],
        reference_offset: 0.12,
        ..three_layers()
    };

    let meshes = layer_meshes(&wall);

    assert_eq!(meshes.len(), 3);
    assert_eq!(
        names(&meshes[0]),
        set(&["left", "boundary-1", "start", "end", "top", "bottom"])
    );
    assert_eq!(
        names(&meshes[2]),
        set(&["boundary-2", "right", "start", "end", "top", "bottom"])
    );
    let radius = |[x, y, _]: [f64; 3]| (x - 2.0).hypot(y);
    // The chords of the arc lie within a tenth of the chord tolerance of it.
    let curved = 1e-4;
    let height = 2.8;
    assert_side(
        &meshes[0],
        "left",
        |corner| radius(corner) - 2.12,
        PI * 2.12 * height,
        curved,
    );
    assert_side(
        &meshes[2],
        "right",
        |corner| radius(corner) - 1.88,
        PI * 1.88 * height,
        curved,
    );
    for mesh in &meshes {
        // The start is the radial line on the x axis left of the centre, the end right of
        // it.
        let (start, _) = side(mesh, "start");
        assert!(
            start
                .iter()
                .all(|&[x, y, _]| y.abs() < TOLERANCE && x < 1.0)
        );
        let (end, _) = side(mesh, "end");
        assert!(end.iter().all(|&[x, y, _]| y.abs() < TOLERANCE && x > 3.0));
        let (bottom, _) = side(mesh, "bottom");
        assert!(bottom.iter().all(|&[_, _, z]| (z - 0.5).abs() < TOLERANCE));
        let (top, _) = side(mesh, "top");
        assert!(top.iter().all(|&[_, _, z]| (z - 3.3).abs() < TOLERANCE));
    }
}

#[test]
fn the_through_wall_of_a_t_joint_keeps_left_and_right_over_both_pieces_of_its_layer() {
    // The through wall along x from 0 to 6, 0.2 thick around its axis, 3 m high; the
    // butting wall of higher priority comes up from (2, -3) and reaches through it, so
    // the through wall's layer lies in two pieces, from 0 to 1.9 and from 2.1 to 6.
    let through = WallBody {
        entity_id: "wall-a".to_string(),
        axis_start: [0.0, 0.0, 0.0],
        axis_end: [6.0, 0.0, 0.0],
        layer_thicknesses: vec![0.2],
        layer_materials: vec![None],
        layer_priorities: vec![100],
        height: 3.0,
        reference_offset: 0.1,
        ..three_layers()
    };
    let butting = WallBody {
        entity_id: "wall-b".to_string(),
        axis_start: [2.0, -3.0, 0.0],
        axis_end: [2.0, 0.0, 0.0],
        layer_priorities: vec![900],
        ..through.clone()
    };
    let through = WallBody {
        tees: vec![WallTee::Receives {
            partner: butting,
            partner_end: WallEnd::End,
        }],
        ..through
    };

    let meshes = layer_meshes(&through);

    assert_eq!(
        meshes.len(),
        1,
        "one display mesh for the layer and its pieces"
    );
    let mesh = &meshes[0];
    assert_eq!(
        names(mesh),
        set(&["left", "right", "start", "end", "notch", "top", "bottom"])
    );
    let pieces = (1.9 + 3.9) * 3.0;
    assert_side(mesh, "left", |[_, y, _]| y - 0.1, pieces, TOLERANCE);
    assert_side(mesh, "right", |[_, y, _]| y + 0.1, pieces, TOLERANCE);
    for name in ["left", "right"] {
        let (corners, _) = side(mesh, name);
        assert!(
            corners.iter().any(|&[x, _, _]| x < 1.0) && corners.iter().any(|&[x, _, _]| x > 3.0),
            "`{name}` should reach over both pieces"
        );
        assert!(
            !corners
                .iter()
                .any(|&[x, _, _]| x > 1.9 + TOLERANCE && x < 2.1 - TOLERANCE),
            "`{name}` should leave out the notch"
        );
    }
    // The sides of the notch, across the layer at x = 1.9 and 2.1.
    assert_side(
        mesh,
        "notch",
        |[x, _, _]| (x - 1.9).abs().min((x - 2.1).abs()),
        2.0 * 0.2 * 3.0,
        TOLERANCE,
    );
}
