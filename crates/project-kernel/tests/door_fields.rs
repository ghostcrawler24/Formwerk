//! Die Tür im Detail (#336): the fields of the door beyond those of „Tür setzen“ (#335) – one
//! or two leaves with the share of the active leaf, the kind of the leaf with its glazed
//! cutout, the undercut and the handle, the kind of the frame and the swing symbol – their
//! conditions and bounds, the clear size of a double door and of a wraparound frame, and the
//! typed parts of the door.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, DoorFrameKind, DoorKind, LeafKind, NewDoor, NewWall,
    OpeningAnchor, ParameterCondition, ParameterSetting, ParameterValue, ProjectChange, SwingArc,
    WallSide, apply_change, derive_opening_parameters, load_project, object_parameters,
    parameter_list,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the wall `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m
/// high, and in it `door-001` centred 2 m along it, 0.9 m wide and 2.1 m high, its hinge on
/// the left and swinging to the left, with the standard values and `parameters`.
fn door(parameters: Vec<ParameterSetting>) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let wall = apply_change(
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
    assert_eq!(wall.status(), ChangeStatus::Accepted);
    let mut settings = vec![
        ParameterSetting::number("width", 0.9),
        ParameterSetting::number("height", 2.1),
    ];
    settings.extend(parameters);
    let door = apply_change(
        fixture.path(),
        &ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: settings,
        }),
    )
    .unwrap();
    assert_eq!(
        door.status(),
        ChangeStatus::Accepted,
        "{:?}",
        door.report().diagnostics()
    );
    fixture
}

/// „Einstellungen ändern“ of `door-001` with `settings`.
fn change(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["door-001".to_string()],
        settings,
    }
}

/// The value of the parameter `key` of `door-001` in the project of `fixture`.
fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "door-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
        .value
}

/// `parameters` of the record of `door-001` in the project of `fixture`.
fn parameters(fixture: &ProjectFixture) -> Value {
    let text =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/door-001.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["parameters"].clone()
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

/// The messages of the diagnostics of `outcome`.
fn errors(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn the_fields_of_the_leaf_the_frame_and_the_swing_symbol_apply_only_where_they_fit() {
    let list = parameter_list("door").expect("the door has a parameter list");
    let condition = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
            .condition
            .clone()
    };
    let only_with = |key: &str, value: &str| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(ParameterValue::Text(value.to_string()))],
            negated: false,
        })
    };

    let keys: Vec<&str> = list
        .iter()
        .map(|parameter| parameter.key.as_str())
        .skip_while(|key| *key != "doorKind")
        .take_while(|key| *key != "interiorAngle")
        .collect();
    assert_eq!(
        keys,
        [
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
        ]
    );
    assert_eq!(
        condition("activeLeafShare"),
        only_with("doorKind", "double")
    );
    for key in [
        "leaf.cutout.x",
        "leaf.cutout.y",
        "leaf.cutout.width",
        "leaf.cutout.height",
        "leaf.cutout.glazing",
    ] {
        assert_eq!(
            condition(key),
            only_with("leaf.kind", "glazedCutout"),
            "{key}"
        );
    }
    assert_eq!(
        condition("doorFrame.depth"),
        only_with("doorFrame.kind", "block")
    );
    assert_eq!(condition("doorFrame.width"), None);
}

#[test]
fn a_new_door_is_single_with_a_plain_leaf_a_handle_an_undercut_and_a_full_arc() {
    let fixture = door(Vec::new());

    let parameters = parameters(&fixture);

    assert_eq!(parameters["doorKind"], json!("single"));
    assert_eq!(
        parameters["leaf"],
        json!({ "kind": "plain", "thickness": 0.04 })
    );
    assert_eq!(parameters["undercut"], json!(0.01));
    assert_eq!(parameters["handle"], json!(true));
    assert_eq!(
        parameters["doorFrame"],
        json!({ "kind": "block", "width": 0.05, "depth": 0.1 })
    );
    assert_eq!(
        parameters["swingSymbol"],
        json!({ "angle": 90.0, "arc": "solid" })
    );
    // What applies only to a double door or a glazed cutout is not written, but read.
    assert!(parameters.get("activeLeafShare").is_none(), "{parameters}");
    assert_eq!(value(&fixture, "activeLeafShare"), number(0.5));
    assert_eq!(value(&fixture, "leaf.cutout.width"), number(0.4));
    assert_eq!(value(&fixture, "swingSymbol.pen"), None);
}

#[test]
fn a_door_in_the_old_format_has_no_handle_and_no_undercut() {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-wall-hosted-opening");
    let snapshot = load_project(&path).unwrap();
    let value = |key: &str| {
        object_parameters(&snapshot, "door-001")
            .unwrap()
            .into_iter()
            .find(|setting| setting.key == key)
            .unwrap()
            .value
    };
    let text = |value: &str| Some(ParameterValue::Text(value.to_string()));

    assert_eq!(value("handle"), Some(ParameterValue::Switch(false)));
    assert_eq!(value("undercut"), number(0.0));
    assert_eq!(value("doorKind"), text("single"));
    assert_eq!(value("leaf.kind"), text("plain"));
    assert_eq!(value("doorFrame.kind"), text("block"));
    assert_eq!(value("swingSymbol.angle"), number(90.0));
    assert_eq!(value("swingSymbol.arc"), text("solid"));
}

#[test]
fn the_clear_width_of_a_double_door_is_that_of_its_active_leaf() {
    let fixture = door(vec![
        ParameterSetting::number("activeLeafShare", 0.6),
        text("doorKind", "double"),
    ]);

    // Written in the order of the fields: the share after the kind it needs.
    assert_eq!(parameters(&fixture)["activeLeafShare"], json!(0.6));
    // 0.9 less twice 1 cm of gap and 5 cm of frame between the jambs, 60 % of it.
    assert_eq!(value(&fixture, "clearWidth"), number(0.468));
    assert_eq!(value(&fixture, "clearHeight"), number(2.04));
}

#[test]
fn the_share_of_the_active_leaf_lies_between_zero_and_one_and_needs_a_double_door() {
    let fixture = door(vec![text("doorKind", "double")]);

    let outcome = apply_change(
        fixture.path(),
        &change(vec![ParameterSetting::number("activeLeafShare", 1.0)]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&outcome),
        ["door opening door-001 activeLeafShare must be greater than zero and less than 1"]
    );
    let single = door(Vec::new());
    let not_applying = apply_change(
        single.path(),
        &change(vec![ParameterSetting::number("activeLeafShare", 0.4)]),
    );
    assert!(
        not_applying
            .unwrap_err()
            .to_string()
            .contains("activeLeafShare does not apply"),
    );
}

#[test]
fn a_glazed_cutout_must_lie_inside_the_leaf() {
    let fixture = door(vec![text("leaf.kind", "glazedCutout")]);
    assert_eq!(
        parameters(&fixture)["leaf"],
        json!({
            "kind": "glazedCutout",
            "thickness": 0.04,
            "cutout": { "x": 0.2, "y": 1.0, "width": 0.4, "height": 0.8 }
        })
    );

    // The leaf is 0.78 m wide and, above 1 cm of undercut, 2.03 m high: 0.2 + 0.6 reaches
    // beyond it.
    let outcome = apply_change(
        fixture.path(),
        &change(vec![ParameterSetting::number("leaf.cutout.width", 0.6)]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&outcome),
        ["door opening door-001 leaf.cutout must lie inside the leaf 0.78 × 2.03"]
    );
}

#[test]
fn a_wraparound_frame_is_as_deep_as_the_wall_and_has_no_depth_of_its_own() {
    let fixture = door(vec![text("doorFrame.kind", "wraparound")]);

    assert_eq!(
        parameters(&fixture)["doorFrame"],
        json!({ "kind": "wraparound", "width": 0.05 })
    );
    assert_eq!(value(&fixture, "clearWidth"), number(0.78));
    let snapshot = load_project(fixture.path()).unwrap();
    let opening = &derive_opening_parameters(&snapshot)[0];
    let frame = opening.door().unwrap().frame();
    assert_eq!(frame.kind(), DoorFrameKind::Wraparound);
    assert_eq!(frame.depth(), 0.24);
    // From face to face of the wall, whatever the installation position.
    assert_eq!(opening.inset_faces(), [0.12, -0.12]);
    let setting_depth = apply_change(
        fixture.path(),
        &change(vec![ParameterSetting::number("doorFrame.depth", 0.2)]),
    );
    assert!(
        setting_depth
            .unwrap_err()
            .to_string()
            .contains("doorFrame.depth does not apply")
    );
}

#[test]
fn the_typed_parts_of_a_door_give_its_leaves_cutout_handle_and_swing_symbol() {
    let fixture = door(vec![
        text("doorKind", "double"),
        ParameterSetting::number("activeLeafShare", 0.6),
        text("leaf.kind", "glazedCutout"),
        ParameterSetting::number("leaf.cutout.x", 0.1),
        ParameterSetting::number("leaf.cutout.width", 0.2),
        ParameterSetting::number("undercut", 0.02),
        ParameterSetting::number("swingSymbol.angle", 45.0),
        text("swingSymbol.arc", "dashed"),
        ParameterSetting::number("swingSymbol.pen", 3.0),
    ]);
    let snapshot = load_project(fixture.path()).unwrap();

    let opening = &derive_opening_parameters(&snapshot)[0];

    let parts = opening.door().unwrap();
    assert_eq!(parts.kind(), DoorKind::Double);
    // 0.78 between the jambs: the active leaf 60 % of it, the standing leaf the rest.
    assert_eq!(parts.leaf_widths(), [0.468, 0.312]);
    assert_eq!(parts.clear_size(), [0.468, 2.04]);
    assert_eq!(parts.undercut(), 0.02);
    assert!(parts.handle());
    let leaf = parts.leaf();
    assert_eq!(leaf.kind(), LeafKind::GlazedCutout);
    let cutout = leaf.cutout().expect("a glazed cutout");
    assert_eq!(
        [cutout.x(), cutout.y(), cutout.width(), cutout.height()],
        [0.1, 1.0, 0.2, 0.8]
    );
    let symbol = parts.swing_symbol();
    assert_eq!(symbol.angle(), 45.0);
    assert_eq!(symbol.arc(), SwingArc::Dashed);
    assert_eq!(symbol.pen(), Some(3));
    assert_eq!(parts.frame().kind(), DoorFrameKind::Block);
}
