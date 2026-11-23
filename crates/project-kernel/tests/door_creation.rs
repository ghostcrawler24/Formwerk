//! „Tür anlegen“ (#335): a new single-leaf hinged door in a wall, at the distance of its
//! anchor point along the axis, with its hinge side and swing side from the quadrant of the
//! second click and the values of the Werkzeug-Voreinstellungen, in one file in the folder of
//! the wall; its fields (leaf, block frame), the direction of rotation after DIN and the clear
//! size computed from them, the door in the old format, and its typed opening parameters.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewDoor, NewWall, OpeningAnchor, OpeningKind, ParameterSetting,
    ParameterValue, ProjectChange, ValidationStatus, WallSide, apply_change,
    derive_opening_parameters, load_project, object_parameters, parameter_list, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the wall `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m
/// high, on the ground Storey.
fn one_wall() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    fixture
}

/// „Tür anlegen“ in `wall-001` with its centre at `centre`, its hinge on `hinge` and its leaf
/// swinging to `swing`, with `parameters`.
fn create_door(
    centre: f64,
    hinge: WallSide,
    swing: WallSide,
    parameters: Vec<ParameterSetting>,
) -> ProjectChange {
    ProjectChange::CreateDoor(NewDoor {
        host_ref: "wall-001".to_string(),
        distance: centre,
        anchor: OpeningAnchor::Center,
        hinge_side: hinge,
        swing_side: swing,
        parameters,
    })
}

/// A door 0.9 m wide and 2.1 m high.
fn presets() -> Vec<ParameterSetting> {
    vec![
        ParameterSetting::number("width", 0.9),
        ParameterSetting::number("height", 2.1),
    ]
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

/// The value of the parameter `key` of `door-001` in the project at `path`.
fn value(path: &Path, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(path).unwrap();
    object_parameters(&snapshot, "door-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
        .value
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

#[test]
fn creating_a_door_writes_one_file_in_the_folder_of_its_wall_with_a_new_id() {
    let fixture = one_wall();

    let outcome = apply_change(
        fixture.path(),
        &create_door(2.0, WallSide::Left, WallSide::Right, presets()),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    // The door of 0.9 m has a clear width below 0.80 m, which is the hint „schmale Tür“ (#347),
    // and nothing else.
    let codes: Vec<_> = outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code())
        .collect();
    assert_eq!(codes, [Some("narrowDoor")]);
    assert_eq!(outcome.new_entity_ids(), ["door-001"]);
    assert_eq!(
        outcome
            .changed_records()
            .iter()
            .map(|record| record.path())
            .collect::<Vec<_>>(),
        [
            Path::new("objects/wall-001/door-001.json"),
            Path::new("id-counters.json")
        ]
    );
    assert_eq!(
        record_after(&outcome, "objects/wall-001/door-001.json"),
        json!({
            "id": "door-001",
            "recordSchemaVersion": 1,
            "type": "door",
            "role": "subblock",
            "name": "Tür",
            "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": {
                "opening": { "centerDistanceAlongHost": 2.0, "width": 0.9, "height": 2.1 },
                "installationGap": 0.01,
                "heightReference": "slabTop",
                "thresholdHeight": 0.0,
                "hingeSide": "left",
                "swingSide": "right",
                "insetReference": "center",
                "insetOffset": 0.0,
                "doorKind": "single",
                "leaf": { "kind": "plain", "thickness": 0.04 },
                "undercut": 0.01,
                "handle": true,
                "doorFrame": { "kind": "block", "width": 0.05, "depth": 0.1 },
                "swingSymbol": { "angle": 90.0, "arc": "solid" }
            }
        })
    );
    assert_eq!(
        create_door(2.0, WallSide::Left, WallSide::Right, presets())
            .describe()
            .title(),
        "Tür anlegen"
    );
}

#[test]
fn the_anchor_point_gives_the_centre_of_the_door() {
    for (anchor, centre) in [
        (OpeningAnchor::Left, 1.45),
        (OpeningAnchor::Center, 1.0),
        (OpeningAnchor::Right, 0.55),
    ] {
        let fixture = one_wall();

        let outcome = apply_change(
            fixture.path(),
            &ProjectChange::CreateDoor(NewDoor {
                host_ref: "wall-001".to_string(),
                distance: 1.0,
                anchor,
                hinge_side: WallSide::Left,
                swing_side: WallSide::Left,
                parameters: presets(),
            }),
        )
        .unwrap();

        assert_eq!(
            record_after(&outcome, "objects/wall-001/door-001.json")["parameters"]["opening"]["centerDistanceAlongHost"],
            json!(centre),
            "{anchor:?}"
        );
    }
}

#[test]
fn each_of_the_four_quadrants_gives_its_hinge_side_swing_side_and_direction_after_din() {
    // Seen from the swing side, a hinge at the edge nearer the start of the axis lies on the
    // right of the left face and on the left of the right face.
    for (hinge, swing, din) in [
        (WallSide::Left, WallSide::Left, "dinRight"),
        (WallSide::Right, WallSide::Left, "dinLeft"),
        (WallSide::Left, WallSide::Right, "dinLeft"),
        (WallSide::Right, WallSide::Right, "dinRight"),
    ] {
        let fixture = one_wall();

        let outcome =
            apply_change(fixture.path(), &create_door(2.0, hinge, swing, presets())).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Accepted);
        let parameters = &record_after(&outcome, "objects/wall-001/door-001.json")["parameters"];
        assert_eq!(
            parameters["hingeSide"],
            json!(hinge.value()),
            "{hinge:?} {swing:?}"
        );
        assert_eq!(
            parameters["swingSide"],
            json!(swing.value()),
            "{hinge:?} {swing:?}"
        );
        assert_eq!(value(fixture.path(), "hingeSide"), text(hinge.value()));
        assert_eq!(value(fixture.path(), "swingSide"), text(swing.value()));
        assert_eq!(
            value(fixture.path(), "handing"),
            text(din),
            "{hinge:?} {swing:?}"
        );
        assert!(
            parameters.get("handing").is_none(),
            "the direction is computed, never stored"
        );
    }
}

#[test]
fn the_clear_size_of_a_door_is_its_rough_opening_less_gap_and_block_frame() {
    let fixture = one_wall();
    apply_change(
        fixture.path(),
        &create_door(2.0, WallSide::Left, WallSide::Left, presets()),
    )
    .unwrap();

    // 0.9 less twice 1 cm of gap and 5 cm of frame; 2.1 less gap and frame at the head.
    assert_eq!(
        value(fixture.path(), "clearWidth"),
        Some(ParameterValue::Number(0.78))
    );
    assert_eq!(
        value(fixture.path(), "clearHeight"),
        Some(ParameterValue::Number(2.04))
    );
    let setting_it = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["door-001".to_string()],
            settings: vec![ParameterSetting::number("clearWidth", 1.0)],
        },
    );
    assert!(
        setting_it
            .unwrap_err()
            .to_string()
            .contains("clearWidth of a door is computed and cannot be set")
    );
}

#[test]
fn the_door_has_a_parameter_list_with_its_leaf_frame_and_swing() {
    let list = parameter_list("door").expect("the door has a parameter list");
    let keys: Vec<&str> = list
        .iter()
        .map(|parameter| parameter.key.as_str())
        .collect();

    assert_eq!(
        keys,
        [
            "width",
            "height",
            "installationGap",
            "clearWidth",
            "clearHeight",
            "heightReference",
            "heightAnchor",
            "thresholdHeight",
            "headHeight",
            "doorKind",
            "slidingKind",
            "slideTo",
            "overlap",
            "hingeSide",
            "swingSide",
            "handing",
            "insetReference",
            "insetOffset",
            "activeLeafShare",
            "leaf.kind",
            "leaf.thickness",
            "leaf.materialRef",
            "leaf.cutout.x",
            "leaf.cutout.y",
            "leaf.cutout.width",
            "leaf.cutout.height",
            "leaf.cutout.glazing",
            // The panels of a panelled leaf (#444).
            "leaf.panels.rows",
            "leaf.panels.columns",
            "leaf.panels.stileWidth",
            "leaf.panels.depth",
            "undercut",
            "handle",
            "doorFrame.kind",
            "doorFrame.width",
            "doorFrame.depth",
            "doorFrame.materialRef",
            "swingSymbol.angle",
            "swingSymbol.arc",
            "swingSymbol.pen",
            "interiorAngle",
            "exteriorAngle",
            "headAngle",
            "sillAngle",
            "rebateDepth",
            "wrapLayer",
            "layerRef",
            // The Door Type (#344).
            "typeRef",
            "renovationStatus",
            "description",
        ]
    );
    let read_only: Vec<&str> = list
        .iter()
        .filter(|parameter| parameter.read_only)
        .map(|parameter| parameter.key.as_str())
        .collect();
    assert_eq!(read_only, ["clearWidth", "clearHeight", "handing"]);
}

#[test]
fn a_door_in_the_old_format_stays_valid_and_reads_the_standard_values() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-wall-hosted-opening");
    let snapshot = load_project(&path).unwrap();

    assert_eq!(
        validate_project(&snapshot).status(),
        ValidationStatus::Valid
    );
    assert_eq!(value(&path, "hingeSide"), text("left"));
    assert_eq!(value(&path, "swingSide"), text("left"));
    assert_eq!(value(&path, "handing"), text("dinRight"));
    assert_eq!(
        value(&path, "leaf.thickness"),
        Some(ParameterValue::Number(0.04))
    );
    assert_eq!(
        value(&path, "doorFrame.width"),
        Some(ParameterValue::Number(0.05))
    );
    assert_eq!(
        value(&path, "clearWidth"),
        Some(ParameterValue::Number(0.78))
    );
}

#[test]
fn a_door_needs_a_wall_as_host_and_blocks_over_another_opening() {
    let fixture = one_wall();
    let unknown_wall = apply_change(
        fixture.path(),
        &ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-404".to_string(),
            distance: 1.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: presets(),
        }),
    );
    assert!(
        unknown_wall
            .unwrap_err()
            .to_string()
            .contains("door host wall-404 is no wall")
    );
    apply_change(
        fixture.path(),
        &create_door(2.0, WallSide::Left, WallSide::Left, presets()),
    )
    .unwrap();

    let over = apply_change(
        fixture.path(),
        &create_door(2.5, WallSide::Left, WallSide::Left, presets()),
    )
    .unwrap();

    assert_eq!(over.status(), ChangeStatus::Blocked);
    assert!(
        over.report()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code() == Some("openingsOverlap"))
    );
}

#[test]
fn the_typed_opening_parameters_of_a_door_give_its_sides_leaf_and_frame() {
    let fixture = one_wall();
    apply_change(
        fixture.path(),
        &create_door(1.0, WallSide::Right, WallSide::Left, presets()),
    )
    .unwrap();
    let snapshot = load_project(fixture.path()).unwrap();

    let openings = derive_opening_parameters(&snapshot);

    let [door] = openings.as_slice() else {
        panic!("one opening: {openings:?}");
    };
    assert_eq!(door.kind(), OpeningKind::Door);
    assert_eq!(door.bottom(), 0.0);
    assert_eq!(door.top(), 2.1);
    assert_eq!(door.ends(), [[0.55, 0.0], [1.45, 0.0]]);
    assert!(door.window().is_none());
    let parts = door.door().expect("a door has the parts of a door");
    assert_eq!(parts.hinge_side(), WallSide::Right);
    assert_eq!(parts.swing_side(), WallSide::Left);
    assert_eq!(parts.leaf().thickness(), 0.04);
    assert_eq!(parts.frame().width(), 0.05);
    assert_eq!(parts.frame().depth(), 0.1);
    assert_eq!(parts.clear_size(), [0.78, 2.04]);
    // The block frame 10 cm deep in the middle of the wall.
    assert_eq!(door.inset_faces(), [0.05, -0.05]);
}
