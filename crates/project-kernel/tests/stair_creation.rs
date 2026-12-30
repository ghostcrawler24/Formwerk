//! „Treppe anlegen“ (#604) at Seam A (ADR 0001): a new stair with its Walking Line, its two
//! Storeys and the values of the Werkzeug-Voreinstellungen, a new ID through `id-counters.json`
//! and one record; and what the common changes of 3D Objects („Verschieben“, „Drehen“,
//! „Spiegeln“, „Kopieren“, „Auf Geschoss“, „Löschen“) make of a stair.

use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewStair, ObjectTransform, ParameterSetting, ParameterValue,
    ProjectChange, Transformation, apply_change, load_project, object_parameters,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");

/// The Hatch Patterns and Surfaces „Allgemein“ names.
const HATCH_PATTERNS: &str =
    include_str!("../../../fixtures/ai-example-projects/raum/cad/hatch-patterns.json");
const SURFACES: &str = include_str!("../../../fixtures/ai-example-projects/raum/cad/surfaces.json");

/// A project of three Storeys, 2.8 m each, with the Building Material „Allgemein“ and one Layer.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        json!({
            "recordSchemaVersion": 1,
            "type": "storeyCollection",
            "storeys": [
                { "id": "storey-ground", "name": "EG", "elevation": 0.0 },
                { "id": "storey-upper", "name": "OG", "elevation": 2.8 },
                { "id": "storey-attic", "name": "DG", "elevation": 5.6 }
            ]
        })
        .to_string(),
    );
    fixture.write(
        "cad/building-materials.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [{
                "id": "material-007",
                "name": "Allgemein",
                "cutHatchRef": "hatch-solid",
                "cutForegroundPen": 1,
                "cutBackgroundPen": null,
                "surfaceRef": "surface-plaster",
                "priority": 500
            }]
        })
        .to_string(),
    );
    fixture.write("cad/hatch-patterns.json", HATCH_PATTERNS);
    fixture.write("cad/surfaces.json", SURFACES);
    fixture
}

/// [`project`] with the stair of `valid-stair`, `change`d.
fn project_with_stair(change: impl FnOnce(&mut Value)) -> ProjectFixture {
    let fixture = project();
    let mut stair: Value = serde_json::from_str(STAIR).unwrap();
    change(&mut stair);
    fixture.write("objects/stair-001/object.json", stair.to_string());
    fixture
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// „Treppe anlegen“ from the ground Storey up to `top` on `line` with `parameters`.
fn create_stair(top: &str, line: &[[f64; 2]], parameters: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::CreateStair(NewStair {
        base_storey: "storey-ground".to_string(),
        top_storey: top.to_string(),
        walking_line: line.to_vec(),
        parameters,
    })
}

const STRAIGHT: [[f64; 2]; 2] = [[1.0, 2.0], [5.2, 2.0]];

/// The accepted outcome of `change` in `fixture`.
#[track_caller]
fn accepted(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

/// The record of the stair `id` in `fixture`.
#[track_caller]
fn stair(fixture: &ProjectFixture, id: &str) -> Value {
    let path = fixture.path().join(format!("objects/{id}/object.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn creating_a_stair_writes_one_record_with_its_walking_line_and_id_counters() {
    let fixture = project();
    let change = create_stair(
        "storey-upper",
        &STRAIGHT,
        vec![ParameterSetting::number("width", 1.2)],
    );

    let outcome = accepted(&fixture, &change);

    let diagnostics = outcome.report().diagnostics();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(outcome.new_entity_ids(), ["stair-001"]);
    let paths: Vec<&Path> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path())
        .collect();
    assert_eq!(
        paths,
        [
            Path::new("objects/stair-001/object.json"),
            Path::new("id-counters.json")
        ]
    );
    // Every value it starts with stands in the file, also of the parts it does not have yet, so
    // that they have their Building Material once they are switched on.
    assert_eq!(
        stair(&fixture, "stair-001"),
        json!({
            "id": "stair-001",
            "recordSchemaVersion": 1,
            "type": "stair",
            "role": "block",
            "name": "Treppe",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground", "topStorey": "storey-upper" },
            "placement": {
                "coordinateFrame": "project",
                "walkingLine": [[1.0, 2.0], [5.2, 2.0]]
            },
            "parameters": {
                "form": "landing",
                "walkingLineSide": "center",
                "width": 1.2,
                "spiral": { "turn": "left", "angle": 360.0 },
                "baseOffset": 0.0,
                "topOffset": 0.0,
                "riserMode": "targetRiser",
                "targetRiser": 0.175,
                "stepRule": 0.63,
                "construction": "solid",
                "waist": { "thickness": 0.18, "materialRef": "material-007" },
                "stringer": {
                    "side": "both", "height": 0.3, "thickness": 0.05,
                    "materialRef": "material-007"
                },
                "tread": { "thickness": 0.04, "nosing": 0.03, "materialRef": "material-007" },
                "riser": { "closed": true, "thickness": 0.02 },
                "landing": { "thickness": 0.2, "materialRef": "material-007" },
                "handrail": {
                    "enabled": false, "side": "both", "height": 0.9, "wallOffset": 0.05,
                    "materialRef": "material-007"
                },
                "plan": { "numbers": false },
                "cutContourPen": 1
            }
        })
    );
    let counters: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(counters["counters"], json!({ "stair": 1 }));
}

#[test]
fn the_storeys_of_the_tool_win_and_the_values_of_the_presets_are_written() {
    let fixture = project();
    let change = create_stair(
        "storey-attic",
        &[[0.0, 0.0], [4.5, 0.0], [4.5, 4.5]],
        vec![
            text("topStorey", "storey-upper"),
            text("construction", "stringer"),
            text("stringer.side", "left"),
            text("renovationStatus", "existing"),
            ParameterSetting {
                key: "tread.materialRef".to_string(),
                value: None,
            },
        ],
    );

    accepted(&fixture, &change);

    let stair = stair(&fixture, "stair-001");
    assert_eq!(stair["references"]["topStorey"], "storey-attic");
    assert_eq!(stair["renovationStatus"], "existing");
    assert_eq!(stair["parameters"]["construction"], "stringer");
    assert_eq!(stair["parameters"]["stringer"]["side"], "left");
    assert_eq!(stair["parameters"]["tread"].get("materialRef"), None);
}

#[test]
fn a_stair_that_cannot_be_built_is_blocked_and_writes_nothing() {
    for (top, line, message) in [
        (
            "storey-upper",
            vec![[1.0, 2.0]],
            "stair stair-001 placement.walkingLine must have at least two points [x, y]",
        ),
        (
            "storey-ground",
            STRAIGHT.to_vec(),
            "stair stair-001 must have a Top Storey above its Base Storey",
        ),
        (
            "storey-099",
            STRAIGHT.to_vec(),
            "topStorey references missing Storey storey-099",
        ),
    ] {
        let fixture = project();
        let before = fixture.files();

        let outcome = apply_change(fixture.path(), &create_stair(top, &line, Vec::new())).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{message}");
        let messages: Vec<&str> = outcome
            .report()
            .diagnostics()
            .iter()
            .map(|diagnostic| diagnostic.message())
            .collect();
        assert!(
            messages.iter().any(|said| said.contains(message)),
            "{message}: {messages:?}"
        );
        assert_eq!(fixture.files(), before);
    }
}

#[test]
fn an_unknown_a_computed_and_an_idle_setting_are_invalid() {
    for (setting, message) in [
        (
            ParameterSetting::number("height", 3.0),
            "height is no parameter of a stair",
        ),
        (
            ParameterSetting::number("riserCount", 15.0),
            "riserCount of a stair is computed and cannot be set",
        ),
        (
            ParameterSetting::number("stringer.height", 0.3),
            "stringer.height does not apply to stair-001 with construction solid",
        ),
        (
            text("renovationStatus", "old"),
            "renovationStatus takes one of existing, demolish, new",
        ),
    ] {
        let fixture = project();
        let change = create_stair("storey-upper", &STRAIGHT, vec![setting]);

        let error = apply_change(fixture.path(), &change)
            .unwrap_err()
            .to_string();

        assert!(error.contains(message), "{error}");
    }
}

/// `stair-001` gone through `transformation`, or `copies` copies of it.
fn transform(transformation: Transformation, copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: vec!["stair-001".to_string()],
        transformation,
        copies,
    })
}

#[test]
fn moving_and_rotating_a_stair_take_its_walking_line_along() {
    let fixture = project_with_stair(|_| {});
    let before = stair(&fixture, "stair-001");

    accepted(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["stair-001".to_string()],
            offset: [-1.0, 0.5],
        },
    );
    let mut moved = before.clone();
    moved["placement"]["walkingLine"] = json!([[0.0, 2.5], [4.2, 2.5]]);
    assert_eq!(stair(&fixture, "stair-001"), moved);

    accepted(
        &fixture,
        &transform(
            Transformation::Rotate {
                centre: [0.0, 2.5],
                angle: 90.0,
            },
            0,
        ),
    );
    let mut rotated = before;
    rotated["placement"]["walkingLine"] = json!([[0.0, 2.5], [0.0, 6.7]]);
    assert_eq!(stair(&fixture, "stair-001"), rotated);
}

#[test]
fn mirroring_a_stair_keeps_its_antritt_and_swaps_left_and_right() {
    let fixture = project_with_stair(|stair| {
        stair["parameters"]["walkingLineSide"] = json!("left");
        stair["parameters"]["construction"] = json!("stringer");
        stair["parameters"]["stringer"] = json!({ "side": "right" });
        stair["parameters"]["handrail"] = json!({ "enabled": true, "side": "left" });
    });

    accepted(
        &fixture,
        &transform(
            Transformation::Mirror {
                axis: [[0.0, 0.0], [1.0, 0.0]],
            },
            0,
        ),
    );

    let stair = stair(&fixture, "stair-001");
    assert_eq!(
        stair["placement"]["walkingLine"],
        json!([[1.0, -2.0], [5.2, -2.0]])
    );
    let parameters = &stair["parameters"];
    assert_eq!(parameters["walkingLineSide"], "right");
    assert_eq!(parameters["stringer"]["side"], "left");
    assert_eq!(parameters["handrail"]["side"], "right");
}

#[test]
fn raising_a_stair_raises_its_beginning_and_keeps_its_top_like_a_wall() {
    let fixture = project_with_stair(|stair| stair["parameters"]["topOffset"] = json!(0.1));

    accepted(
        &fixture,
        &transform(Transformation::Raise { difference: 0.5 }, 0),
    );

    let parameters = &stair(&fixture, "stair-001")["parameters"];
    assert_eq!(parameters["baseOffset"], json!(0.5));
    assert_eq!(parameters["topOffset"], json!(0.1));
}

#[test]
fn copies_of_a_stair_get_ids_of_their_own_and_leave_it_where_it_is() {
    let fixture = project_with_stair(|_| {});
    let before = stair(&fixture, "stair-001");

    let outcome = accepted(
        &fixture,
        &transform(Transformation::Move { offset: [0.0, 2.0] }, 2),
    );

    assert_eq!(outcome.new_entity_ids(), ["stair-002", "stair-003"]);
    assert_eq!(stair(&fixture, "stair-001"), before);
    for (id, y) in [("stair-002", 4.0), ("stair-003", 6.0)] {
        let mut copy = before.clone();
        copy["id"] = json!(id);
        copy["placement"]["walkingLine"] = json!([[1.0, y], [5.2, y]]);
        assert_eq!(stair(&fixture, id), copy);
    }
}

#[test]
fn a_stair_goes_to_another_storey_with_its_top_storey() {
    let to = |copy: bool, storey: &str| ProjectChange::MoveToStoreys {
        entity_ids: vec!["stair-001".to_string()],
        storeys: vec![storey.to_string()],
        copy,
    };
    let fixture = project_with_stair(|_| {});

    let outcome = accepted(&fixture, &to(true, "storey-upper"));
    assert_eq!(outcome.new_entity_ids(), ["stair-002"]);
    let storeys = json!({ "baseStorey": "storey-upper", "topStorey": "storey-attic" });
    assert_eq!(stair(&fixture, "stair-002")["references"], storeys);

    accepted(&fixture, &to(false, "storey-upper"));
    assert_eq!(stair(&fixture, "stair-001")["references"], storeys);

    // No Storey above the attic for its top.
    let error = apply_change(fixture.path(), &to(false, "storey-attic"))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("the Top Storey of stair-001 cannot go along"),
        "{error}"
    );
}

#[test]
fn the_settings_of_a_new_stair_change_and_it_can_be_deleted() {
    let fixture = project();
    accepted(
        &fixture,
        &create_stair("storey-upper", &STRAIGHT, Vec::new()),
    );

    accepted(
        &fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["stair-001".to_string()],
            settings: vec![
                ParameterSetting::number("width", 1.4),
                text("topStorey", "storey-attic"),
                ParameterSetting::number("goingOverride", 0.25),
            ],
        },
    );
    let values = object_parameters(&load_project(fixture.path()).unwrap(), "stair-001").unwrap();
    let value = |key: &str| {
        let setting = values.iter().find(|setting| setting.key == key).unwrap();
        setting.value.clone()
    };
    assert_eq!(value("width"), Some(ParameterValue::Number(1.4)));
    assert_eq!(value("totalHeight"), Some(ParameterValue::Number(5.6)));
    assert_eq!(value("going"), Some(ParameterValue::Number(0.25)));

    accepted(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["stair-001".to_string()]),
    );
    assert!(!fixture.path().join("objects/stair-001").exists());
}
