//! „Spiegeln“ of a wall mirrors its windows and doors (#654) at Seam A (ADR 0001): what counts
//! from the left or along the axis changes sides, like „Links/rechts spiegeln“ does it; what
//! counts across the axis stays; mirroring twice gives back the files. That the result is the
//! mirror image shows `geometry/tests/mirrored_openings.rs`.

use project_kernel::{
    ChangeOutcome, ChangeStatus, ObjectTransform, OpeningFlip, OpeningFlipKind, ParameterValue,
    ProjectChange, Transformation, apply_change, load_project, object_parameters,
    validate_project_path,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW: &str = "objects/wall-001/window-001.json";
const DOOR: &str = "objects/wall-001/door-001.json";
const SLIDING_DOOR: &str = "objects/wall-001/door-002.json";

/// „Spiegeln“ of `entity_ids` at the line x = 10, themselves or `copies` copies of them.
fn mirror(entity_ids: &[&str], copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Mirror {
            axis: [[10.0, 0.0], [10.0, 1.0]],
        },
        copies,
    })
}

fn flip(entity_id: &str) -> ProjectChange {
    ProjectChange::FlipOpenings(OpeningFlip {
        entity_ids: vec![entity_id.to_string()],
        flip: OpeningFlipKind::Hinge,
    })
}

fn write(fixture: &ProjectFixture, path: &str, record: &Value) {
    let text = serde_json::to_string_pretty(record).unwrap();
    fixture.write(path, format!("{text}\n"));
}

fn parameters(fixture: &ProjectFixture, path: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(path)).expect("the record is there");
    serde_json::from_str::<Value>(&text).unwrap()["parameters"].take()
}

#[track_caller]
fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

fn write_wall(fixture: &ProjectFixture, id: &str, axis: [[f64; 3]; 2], connections: Value) {
    write(
        fixture,
        &format!("objects/{id}/object.json"),
        &json!({
            "id": id, "recordSchemaVersion": 1, "type": "wall", "role": "block",
            "name": "Wand", "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground", "connections": connections },
            "placement": { "coordinateFrame": "project", "axis": axis },
            "parameters": { "height": 2.8, "thickness": 0.24 }
        }),
    );
}

/// The window or door `id` of `wall-001`, of the type `type_ref` if there is one.
fn write_opening(fixture: &ProjectFixture, id: &str, type_ref: Option<&str>, parameters: Value) {
    let kind = id.split('-').next().unwrap();
    let mut references = json!({ "hostRef": "wall-001" });
    if let Some(type_ref) = type_ref {
        references["typeRef"] = json!(type_ref);
    }
    write(
        fixture,
        &format!("objects/wall-001/{id}.json"),
        &json!({
            "id": id, "recordSchemaVersion": 1, "type": kind, "role": "subblock",
            "name": "Öffnung", "layerRef": "layer-001",
            "references": references,
            "placement": { "coordinateFrame": "host" },
            "parameters": parameters
        }),
    );
}

/// Two fields either side of a mullion 0.4 m from the left of the frame.
fn division() -> Value {
    json!({
        "mullions": [{ "position": 0.4, "width": 0.08 }],
        "transoms": [],
        "fields": [[
            { "operation": "turn", "hinge": "left" },
            { "operation": "tiltTurn", "hinge": "left" }
        ]]
    })
}

/// [`division`] mirrored in a frame 1.18 m wide.
fn mirrored_division() -> Value {
    json!({
        "mullions": [{ "position": 0.78, "width": 0.08 }],
        "transoms": [],
        "fields": [[
            { "operation": "tiltTurn", "hinge": "right" },
            { "operation": "turn", "hinge": "right" }
        ]]
    })
}

fn frame(left: f64, right: f64) -> Value {
    json!({ "widths": { "top": 0.08, "bottom": 0.09, "left": left, "right": right } })
}

/// The window 1.2 m wide, 5 m along its wall, with `more` parameters.
fn window(more: Value) -> Value {
    let mut parameters = json!({
        "opening": { "centerDistanceAlongHost": 5.0, "width": 1.2, "height": 1.4 },
        "sillHeight": 0.8, "exteriorSide": "right"
    });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    parameters
}

/// `wall-001` from (0, 0) to (6, 0) with a door hinged on the left 1 m along it, a sliding door
/// to the right at 3 m and a window with unequal frame widths and fields at 5 m.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    write_wall(
        &fixture,
        "wall-001",
        [[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]],
        json!({}),
    );
    write_opening(
        &fixture,
        "door-001",
        None,
        json!({
            "opening": { "centerDistanceAlongHost": 1.0, "width": 0.9, "height": 2.1 },
            "thresholdHeight": 0.0, "hingeSide": "left", "swingSide": "left"
        }),
    );
    write_opening(
        &fixture,
        "door-002",
        None,
        json!({
            "opening": { "centerDistanceAlongHost": 3.0, "width": 0.9, "height": 2.1 },
            "thresholdHeight": 0.0, "doorKind": "sliding", "slideTo": "right",
            "swingSide": "right"
        }),
    );
    write_opening(
        &fixture,
        "window-001",
        None,
        window(json!({ "frame": frame(0.05, 0.1), "division": division() })),
    );
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
    fixture
}

/// The openings of [`project`] at `[door, sliding door, window]` once their wall is mirrored.
fn assert_mirrored(fixture: &ProjectFixture, [door, sliding, window_path]: [&str; 3]) {
    assert_eq!(
        parameters(fixture, door),
        json!({
            "opening": { "centerDistanceAlongHost": 5.0, "width": 0.9, "height": 2.1 },
            "thresholdHeight": 0.0, "hingeSide": "right", "swingSide": "left"
        })
    );
    assert_eq!(
        parameters(fixture, sliding),
        json!({
            "opening": { "centerDistanceAlongHost": 3.0, "width": 0.9, "height": 2.1 },
            "thresholdHeight": 0.0, "doorKind": "sliding", "slideTo": "left",
            "swingSide": "right"
        })
    );
    let mut expected = window(json!({
        "frame": frame(0.1, 0.05), "division": mirrored_division()
    }));
    expected["opening"]["centerDistanceAlongHost"] = json!(1.0);
    assert_eq!(parameters(fixture, window_path), expected);
}

#[test]
fn a_mirrored_wall_mirrors_its_windows_and_doors_and_twice_gives_back_the_files() {
    let fixture = project();
    let before = fixture.files();

    let outcome = accept(&fixture, &mirror(&["wall-001"], 0));

    assert_mirrored(&fixture, [DOOR, SLIDING_DOOR, WINDOW]);
    let after = fixture.files();
    accept(&fixture, outcome.undo().expect("one Undo Step"));
    assert_eq!(fixture.files(), before, "undone");
    accept(&fixture, outcome.redo().expect("one Redo Step"));
    assert_eq!(fixture.files(), after, "redone");

    accept(&fixture, &mirror(&["wall-001"], 0));
    assert_eq!(fixture.files(), before, "mirrored twice");
}

#[test]
fn the_mirrored_copy_of_a_wall_has_mirrored_windows_and_doors_and_the_original_keeps_its_own() {
    let fixture = project();
    let before = fixture.files();

    let outcome = accept(&fixture, &mirror(&["wall-001"], 1));

    assert_eq!(
        outcome.new_entity_ids(),
        ["wall-002", "door-003", "door-004", "window-002"]
    );
    assert_mirrored(
        &fixture,
        [
            "objects/wall-002/door-003.json",
            "objects/wall-002/door-004.json",
            "objects/wall-002/window-002.json",
        ],
    );
    let after = fixture.files();
    for file in before
        .iter()
        .filter(|(path, _)| path.starts_with("objects"))
    {
        assert!(after.contains(file), "{} changed", file.0);
    }
}

#[test]
fn an_opening_selected_with_its_wall_and_another_wall_is_mirrored_once() {
    let with_walls = |ids: &[&str]| {
        let fixture = project();
        write_wall(
            &fixture,
            "wall-002",
            [[0.0, 3.0, 0.0], [6.0, 3.0, 0.0]],
            json!({}),
        );
        accept(&fixture, &mirror(ids, 0));
        fixture
    };

    let fixture = with_walls(&["door-001", "wall-001", "window-001", "wall-002"]);

    assert_mirrored(&fixture, [DOOR, SLIDING_DOOR, WINDOW]);
    assert_eq!(
        fixture.files(),
        with_walls(&["wall-001", "wall-002"]).files()
    );
}

/// The window type `window-type-001` with unequal frame widths and fields, and the window with
/// `own` parameters of its own.
fn project_with_type(own: Value) -> ProjectFixture {
    let fixture = project();
    write(
        &fixture,
        "cad/window-types.json",
        &json!({ "recordSchemaVersion": 1, "entries": [{
            "id": "window-type-001", "code": "F01", "name": "Holz",
            "values": { "frame": frame(0.05, 0.1), "division": division() }
        }] }),
    );
    write_opening(&fixture, "window-001", Some("window-type-001"), window(own));
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
    fixture
}

/// Both ways to mirror the window: „Spiegeln“ of its wall and „Links/rechts spiegeln“.
fn both_ways() -> [ProjectChange; 2] {
    [mirror(&["wall-001"], 0), flip("window-001")]
}

#[test]
fn unequal_values_of_the_type_become_values_of_the_mirrored_window_and_go_when_mirrored_back() {
    for change in both_ways() {
        let fixture = project_with_type(json!({}));
        let before = fixture.files();

        accept(&fixture, &change);

        let window = parameters(&fixture, WINDOW);
        assert_eq!(
            window["frame"],
            json!({ "widths": { "left": 0.1, "right": 0.05 } })
        );
        let mirrored = mirrored_division();
        assert_eq!(
            window["division"],
            json!({ "mullions": mirrored["mullions"], "fields": mirrored["fields"] })
        );

        accept(&fixture, &change);
        assert_eq!(fixture.files(), before);
    }
}

#[test]
fn a_window_with_some_values_of_its_own_and_some_of_its_type_comes_back_when_mirrored_twice() {
    for own in [
        // Only the left side of its own.
        json!({ "frame": { "widths": { "left": 0.07 } } }),
        // Mirrored, the left side is the 5 cm of the type.
        json!({ "frame": frame(0.07, 0.05) }),
        json!({ "frame": { "depth": 0.09 }, "division": { "mullions": [{ "position": 0.5, "width": 0.1 }] } }),
        // The same on the left and on the right, as its type has it for one side.
        json!({ "frame": frame(0.05, 0.05), "division": null }),
        // Switched off over the type.
        json!({ "frame": { "widths": null, "width": 0.07 }, "division": null }),
    ] {
        for change in both_ways() {
            let fixture = project_with_type(own.clone());
            let before = fixture.files();
            accept(&fixture, &change);
            accept(&fixture, &change);
            assert_eq!(fixture.files(), before, "{own}");
        }
    }
}

/// The left side has 9 cm in the type, the right one none, so that it has the 6 cm of the
/// coupled width: the mirrored window has to be without a width on the left, over its type.
#[test]
fn a_side_the_type_has_no_width_for_mirrors_to_one_without_a_width_of_its_own() {
    for change in both_ways() {
        let fixture = project_with_type(json!({}));
        write(
            &fixture,
            "cad/window-types.json",
            &json!({ "recordSchemaVersion": 1, "entries": [{
                "id": "window-type-001", "code": "F01", "name": "Holz",
                "values": { "frame": { "width": 0.06, "widths": { "left": 0.09 } } }
            }] }),
        );
        assert!(validate_project_path(fixture.path()).unwrap().is_success());
        let before = fixture.files();
        assert_eq!(side_widths(&fixture), [0.09, 0.06]);

        accept(&fixture, &change);

        assert_eq!(side_widths(&fixture), [0.06, 0.09]);
        assert_eq!(
            parameters(&fixture, WINDOW)["frame"],
            json!({ "widths": { "left": null, "right": 0.09 } })
        );
        // The `null` is valid, and reading the project leaves the file as it is.
        let mirrored = fixture.files();
        let report = validate_project_path(fixture.path()).unwrap();
        assert!(report.is_success(), "{:?}", report.diagnostics());
        assert_eq!(fixture.files(), mirrored);

        accept(&fixture, &change);
        assert_eq!(side_widths(&fixture), [0.09, 0.06]);
        assert_eq!(fixture.files(), before);
    }
}

/// The frame widths of the left and the right side of `window-001`, as its settings show them.
fn side_widths(fixture: &ProjectFixture) -> [f64; 2] {
    let snapshot = load_project(fixture.path()).unwrap();
    let shown = object_parameters(&snapshot, "window-001").unwrap();
    ["frame.widths.left", "frame.widths.right"].map(|key| {
        let field = shown.iter().find(|parameter| parameter.key == key);
        match field.and_then(|parameter| parameter.value.clone()) {
            Some(ParameterValue::Number(width)) => width,
            other => panic!("{key}: {other:?}"),
        }
    })
}

/// An L corner at (6, 0) with the corner window `window-001` at the end of `wall-001`, a
/// mullion in each leg.
fn project_with_corner_window() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    write_wall(
        &fixture,
        "wall-001",
        [[0.0, 0.0, 0.0], [6.0, 0.0, 0.0]],
        json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] }),
    );
    write_wall(
        &fixture,
        "wall-002",
        [[6.0, 0.0, 0.0], [6.0, 3.0, 0.0]],
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] }),
    );
    let mut parameters = window(json!({
        "division": { "mullions": [{ "position": 0.4, "width": 0.08 }], "transoms": [] },
        "corner": {
            "end": "end", "legWidth": 0.8, "post": { "width": 0.1 },
            "division": { "mullions": [{ "position": 0.3, "width": 0.05 }], "transoms": [] }
        }
    }));
    parameters["opening"]["centerDistanceAlongHost"] = json!(5.4);
    write_opening(&fixture, "window-001", None, parameters);
    assert!(validate_project_path(fixture.path()).unwrap().is_success());
    fixture
}

#[test]
fn a_mirrored_corner_window_lies_at_the_other_end_with_both_legs_mirrored() {
    let fixture = project_with_corner_window();
    let before = fixture.files();
    let change = mirror(&["wall-001", "wall-002"], 0);

    accept(&fixture, &change);

    let window = parameters(&fixture, WINDOW);
    assert_eq!(window["opening"]["centerDistanceAlongHost"], json!(0.6));
    assert_eq!(window["corner"]["end"], "start");
    // The frames of the legs reach from their gap of 1 cm to the corner: 1.19 m and 0.79 m.
    assert_eq!(window["division"]["mullions"][0]["position"], json!(0.79));
    assert_eq!(
        window["corner"]["division"]["mullions"][0]["position"],
        json!(0.49)
    );

    accept(&fixture, &change);
    assert_eq!(fixture.files(), before);
}

#[test]
fn flipping_a_corner_window_mirrors_its_own_leg_up_to_the_corner_and_leaves_the_corner() {
    let fixture = project_with_corner_window();
    let mut expected = parameters(&fixture, WINDOW);
    expected["division"]["mullions"][0]["position"] = json!(0.79);

    accept(&fixture, &flip("window-001"));

    assert_eq!(parameters(&fixture, WINDOW), expected);
}
