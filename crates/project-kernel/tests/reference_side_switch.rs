//! „Bezugsseite umschalten“ (`SwitchReferenceSides`): each wall named goes from `left` to
//! `center` to `right` and back to `left`. Its body stays where it is: the axis jumps to the
//! new reference line, by half the thickness or the whole of it across the axis. `layer` and
//! `free` go to `left`.

use project_kernel::{
    ChangeStatus, NewWall, ProjectChange, ProjectKernelError, WallConnections, WallEnd, WallEndRef,
    apply_change, derive_project_outputs, load_project, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

fn switch_reference_sides(wall_ids: &[&str]) -> ProjectChange {
    ProjectChange::SwitchReferenceSides(wall_ids.iter().map(|id| id.to_string()).collect())
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// `apply_change` of `change`, which must be accepted.
fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> project_kernel::ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

/// A project with walls made by „Wand anlegen“ from `start` to `end`, 0.24 m thick.
fn project_with_walls(walls: &[([f64; 2], [f64; 2])]) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for &(start, end) in walls {
        accept(
            &fixture,
            &ProjectChange::CreateWall(NewWall {
                base_storey: "storey-ground".to_string(),
                start,
                end,
                parameters: vec![
                    project_kernel::ParameterSetting::number("height", 2.8),
                    project_kernel::ParameterSetting::number("thickness", 0.24),
                ],
                connections: WallConnections::default(),
            }),
        );
    }
    fixture
}

/// Bounding box `[min, max]` of the 3D Object `entity_id`, as the kernel derives it.
fn bounding_box(fixture: &ProjectFixture, entity_id: &str) -> [[f64; 3]; 2] {
    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());
    let geometry = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == entity_id)
        .unwrap_or_else(|| panic!("{entity_id} has a bounding box"));
    [
        *geometry.bounding_box().min(),
        *geometry.bounding_box().max(),
    ]
}

/// Asserts that the bounding boxes `actual` and `expected` agree within 1e-9 m.
fn assert_same_box(actual: [[f64; 3]; 2], expected: [[f64; 3]; 2], what: &str) {
    let agree = actual
        .iter()
        .flatten()
        .zip(expected.iter().flatten())
        .all(|(a, e)| (a - e).abs() <= 1e-9);
    assert!(agree, "{what}: {actual:?} instead of {expected:?}");
}

#[test]
fn switching_from_center_to_right_moves_the_axis_by_half_the_thickness_and_keeps_the_body() {
    let fixture = project_with_walls(&[([0.0, 0.0], [4.0, 0.0])]);
    let body = [[0.0, -0.12, 0.0], [4.0, 0.12, 2.8]];
    assert_same_box(bounding_box(&fixture, "wall-001"), body, "before");

    let outcome = accept(&fixture, &switch_reference_sides(&["wall-001"]));

    // Seen from start to end, right is −y: the axis becomes the right long edge.
    assert_eq!(
        read(&fixture, WALL_001),
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        -0.12,
        0.0
      ],
      [
        4.0,
        -0.12,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "cutContourPen": 1,
    "referenceSide": "right"
  }
}
"#
    );
    assert_same_box(bounding_box(&fixture, "wall-001"), body, "the body stays");
    assert_eq!(changed_paths(&outcome), [WALL_001]);
}

/// The paths of the records `outcome` changed, in its order.
fn changed_paths(outcome: &project_kernel::ChangeOutcome) -> Vec<&str> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_str().unwrap())
        .collect()
}

#[test]
fn three_switches_lead_back_to_the_start_with_the_body_in_place_and_undo_restores_each_file_byte_for_byte()
 {
    // Diagonal, 5 m long: its left unit vector is (−0.8, 0.6).
    let fixture = project_with_walls(&[([1.0, 1.0], [4.0, 5.0])]);
    let body = bounding_box(&fixture, "wall-001");
    let mut texts = vec![read(&fixture, WALL_001)];
    let mut undos = Vec::new();

    for (side, start) in [
        ("right", "1.096,\n        0.928"),
        ("left", "0.904,\n        1.072"),
        ("center", "1.0,\n        1.0"),
    ] {
        let outcome = accept(&fixture, &switch_reference_sides(&["wall-001"]));
        let text = read(&fixture, WALL_001);
        assert!(
            text.contains(&format!("\"referenceSide\": \"{side}\"")),
            "{text}"
        );
        assert!(
            text.contains(&format!("      [\n        {start},\n")),
            "{text}"
        );
        assert_same_box(bounding_box(&fixture, "wall-001"), body, side);
        texts.push(text);
        undos.push(outcome.undo().unwrap().clone());
    }
    assert_eq!(texts[3], texts[0], "back at the start");

    for (undo, text) in undos.iter().rev().zip(texts.iter().rev().skip(1)) {
        accept(&fixture, undo);
        assert_eq!(&read(&fixture, WALL_001), text);
    }
}

const WALL_002: &str = "objects/wall-002/object.json";

/// A project with `wall-001` from (0, 0) to (4, 0) and `wall-002` from (4, 0) to `end`,
/// its start connected to the end of `wall-001`.
fn project_with_connected_walls(end: [f64; 2]) -> ProjectFixture {
    let fixture = project_with_walls(&[([0.0, 0.0], [4.0, 0.0])]);
    accept(
        &fixture,
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [4.0, 0.0],
            end,
            parameters: vec![
                project_kernel::ParameterSetting::number("height", 2.8),
                project_kernel::ParameterSetting::number("thickness", 0.24),
            ],
            connections: WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                end: Vec::new(),
                ..WallConnections::default()
            },
        }),
    );
    assert!(read(&fixture, WALL_001).contains("\"connections\""));
    fixture
}

/// The `references.connections` of the record `text`, as text; empty without any.
fn connections_of(text: &str) -> &str {
    text.find("\"connections\"").map_or("", |start| {
        &text[start..text.find("\"placement\"").unwrap()]
    })
}

/// The axis of the record at `path`, `[[x, y, z]; 2]`.
fn axis_of(fixture: &ProjectFixture, path: &str) -> serde_json::Value {
    let json: serde_json::Value = serde_json::from_str(&read(fixture, path)).unwrap();
    json["placement"]["axis"].clone()
}

#[test]
fn an_l_corner_stays_and_the_partner_end_moves_along_its_axis_to_the_new_corner() {
    // A corner: wall-002 goes up from the end of wall-001.
    let fixture = project_with_connected_walls([4.0, 3.0]);
    let before = [read(&fixture, WALL_001), read(&fixture, WALL_002)];

    let outcome = accept(&fixture, &switch_reference_sides(&["wall-001"]));

    // `right` along +x: the reference line of wall-001 jumps from y = 0 to y = -0.12, and
    // the start of wall-002 follows down its own axis to meet it there.
    assert_eq!(
        axis_of(&fixture, WALL_001),
        serde_json::json!([[0.0, -0.12, 0.0], [4.0, -0.12, 0.0]])
    );
    assert_eq!(
        axis_of(&fixture, WALL_002),
        serde_json::json!([[4.0, -0.12, 0.0], [4.0, 3.0, 0.0]])
    );
    for (path, before) in [WALL_001, WALL_002].into_iter().zip(before) {
        let text = read(&fixture, path);
        assert_ne!(connections_of(&text), "", "{path}");
        assert_eq!(connections_of(&text), connections_of(&before), "{path}");
    }
    assert_eq!(changed_paths(&outcome), [WALL_001, WALL_002]);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn an_l_corner_of_two_switched_walls_goes_to_where_both_new_reference_lines_cross() {
    let fixture = project_with_connected_walls([4.0, 3.0]);

    accept(&fixture, &switch_reference_sides(&["wall-001", "wall-002"]));

    // wall-001 to y = -0.12 as above; wall-002 along +y to `right`, x = 4.12.
    assert_eq!(
        axis_of(&fixture, WALL_001),
        serde_json::json!([[0.0, -0.12, 0.0], [4.12, -0.12, 0.0]])
    );
    assert_eq!(
        axis_of(&fixture, WALL_002),
        serde_json::json!([[4.12, -0.12, 0.0], [4.12, 3.0, 0.0]])
    );
    assert_ne!(connections_of(&read(&fixture, WALL_001)), "");
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_new_reference_side_in_the_settings_keeps_the_l_corner_too() {
    let fixture = project_with_connected_walls([4.0, 3.0]);

    accept(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-001".to_string()],
            settings: vec![project_kernel::ParameterSetting {
                key: "referenceSide".to_string(),
                value: Some(project_kernel::ParameterValue::Text("left".to_string())),
            }],
        },
    );

    // `left` along +x: the reference line jumps to y = 0.12, and wall-002 gets shorter.
    assert_eq!(
        axis_of(&fixture, WALL_001),
        serde_json::json!([[0.0, 0.12, 0.0], [4.0, 0.12, 0.0]])
    );
    assert_eq!(
        axis_of(&fixture, WALL_002),
        serde_json::json!([[4.0, 0.12, 0.0], [4.0, 3.0, 0.0]])
    );
    assert_ne!(connections_of(&read(&fixture, WALL_002)), "");
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

#[test]
fn a_connection_whose_ends_still_meet_stays() {
    // In line: both axes jump by the same distance, so the ends meet again.
    let fixture = project_with_connected_walls([8.0, 0.0]);
    let before = [read(&fixture, WALL_001), read(&fixture, WALL_002)];

    accept(&fixture, &switch_reference_sides(&["wall-001", "wall-002"]));

    for (path, before) in [WALL_001, WALL_002].into_iter().zip(before) {
        let text = read(&fixture, path);
        assert!(text.contains("\"referenceSide\": \"right\""), "{text}");
        assert_ne!(connections_of(&text), "", "{path}");
        assert_eq!(connections_of(&text), connections_of(&before), "{path}");
    }
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
}

/// The wall `wall-001` hosting `window-001` and `door-001`, in the host's coordinate frame.
fn project_with_hosted_openings() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        WALL_001,
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        ),
    );
    fixture.write(
        "objects/wall-001/door-001.json",
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json"),
    );
    fixture
}

#[test]
fn hosted_windows_and_doors_stay_at_their_place_in_the_body_and_their_files_unchanged() {
    let fixture = project_with_hosted_openings();
    let openings = ["window-001", "door-001"];
    let boxes = openings.map(|id| bounding_box(&fixture, id));
    let files_before = fixture.files();

    let outcome = accept(&fixture, &switch_reference_sides(&["wall-001"]));

    for (id, before) in openings.into_iter().zip(boxes) {
        assert_same_box(bounding_box(&fixture, id), before, id);
    }
    assert_eq!(changed_paths(&outcome), [WALL_001]);
    let unchanged = |files: Vec<(String, String)>| {
        files
            .into_iter()
            .filter(|(path, _)| path != WALL_001)
            .collect::<Vec<_>>()
    };
    assert_eq!(unchanged(fixture.files()), unchanged(files_before));
}

#[test]
fn switching_nothing_an_unknown_id_or_a_component_that_is_no_wall_is_an_invalid_change() {
    let fixture = project_with_hosted_openings();
    let files_before = fixture.files();

    for (wall_ids, reason) in [
        (
            vec![],
            "switching the Reference Side needs at least one wall",
        ),
        (
            vec!["wall-001", "wall-009"],
            "wall-009 is no 3D Object of the project",
        ),
        (
            vec!["window-001"],
            "window-001 is no wall and has no Reference Side",
        ),
    ] {
        let error = apply_change(fixture.path(), &switch_reference_sides(&wall_ids)).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{wall_ids:?}: {error:?}"
        );
        assert_eq!(fixture.files(), files_before, "{wall_ids:?}");
    }
}

#[test]
fn a_wall_on_a_layer_boundary_or_free_goes_to_left_and_keeps_its_body() {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "assemblies",
        "building-materials",
        "surfaces",
        "hatch-patterns",
        "pen-sets",
    ] {
        let path = format!("cad/{kind}.json");
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/valid-thickness-rules")
                .join(&path),
        )
        .unwrap();
        fixture.write(&path, text);
    }
    // Along +x, 0.015 + 0.2 + 0.015: on the first boundary the left face lies at y = 0.015;
    // free 0.1 from the left face, at y = 1.1.
    for (id, y, reference) in [
        (
            "wall-001",
            0.0,
            r#""referenceSide":"layer","referenceLayerBoundary":1"#,
        ),
        (
            "wall-002",
            1.0,
            r#""referenceSide":"free","referenceOffset":0.1"#,
        ),
    ] {
        fixture.write(
            &format!("objects/{id}/object.json"),
            format!(
                r#"{{"id":"{id}","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0.0,{y:.1},0.0],[4.0,{y:.1},0.0]]}},"parameters":{{"height":2.8,"assemblyRef":"assembly-exterior-wall",{reference}}}}}"#
            ),
        );
    }
    let bodies = [
        bounding_box(&fixture, "wall-001"),
        bounding_box(&fixture, "wall-002"),
    ];

    accept(&fixture, &switch_reference_sides(&["wall-001", "wall-002"]));

    for (id, left_face, body) in [("wall-001", 0.015, bodies[0]), ("wall-002", 1.1, bodies[1])] {
        let json: serde_json::Value =
            serde_json::from_str(&read(&fixture, &format!("objects/{id}/object.json"))).unwrap();
        assert_eq!(json["parameters"]["referenceSide"], "left", "{id}");
        assert_eq!(
            json["parameters"].get("referenceLayerBoundary"),
            None,
            "{id}"
        );
        assert_eq!(json["parameters"].get("referenceOffset"), None, "{id}");
        // The axis is the left face now.
        assert_eq!(
            json["placement"]["axis"],
            serde_json::json!([[0.0, left_face, 0.0], [4.0, left_face, 0.0]]),
            "{id}"
        );
        assert_same_box(bounding_box(&fixture, id), body, id);
    }
}
