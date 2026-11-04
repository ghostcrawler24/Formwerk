//! The body of a door in the neutral code of `geometry` (#335): the closed leaf and the block
//! frame as extrusions in the frame of reference of the wall, one solid with the ID of the
//! door whose faces carry the names of its parts, its box as the Project Kernel derives it
//! from the rough opening, the installation gap and position, and its lines in the floor
//! plan: the cut frame, the opened leaf and its swing arc on the swing side.

use geometry::{DisplayMesh, DoorBody, PlanLine, PlanLineKind};
use project_kernel::{derive_opening_parameters, load_project};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

mod support;
use support::PrismEngine;

/// The body of the door `door-001` in the wall `wall-001` from (0, 0) to (4, 0) on z = 0,
/// 0.24 m thick round its axis and 2.8 m high, centred 2 m along it, 0.9 m wide and 2.1 m
/// high, with its hinge on `hinge` and swinging to `swing`; a block frame 5 cm wide and 10 cm
/// deep in the middle of the wall, a leaf 4 cm thick, 1 cm of installation gap.
fn body(hinge: &str, swing: &str) -> DoorBody {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        json!({
            "id": "wall-001", "recordSchemaVersion": 1, "type": "wall", "role": "block",
            "name": "Wand", "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
            "parameters": { "height": 2.8, "thickness": 0.24 }
        })
        .to_string(),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        json!({
            "id": "door-001", "recordSchemaVersion": 1, "type": "door", "role": "subblock",
            "name": "Tür", "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": {
                "opening": { "centerDistanceAlongHost": 2.0, "width": 0.9, "height": 2.1 },
                "thresholdHeight": 0.0,
                "hingeSide": hinge,
                "swingSide": swing
            }
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    DoorBody::from(&derive_opening_parameters(&snapshot)[0])
}

/// The display mesh of `body` by the engine without OpenCascade.
fn mesh(body: &DoorBody) -> DisplayMesh {
    body.display_mesh(&PrismEngine)
        .unwrap()
        .expect("the door has a body")
}

/// The box round the vertices of the triangles of the group `name` of `mesh`, as
/// `[min, max]`, rounded to 1e-6 m.
fn bounds(mesh: &DisplayMesh, name: &str) -> [[f64; 3]; 2] {
    let group = mesh
        .groups
        .iter()
        .find(|group| group.name == name)
        .unwrap_or_else(|| panic!("a group {name}"));
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for &index in &mesh.indices[group.start as usize..(group.start + group.count) as usize] {
        let start = index as usize * 3;
        let [low, high] = &mut bounds;
        for (axis, &value) in mesh.positions[start..start + 3].iter().enumerate() {
            low[axis] = low[axis].min(f64::from(value));
            high[axis] = high[axis].max(f64::from(value));
        }
    }
    bounds.map(|corner| corner.map(|value| (value * 1e6).round() / 1e6 + 0.0))
}

/// `point` rounded to 1e-6 m.
fn round([x, y]: [f64; 2]) -> [f64; 2] {
    [x, y].map(|value| (value * 1e6).round() / 1e6 + 0.0)
}

/// The lines of `lines` of the kind `kind`.
fn of_kind(lines: &[PlanLine], kind: PlanLineKind) -> Vec<&PlanLine> {
    lines.iter().filter(|line| line.kind == kind).collect()
}

#[test]
fn the_body_of_a_door_is_its_block_frame_and_its_closed_leaf_inside_the_rough_opening() {
    let body = body("left", "left");

    let mesh = mesh(&body);

    assert_eq!(mesh.entity_id, "door-001");
    let names: Vec<&str> = mesh
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(names, ["door-frame", "leaf"]);
    // The rough opening from 1.55 to 2.45 along x and up to 2.1, less 1 cm of gap; the frame
    // 10 cm deep in the middle of the wall, without a piece at the threshold.
    assert_eq!(
        bounds(&mesh, "door-frame"),
        [[1.56, -0.05, 0.0], [2.44, 0.05, 2.09]]
    );
    // The leaf fills the frame, flush with its face on the swing side (left, +y).
    assert_eq!(
        bounds(&mesh, "leaf"),
        [[1.61, 0.01, 0.0], [2.39, 0.05, 2.04]]
    );
}

#[test]
fn the_leaf_lies_at_the_face_of_the_frame_on_the_swing_side() {
    let mesh = mesh(&body("left", "right"));

    assert_eq!(
        bounds(&mesh, "leaf"),
        [[1.61, -0.05, 0.0], [2.39, -0.01, 2.04]]
    );
}

#[test]
fn in_plan_the_cut_jambs_are_contour_and_the_opened_leaf_with_its_arc_a_symbol() {
    let body = body("left", "left");

    let lines = body.plan_lines(1.1);

    // The two jambs, cut; the head lies above the cut plane, the closed leaf is not drawn.
    let contours = of_kind(&lines, PlanLineKind::Contour);
    assert_eq!(contours.len(), 2, "{lines:?}");
    assert_eq!(
        round(contours[0].points[0]),
        [1.56, -0.05],
        "{:?}",
        contours[0]
    );
    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    let [leaf, arc] = symbols.as_slice() else {
        panic!("the leaf and its arc: {lines:?}");
    };
    // The leaf opened square to the wall from its hinge at the jamb nearer the start, on the
    // face of the frame on the swing side, as long as the clear width.
    assert_eq!(
        leaf.points.iter().copied().map(round).collect::<Vec<_>>(),
        [[1.61, 0.05], [1.61, 0.83]]
    );
    // The arc from the opened leaf to the closed one round the hinge, its chords within 1 mm.
    assert_eq!(round(arc.points[0]), [1.61, 0.83]);
    assert_eq!(round(*arc.points.last().unwrap()), [2.39, 0.05]);
    for point in &arc.points {
        let radius = (point[0] - 1.61).hypot(point[1] - 0.05);
        assert!((radius - 0.78).abs() < 1e-9, "{point:?}");
    }
    let chord = (arc.points[1][0] - arc.points[0][0]).hypot(arc.points[1][1] - arc.points[0][1]);
    let sagitta = 0.78 - (0.78_f64.powi(2) - (chord / 2.0).powi(2)).sqrt();
    assert!(sagitta <= 0.001, "{sagitta}");
}

#[test]
fn the_symbol_follows_the_hinge_side_and_the_swing_side() {
    let lines = body("right", "right").plan_lines(1.1);

    let symbols = of_kind(&lines, PlanLineKind::Symbol);
    assert_eq!(
        symbols[0]
            .points
            .iter()
            .copied()
            .map(round)
            .collect::<Vec<_>>(),
        [[2.39, -0.05], [2.39, -0.83]]
    );
    assert_eq!(round(*symbols[1].points.last().unwrap()), [1.61, -0.05]);
}
