//! The body of a window in the neutral code of `geometry` (#333): frame, glass and sills as
//! extrusions in the frame of reference of the wall, one solid with the ID of the window whose
//! faces carry the names of its parts, its box as the Project Kernel derives the frame from
//! the rough opening, the installation gap and position; the empty window; the window on the
//! chord of an arc wall; and its lines in the floor plan.

use geometry::{DisplayMesh, PlanLineKind, WindowBody};
use project_kernel::{derive_opening_parameters, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

mod support;
use support::PrismEngine;

/// The wall `wall-001` from (0, 0) to (4, 0) on z = 0, 0.24 m thick round its axis and 2.8 m
/// high, or with `arc_angle` on an arc.
fn wall(arc_angle: f64, axis: [[f64; 3]; 2]) -> Value {
    json!({
        "id": "wall-001", "recordSchemaVersion": 1, "type": "wall", "role": "block",
        "name": "Wand", "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": { "coordinateFrame": "project", "axis": axis, "arcAngle": arc_angle },
        "parameters": { "height": 2.8, "thickness": 0.24 }
    })
}

/// The body of the window `window-001` in `wall`, centred `center` along it, 1.2 m wide,
/// 1.4 m high, 0.8 m above its floor, the exterior on the left, with the further
/// `parameters`.
fn body_in(wall: Value, center: f64, parameters: Value) -> WindowBody {
    let fixture = ProjectFixture::empty_project();
    fixture.write("objects/wall-001/object.json", wall.to_string());
    let mut window_parameters = json!({
        "opening": { "centerDistanceAlongHost": center, "width": 1.2, "height": 1.4 },
        "sillHeight": 0.8,
        "exteriorSide": "left"
    });
    for (key, value) in parameters.as_object().unwrap() {
        window_parameters[key] = value.clone();
    }
    fixture.write(
        "objects/wall-001/window-001.json",
        json!({
            "id": "window-001", "recordSchemaVersion": 1, "type": "window", "role": "subblock",
            "name": "Fenster", "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": window_parameters
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let openings = derive_opening_parameters(&snapshot);
    WindowBody::from(&openings[0])
}

/// The body of a window in the straight wall, centred 2 m along it.
fn body(parameters: Value) -> WindowBody {
    body_in(
        wall(0.0, [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]),
        2.0,
        parameters,
    )
}

/// The display mesh of `body` by the engine without OpenCascade.
fn mesh(body: &WindowBody) -> DisplayMesh {
    body.display_mesh(&PrismEngine)
        .unwrap()
        .expect("the window has a body")
}

/// The names of the groups of `mesh`.
fn names(mesh: &DisplayMesh) -> Vec<&str> {
    mesh.groups
        .iter()
        .map(|group| group.name.as_str())
        .collect()
}

/// The box round the vertices of the triangles of the group `name` of `mesh`, or of all of
/// them, as `[min, max]`, rounded to 1e-6 m.
fn bounds(mesh: &DisplayMesh, name: Option<&str>) -> [[f64; 3]; 2] {
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    let indices: Vec<u32> = match name {
        None => mesh.indices.clone(),
        Some(name) => {
            let group = mesh
                .groups
                .iter()
                .find(|group| group.name == name)
                .unwrap_or_else(|| panic!("a group {name}: {:?}", names(mesh)));
            mesh.indices[group.start as usize..(group.start + group.count) as usize].to_vec()
        }
    };
    for index in indices {
        let start = index as usize * 3;
        let vertex = &mesh.positions[start..start + 3];
        let [low, high] = &mut bounds;
        for ((low, high), &value) in low.iter_mut().zip(high.iter_mut()).zip(vertex) {
            *low = low.min(f64::from(value));
            *high = high.max(f64::from(value));
        }
    }
    bounds.map(|corner| corner.map(|value| (value * 1e6).round() / 1e6 + 0.0))
}

#[test]
fn the_body_of_a_window_is_its_frame_with_the_glass_inside_the_rough_opening_less_the_gap() {
    let body = body(json!({}));

    let mesh = mesh(&body);

    assert_eq!(mesh.entity_id, "window-001");
    assert_eq!(names(&mesh), ["frame", "glass"]);
    // The rough opening from 1.4 to 2.6 along x and from 0.8 to 2.2 up, less 1 cm of gap; the
    // frame 7 cm deep in the middle of the wall.
    assert_eq!(
        bounds(&mesh, None),
        [[1.41, -0.035, 0.81], [2.59, 0.035, 2.19]]
    );
    // The glass 2.4 cm thick inside the frame 7 cm wide.
    assert_eq!(
        bounds(&mesh, Some("glass")),
        [[1.48, -0.012, 0.88], [2.52, 0.012, 2.12]]
    );
}

#[test]
fn the_frame_lies_by_its_installation_position_and_its_widths_are_seen_from_outside() {
    let body = body(json!({
        "installationGap": 0.0,
        "insetReference": "exterior",
        "insetOffset": 0.02,
        "frame": { "widths": { "top": 0.1, "bottom": 0.12, "left": 0.05, "right": 0.08 }, "depth": 0.06 }
    }));

    let mesh = mesh(&body);

    // From the exterior face at y = 0.12, 2 cm into the wall and 6 cm deep.
    assert_eq!(bounds(&mesh, None), [[1.4, 0.04, 0.8], [2.6, 0.1, 2.2]]);
    // Seen from outside on the left face, its left is the end of the axis.
    assert_eq!(
        bounds(&mesh, Some("glass")),
        [[1.48, 0.058, 0.92], [2.55, 0.082, 2.1]]
    );
}

#[test]
fn the_sills_lie_on_the_bottom_of_the_rough_opening_and_reach_beyond_the_faces_of_the_wall() {
    let body = body(json!({
        "sillInterior": { "projection": 0.03, "thickness": 0.025, "sideOverhang": 0.02 },
        "sillExterior": {}
    }));

    let mesh = mesh(&body);

    assert_eq!(
        names(&mesh),
        ["frame", "glass", "sill-interior", "sill-exterior"]
    );
    // Inside from the frame to 3 cm beyond the interior face at y = -0.12.
    assert_eq!(
        bounds(&mesh, Some("sill-interior")),
        [[1.38, -0.15, 0.8], [2.62, -0.035, 0.825]]
    );
    // Outside with the standard values: 5 cm beyond, 3 cm thick, 2 cm to the sides.
    assert_eq!(
        bounds(&mesh, Some("sill-exterior")),
        [[1.38, 0.035, 0.8], [2.62, 0.17, 0.83]]
    );
}

#[test]
fn a_window_of_a_type_has_the_frame_and_the_sill_of_its_type_where_it_has_none_of_its_own() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        wall(0.0, [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]).to_string(),
    );
    // The Window Type (#344) with a frame 9 cm deep and the outside sill; the window has its
    // own glazing.
    fixture.write(
        "cad/window-types.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [{
                "id": "window-type-001", "code": "F01", "name": "Holz-Metall",
                "values": { "frame": { "depth": 0.09 }, "glazing": { "thickness": 0.05 }, "sillExterior": {} }
            }]
        })
        .to_string(),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        json!({
            "id": "window-001", "recordSchemaVersion": 1, "type": "window", "role": "subblock",
            "name": "Fenster", "layerRef": "layer-001",
            "references": { "hostRef": "wall-001", "typeRef": "window-type-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": {
                "opening": { "centerDistanceAlongHost": 2.0, "width": 1.2, "height": 1.4 },
                "sillHeight": 0.8,
                "exteriorSide": "left",
                "glazing": { "thickness": 0.024 }
            }
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).unwrap();

    let mesh = mesh(&WindowBody::from(&derive_opening_parameters(&snapshot)[0]));

    assert_eq!(names(&mesh), ["frame", "glass", "sill-exterior"]);
    assert_eq!(
        bounds(&mesh, Some("frame")),
        [[1.41, -0.045, 0.81], [2.59, 0.045, 2.19]]
    );
    // The glass of the window, not of the type.
    assert_eq!(
        bounds(&mesh, Some("glass")),
        [[1.48, -0.012, 0.88], [2.52, 0.012, 2.12]]
    );
}

#[test]
fn an_empty_window_has_no_frame_and_no_glass_but_its_sills() {
    let empty = body(json!({ "windowKind": "empty" }));
    let with_sill = body(json!({ "windowKind": "empty", "sillExterior": {} }));

    assert_eq!(empty.solid(), None);
    assert_eq!(empty.display_mesh(&PrismEngine).unwrap(), None);
    let mesh = mesh(&with_sill);
    assert_eq!(names(&mesh), ["sill-exterior"]);
    // From the plane of the installation position, the middle of the wall.
    assert_eq!(bounds(&mesh, None), [[1.38, 0.0, 0.8], [2.62, 0.17, 0.83]]);
}

#[test]
fn in_an_arc_wall_the_window_stands_on_the_chord_between_its_ends() {
    // A half circle of radius 2 round (2, 0), the window in its middle.
    let body = body_in(
        wall(-180.0, [[4.0, 0.0, 0.0], [0.0, 0.0, 0.0]]),
        std::f64::consts::PI,
        json!({}),
    );

    let [[x_min, y_min, _], [x_max, y_max, _]] = bounds(&mesh(&body), None);

    // The chord of 1.2 m at y = ±sqrt(4 - 0.36), where both ends lie; the frame 7 cm deep
    // round it.
    let round = |value: f64| (value * 1e6).round() / 1e6 + 0.0;
    let chord = body.ends[0][1];
    assert_eq!(round(chord.abs()), round((4.0_f64 - 0.36).sqrt()));
    assert_eq!(round(body.ends[1][1]), round(chord));
    assert_eq!([x_min, x_max], [1.41, 2.59]);
    assert_eq!([y_min, y_max], [round(chord - 0.035), round(chord + 0.035)]);
}

#[test]
fn in_plan_the_cut_parts_of_the_window_are_contour_and_those_below_the_cut_view_lines() {
    let body = body(json!({ "sillExterior": {} }));

    let lines = body.plan_lines(1.1);

    let of = |kind: PlanLineKind| lines.iter().filter(|line| line.kind == kind).count();
    // The two jambs and the glass are cut; the bottom of the frame and the sill lie below the
    // cut plane, the head above it.
    assert_eq!(of(PlanLineKind::Contour), 3);
    assert_eq!(of(PlanLineKind::View), 2);
    let rounded = |points: &[[f64; 2]]| {
        points
            .iter()
            .map(|point| point.map(|value| (value * 1e9).round() / 1e9 + 0.0))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        rounded(&lines[0].points),
        [
            [1.41, -0.035],
            [1.48, -0.035],
            [1.48, 0.035],
            [1.41, 0.035],
            [1.41, -0.035]
        ]
    );
    // Above the window nothing of it is cut; below it everything is seen.
    assert!(
        body.plan_lines(2.5)
            .iter()
            .all(|line| line.kind == PlanLineKind::View)
    );
    assert!(body.plan_lines(0.5).is_empty());
}

/// The division of a window 1.2 m wide (#341): a mullion 8 cm wide in its middle and a
/// transom 6 cm wide 1.0 m above the bottom of the frame, below it a field that turns and one
/// that tilts and turns, above it two fixed ones.
fn divided() -> Value {
    json!({
        "division": {
            "mullions": [{ "position": 0.59, "width": 0.08 }],
            "transoms": [{ "position": 1.0, "width": 0.06 }],
            "fields": [
                [{ "operation": "turn", "hinge": "left" }, { "operation": "tiltTurn", "hinge": "right" }],
                [{ "operation": "fixed" }, { "operation": "fixed" }]
            ]
        }
    })
}

#[test]
fn a_divided_window_has_its_mullions_transoms_sashes_and_a_glass_in_each_field() {
    let body = body(divided());

    let mesh = mesh(&body);

    assert_eq!(
        names(&mesh),
        ["frame", "mullion", "transom", "sash", "glass"]
    );
    // The frame from 1.41 to 2.59 along x and from 0.81 to 2.19 up; seen from outside on the
    // left face its left is the end of the axis, so the mullion 0.55 to 0.63 from its left
    // lies from 2.04 to 1.96, the whole height inside the frame.
    assert_eq!(
        bounds(&mesh, Some("mullion")),
        [[1.96, -0.035, 0.88], [2.04, 0.035, 2.12]]
    );
    // The transom between the frame and the mullion on either side, 0.97 to 1.03 above the
    // bottom of the frame.
    assert_eq!(
        bounds(&mesh, Some("transom")),
        [[1.48, -0.035, 1.78], [2.52, 0.035, 1.84]]
    );
    // The sashes of the two fields below the transom, as deep as the frame.
    assert_eq!(
        bounds(&mesh, Some("sash")),
        [[1.48, -0.035, 0.88], [2.52, 0.035, 1.78]]
    );
    // The glass 5 cm inside the sashes below, in the fixed fields up to the frame.
    assert_eq!(
        bounds(&mesh, Some("glass")),
        [[1.48, -0.012, 0.93], [2.52, 0.012, 2.12]]
    );
}

#[test]
fn a_transom_alone_makes_a_fanlight_above_one_field() {
    let body = body(json!({
        "division": { "transoms": [{ "position": 1.0, "width": 0.06 }] }
    }));

    let mesh = mesh(&body);

    // No mullion and no sash: both fields are fixed.
    assert_eq!(names(&mesh), ["frame", "transom", "glass"]);
    assert_eq!(
        bounds(&mesh, Some("transom")),
        [[1.48, -0.035, 1.78], [2.52, 0.035, 1.84]]
    );
}

#[test]
fn in_plan_the_cut_mullion_and_the_glass_of_each_field_are_contour() {
    let body = body(json!({
        "division": { "mullions": [{ "position": 0.59, "width": 0.08 }] }
    }));

    let lines = body.plan_lines(1.1);

    let of = |kind: PlanLineKind| lines.iter().filter(|line| line.kind == kind).count();
    // The two jambs, the mullion and the glass of both fields are cut; the bottom of the
    // frame lies below.
    assert_eq!(of(PlanLineKind::Contour), 5);
    assert_eq!(of(PlanLineKind::View), 1);
}

#[test]
fn a_round_window_has_a_round_frame_and_glass_cut_as_wide_as_they_are_at_the_plane() {
    // #439: a circle of 1.2 m round 1.4 m above the floor, from 1.4 to 2.6 along x; the frame
    // from 0.59 m to 0.52 m round its centre, the glass inside it.
    let body = body(json!({ "shape": "round", "opening": {
        "centerDistanceAlongHost": 2.0, "width": 1.2, "height": 1.2
    } }));
    let rounded = |points: &[[f64; 2]]| {
        points
            .iter()
            .map(|point| point.map(|value| (value * 1e9).round() / 1e9 + 0.0))
            .collect::<Vec<_>>()
    };
    let contours = |cut_z: f64| -> Vec<Vec<[f64; 2]>> {
        body.plan_lines(cut_z)
            .iter()
            .filter(|line| line.kind == PlanLineKind::Contour)
            .map(|line| rounded(&line.points))
            .collect()
    };
    let strip = |from: f64, to: f64, half: f64| {
        rounded(&[
            [from, -half],
            [to, -half],
            [to, half],
            [from, half],
            [from, -half],
        ])
    };

    // Through the centre: the frame on either side of the glass.
    assert_eq!(
        contours(1.4),
        [
            strip(1.41, 1.48, 0.035),
            strip(2.52, 2.59, 0.035),
            strip(1.48, 2.52, 0.012),
        ]
    );
    // Above the glass the frame is one piece: half the chord √(0.59² − 0.55²).
    let half = (0.59f64 * 0.59 - 0.55 * 0.55).sqrt();
    assert_eq!(contours(1.95), [strip(2.0 - half, 2.0 + half, 0.035)]);
}
