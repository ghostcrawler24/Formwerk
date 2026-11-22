//! „Fenster anlegen“ (#331): a new window in a wall, at the distance of its anchor point
//! (linke Kante, Mitte, rechte Kante) along the axis, with its exterior side and the values of
//! the Werkzeug-Voreinstellungen, in one file in the folder of the wall; the typed opening
//! parameters it is built from, and the wall that carries its openings in its cache key.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, NewWindow, OpeningAnchor, OpeningKind, ParameterSetting,
    ParameterValue, ProjectChange, Protrusion, ValidationStatus, WallSide, apply_change,
    derive_opening_parameters, derive_wall_parameters, load_project, parameter_list,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the walls `wall-001` from (0, 0) to (4, 0) and `wall-002` from
/// (0, 3) to (4, 3), 0.24 m thick and 2.8 m high, on the ground Storey.
fn two_walls() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for (start, end) in [([0.0, 0.0], [4.0, 0.0]), ([0.0, 3.0], [4.0, 3.0])] {
        let outcome = apply_change(
            fixture.path(),
            &ProjectChange::CreateWall(NewWall {
                base_storey: "storey-ground".to_string(),
                start,
                end,
                parameters: vec![
                    ParameterSetting::number("height", 2.8),
                    ParameterSetting::number("thickness", 0.24),
                ],
                connections: Default::default(),
            }),
        )
        .unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
    }
    fixture
}

/// „Fenster anlegen“ in `wall` with its anchor point `anchor` `distance` metres from the
/// start of the axis, the exterior on the left, with `parameters`.
fn create_window(
    wall: &str,
    distance: f64,
    anchor: OpeningAnchor,
    parameters: Vec<ParameterSetting>,
) -> ProjectChange {
    ProjectChange::CreateWindow(NewWindow {
        host_ref: wall.to_string(),
        distance,
        anchor,
        exterior_side: WallSide::Left,
        parameters,
    })
}

/// A window 1.2 m wide and 1.4 m high, 0.8 m above the floor of the wall.
fn presets() -> Vec<ParameterSetting> {
    vec![
        ParameterSetting::number("width", 1.2),
        ParameterSetting::number("height", 1.4),
        ParameterSetting::number("sillHeight", 0.8),
    ]
}

/// Paths of the records an outcome names.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<&Path> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect()
}

/// The record at `path` after `outcome`, as JSON.
fn record_after(outcome: &ChangeOutcome, path: &str) -> Value {
    let record = outcome
        .changed_records()
        .iter()
        .find(|record| record.path() == Path::new(path))
        .unwrap_or_else(|| panic!("{path} should be written"));
    serde_json::from_str(record.after().expect("the record is created")).unwrap()
}

#[test]
fn creating_a_window_writes_one_file_in_the_folder_of_its_wall_with_a_new_id() {
    let fixture = two_walls();

    let outcome = apply_change(
        fixture.path(),
        &create_window("wall-001", 2.0, OpeningAnchor::Center, presets()),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(
        outcome.report().diagnostics().is_empty(),
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(outcome.new_entity_ids(), ["window-001"]);
    assert_eq!(
        changed_paths(&outcome),
        [
            Path::new("objects/wall-001/window-001.json"),
            Path::new("id-counters.json")
        ]
    );
    assert_eq!(
        record_after(&outcome, "objects/wall-001/window-001.json"),
        json!({
            "id": "window-001",
            "recordSchemaVersion": 1,
            "type": "window",
            "role": "subblock",
            "name": "Fenster",
            "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": {
                "opening": { "centerDistanceAlongHost": 2.0, "width": 1.2, "height": 1.4 },
                "installationGap": 0.01,
                "sillHeight": 0.8,
                "exteriorSide": "left",
                "insetReference": "center",
                "insetOffset": 0.0,
                "windowKind": "standard",
                "frame": { "width": 0.07, "depth": 0.07 },
                "glazing": { "thickness": 0.024, "panes": 2 }
            }
        })
    );
    assert_eq!(
        create_window("wall-001", 2.0, OpeningAnchor::Center, presets())
            .describe()
            .title(),
        "Fenster anlegen"
    );
    // The wall itself stays as it was.
    let wall =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap();
    assert!(!wall.contains("window"), "{wall}");
}

#[test]
fn the_anchor_point_left_centre_or_right_gives_the_centre_of_the_window() {
    for (anchor, centre) in [
        (OpeningAnchor::Left, 2.6),
        (OpeningAnchor::Center, 2.0),
        (OpeningAnchor::Right, 1.4),
    ] {
        let fixture = two_walls();

        let outcome = apply_change(
            fixture.path(),
            &create_window("wall-001", 2.0, anchor, presets()),
        )
        .unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Accepted, "{anchor:?}");
        assert_eq!(
            record_after(&outcome, "objects/wall-001/window-001.json")["parameters"]["opening"]["centerDistanceAlongHost"],
            json!(centre),
            "{anchor:?}"
        );
    }
}

#[test]
fn a_window_without_presets_gets_the_standard_values_of_its_fields() {
    let fixture = two_walls();

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-002".to_string(),
            distance: 1.0,
            anchor: OpeningAnchor::Left,
            exterior_side: WallSide::Right,
            parameters: Vec::new(),
        }),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        record_after(&outcome, "objects/wall-002/window-001.json")["parameters"],
        json!({
            "opening": { "centerDistanceAlongHost": 1.5, "width": 1.0, "height": 1.25 },
            "installationGap": 0.01,
            "sillHeight": 0.9,
            "exteriorSide": "right",
            "insetReference": "center",
            "insetOffset": 0.0,
            "windowKind": "standard",
            "frame": { "width": 0.07, "depth": 0.07 },
            "glazing": { "thickness": 0.024, "panes": 2 }
        })
    );
}

#[test]
fn a_window_needs_a_wall_as_host_and_a_known_parameter() {
    let fixture = two_walls();

    let unknown_wall = apply_change(
        fixture.path(),
        &create_window("wall-404", 1.0, OpeningAnchor::Center, presets()),
    );
    let unknown_key = apply_change(
        fixture.path(),
        &create_window(
            "wall-001",
            1.0,
            OpeningAnchor::Center,
            vec![ParameterSetting::number("thickness", 0.3)],
        ),
    );

    assert!(
        unknown_wall
            .unwrap_err()
            .to_string()
            .contains("window host wall-404 is no wall"),
    );
    assert!(unknown_key.is_err());
    assert!(
        !fixture
            .path()
            .join("objects/wall-001/window-001.json")
            .exists(),
        "nothing is written"
    );
}

#[test]
fn a_window_over_another_one_is_blocked_by_the_overlap() {
    let fixture = two_walls();
    apply_change(
        fixture.path(),
        &create_window("wall-001", 2.0, OpeningAnchor::Center, presets()),
    )
    .unwrap();

    let outcome = apply_change(
        fixture.path(),
        &create_window("wall-001", 2.5, OpeningAnchor::Center, presets()),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert!(
        outcome
            .report()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == Some("openingsOverlap")),
        "{:?}",
        outcome.report().diagnostics()
    );
    assert!(
        !fixture
            .path()
            .join("objects/wall-001/window-002.json")
            .exists()
    );
}

#[test]
fn the_window_has_a_parameter_list_with_the_fields_of_its_opening_and_its_exterior_side() {
    let keys: Vec<String> = parameter_list("window")
        .expect("the window has a parameter list")
        .into_iter()
        .map(|parameter| parameter.key)
        .collect();

    for key in ["width", "height", "sillHeight", "exteriorSide", "layerRef"] {
        assert!(keys.contains(&key.to_string()), "{key} in {keys:?}");
    }
}

#[test]
fn a_window_in_the_old_format_stays_valid_and_reads_its_exterior_side_as_the_standard() {
    let snapshot = load_project(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-wall-hosted-opening"),
    )
    .unwrap();

    assert_eq!(
        validate_project(&snapshot).status(),
        ValidationStatus::Valid
    );
    let window = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == "window-001")
        .unwrap();
    let json = snapshot
        .record(window.record_path())
        .unwrap()
        .json()
        .unwrap();
    let module = project_kernel::component_module(window.kind()).unwrap();
    assert_eq!(
        module.read(&snapshot, json, "exteriorSide"),
        Some(ParameterValue::Text("left".to_string()))
    );
    assert_eq!(
        module.read(&snapshot, json, "width"),
        Some(ParameterValue::Number(1.0))
    );
}

#[test]
fn the_typed_opening_parameters_give_the_place_of_the_window_in_its_wall() {
    let fixture = two_walls();
    apply_change(
        fixture.path(),
        &create_window("wall-001", 1.0, OpeningAnchor::Left, presets()),
    )
    .unwrap();
    let snapshot = load_project(fixture.path()).unwrap();

    let openings = derive_opening_parameters(&snapshot);

    let [window] = openings.as_slice() else {
        panic!("one opening: {openings:?}");
    };
    assert_eq!(window.entity_id(), "window-001");
    assert_eq!(window.host_id(), "wall-001");
    assert_eq!(window.kind(), OpeningKind::Window);
    assert_eq!(window.center_distance(), 1.6);
    assert_eq!(window.width(), 1.2);
    assert_eq!(window.bottom(), 0.8);
    assert_eq!(window.top(), 2.2);
    assert_eq!(window.exterior_side(), Some(WallSide::Left));
    assert_eq!(window.ends(), [[1.0, 0.0], [2.2, 0.0]]);
    assert!(window.metadata().cache_key().contains("opening-parameters"));
    assert!(window.protrudes().is_empty());
}

#[test]
fn a_window_that_reaches_beyond_its_wall_is_created_and_one_off_it_is_blocked() {
    let fixture = two_walls();
    // Reaching beyond the wall is allowed (ADR 0018).
    let outcome = apply_change(
        fixture.path(),
        &create_window("wall-001", 3.8, OpeningAnchor::Center, presets()),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(
        derive_opening_parameters(&snapshot)[0].protrudes(),
        [Protrusion::End]
    );

    // Wholly beyond the end, it no longer touches the wall.
    let outcome = apply_change(
        fixture.path(),
        &create_window("wall-001", 6.0, OpeningAnchor::Center, presets()),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        derive_opening_parameters(&load_project(fixture.path()).unwrap()).len(),
        1
    );
}

#[test]
fn in_an_arc_wall_the_window_sits_on_the_chord_between_its_ends_on_the_arc() {
    let fixture = ProjectFixture::empty_project();
    // A half circle of radius 2 round (2, 0), bulging to the left (+y).
    fixture.write(
        "objects/wall-001/object.json",
        r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"Wand","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","axis":[[4.0,0.0,0.0],[0.0,0.0,0.0]],"arcAngle":-180},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );
    let length = std::f64::consts::PI * 2.0;
    let outcome = apply_change(
        fixture.path(),
        &create_window("wall-001", length / 2.0, OpeningAnchor::Center, presets()),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let snapshot = load_project(fixture.path()).unwrap();

    let openings = derive_opening_parameters(&snapshot);

    let [start, end] = openings[0].ends();
    let round = |point: [f64; 2]| point.map(|value| (value * 1e6).round() / 1e6 + 0.0);
    // A chord of 1.2 m on the arc of radius 2, centred on its top (2, -2) or (2, 2).
    let [x, y] = [0.6, (4.0_f64 - 0.36).sqrt()];
    let top_y = end[1].signum() * y;
    let mut ends = [round(start), round(end)];
    ends.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert_eq!(
        ends,
        [round([2.0 - x, top_y]), round([2.0 + x, top_y])],
        "{openings:?}"
    );
}

#[test]
fn the_cache_key_of_a_wall_changes_with_its_opening_and_not_with_one_of_another_wall() {
    let fixture = two_walls();
    let keys = |fixture: &ProjectFixture| {
        let snapshot = load_project(fixture.path()).unwrap();
        derive_wall_parameters(&snapshot)
            .into_iter()
            .map(|wall| {
                (
                    wall.entity_id().to_string(),
                    wall.metadata().cache_key().to_string(),
                    wall.openings().len(),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = keys(&fixture);

    apply_change(
        fixture.path(),
        &create_window("wall-001", 2.0, OpeningAnchor::Center, presets()),
    )
    .unwrap();
    let with_window = keys(&fixture);
    let path = fixture.path().join("objects/wall-001/window-001.json");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("\"width\": 1.2", "\"width\": 1.0")).unwrap();
    let wider = keys(&fixture);

    assert_ne!(
        before[0].1, with_window[0].1,
        "wall-001 changes with its window"
    );
    assert_eq!(before[1].1, with_window[1].1, "wall-002 does not");
    assert_ne!(with_window[0].1, wider[0].1);
    assert_eq!(with_window[1].1, wider[1].1);
    assert_eq!(
        with_window.iter().map(|wall| wall.2).collect::<Vec<_>>(),
        [1, 0],
        "the wall carries its openings"
    );
}
