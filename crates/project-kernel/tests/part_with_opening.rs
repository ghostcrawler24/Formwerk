//! What one does to a window or door with promoted details (`part`, #644, ADR 0022) at Seam A
//! (ADR 0001): the types, the switches, „Löschen“, mirroring and copies. The measure is the same
//! project without a `part`: after the same change and „Detail zurücknehmen“ of every detail,
//! both have the same files.

use project_kernel::{
    AiAccess, AiLock, CadAttributeEdit, ChangeOutcome, ChangeSource, ChangeStatus, Clipboard,
    MultiplyOpening, ObjectTransform, OpeningFlip, OpeningFlipKind, OpeningRehost, OpeningTypeSave,
    OpeningTypeValue, ParameterSetting, ParameterValue, PartPromotion, ProjectChange,
    ProjectKernelError, ProjectSnapshot, Transformation, ValidationSeverity, WallSplit,
    apply_change, apply_change_from, load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str = "objects/wall-001/object.json";
const WINDOW: &str = "objects/wall-001/window-001.json";
const DOOR: &str = "objects/wall-001/door-001.json";
const WINDOW_TYPES: &str = "cad/window-types.json";

/// The details of the window and the door, in the order [`promoted`] promotes them: the frame
/// is `part-001`, the leaf `part-006`.
const DETAILS: [(&str, &str); 6] = [
    ("window-001", "frame"),
    ("window-001", "glazing"),
    ("window-001", "sill-interior"),
    ("window-001", "sill-exterior"),
    ("door-001", "door-frame"),
    ("door-001", "leaf"),
];

/// The wall `wall-001` from (0, 0) to (4, 0) with the window `window-001` of the type
/// `window-type-001` in its middle and the door `door-001` near its start, both with own values
/// of every detail among their other parameters. The other type, `window-type-002`, has both
/// sills too, `window-type-003` no sill, and the windows of `window-type-004` are empty.
fn plain() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        WALL,
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    let sills = json!({ "sillInterior": { "projection": 0.2 }, "sillExterior": {} });
    let mut first = sills.clone();
    first["frame"] = json!({
        "widths": { "top": 0.12, "bottom": 0.12, "left": 0.12, "right": 0.12 }, "depth": 0.11
    });
    let mut second = sills;
    second["glazing"] = json!({ "panes": 3 });
    write(
        &fixture,
        WINDOW_TYPES,
        &json!({ "recordSchemaVersion": 1, "entries": [
            { "id": "window-type-001", "code": "F01", "name": "Holz", "values": first },
            { "id": "window-type-002", "code": "F02", "name": "Alu", "values": second },
            { "id": "window-type-003", "code": "F03", "name": "Schlicht", "values": {} },
            { "id": "window-type-004", "code": "F04", "name": "Leer", "values": {
                "windowKind": "empty", "sillInterior": {}, "sillExterior": {}
            } },
        ] }),
    );
    let mut window: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
    ))
    .unwrap();
    window["references"]["typeRef"] = json!("window-type-001");
    for (key, value) in [
        (
            "frame",
            json!({ "widths": { "top": 0.08, "bottom": 0.08, "left": 0.06, "right": 0.1 } }),
        ),
        ("installationGap", json!(0.01)),
        ("glazing", json!({ "panes": 2 })),
        ("sillInterior", json!({ "thickness": 0.03 })),
        ("exteriorSide", json!("right")),
        ("sillExterior", json!({ "projection": 0.05 })),
    ] {
        window["parameters"][key] = value;
    }
    write(&fixture, WINDOW, &window);
    let mut door: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json"
    ))
    .unwrap();
    for (key, value) in [
        ("leaf", json!({ "thickness": 0.05 })),
        ("hingeSide", json!("right")),
        ("doorFrame", json!({ "width": 0.07 })),
    ] {
        door["parameters"][key] = value;
    }
    write(&fixture, DOOR, &door);
    assert_eq!(errors(&fixture), Vec::<String>::new());
    fixture
}

/// The same with every detail promoted.
fn promoted() -> ProjectFixture {
    let fixture = plain();
    for (host, part) in DETAILS {
        promote(&fixture, host, part);
    }
    fixture
}

fn promote(fixture: &ProjectFixture, host: &str, part: &str) {
    let promotion = PartPromotion {
        entity_id: host.to_string(),
        part: part.to_string(),
    };
    applied(fixture, &ProjectChange::PromotePart(promotion));
}

/// The freeform `id` in `host`, both in the wall.
fn put_freeform(fixture: &ProjectFixture, id: &str, host: &str) {
    let mut freeform: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-nested-subblocks/objects/wall-001/freeform-001.json"
    ))
    .unwrap();
    freeform["id"] = json!(id);
    freeform["references"]["hostRef"] = json!(host);
    write(fixture, &path_of(id), &freeform);
}

fn path_of(entity_id: &str) -> String {
    format!("objects/wall-001/{entity_id}.json")
}

fn write(fixture: &ProjectFixture, path: &str, record: &Value) {
    let text = serde_json::to_string_pretty(record).unwrap();
    fixture.write(path, format!("{text}\n"));
}

fn text(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).expect("the record is in the project")
}

fn record(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&text(fixture, path)).unwrap()
}

fn load(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).expect("the project loads")
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load(fixture))
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| error.message().to_string())
        .collect()
}

/// `change` applied and accepted.
fn applied(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).expect("the change is valid");
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

/// The same as one Undo Step: undone and redone, every file is as it was but for the counters
/// of the IDs, so that none comes back.
fn applied_as_one_step(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let before = files(fixture);
    let outcome = applied(fixture, change);
    let after = files(fixture);
    applied(fixture, outcome.undo().expect("an Undo Step"));
    assert_eq!(files(fixture), before, "undone");
    applied(fixture, outcome.redo().expect("a Redo Step"));
    assert_eq!(files(fixture), after, "redone");
    outcome
}

/// Every file of the project but the counters of the IDs.
fn files(fixture: &ProjectFixture) -> Vec<(String, String)> {
    let mut files = fixture.files();
    files.retain(|(path, _)| path != "id-counters.json");
    files
}

/// The message of the error `change` ends in, with nothing written.
fn refusal(fixture: &ProjectFixture, change: &ProjectChange) -> String {
    let before = fixture.files();
    let error = apply_change(fixture.path(), change).expect_err("the change is refused");
    assert_eq!(fixture.files(), before);
    match error {
        ProjectKernelError::InvalidChange { reason } => reason,
        ProjectKernelError::Refused { message } => message,
        other => panic!("another error: {other}"),
    }
}

/// The IDs of the promoted details of the project.
fn parts(fixture: &ProjectFixture) -> Vec<String> {
    load(fixture)
        .objects()
        .iter()
        .filter(|object| object.object_type() == "part")
        .map(|object| object.id().to_string())
        .collect()
}

/// `change` gives the project with every detail promoted the files it gives the one without,
/// once every detail is taken back; until then there are `count` of them. One Undo Step each.
fn same_as_without_parts(change: impl Fn(&ProjectFixture) -> ProjectChange, count: usize) {
    let (plain, promoted) = (plain(), promoted());
    applied(&plain, &change(&plain));

    applied_as_one_step(&promoted, &change(&promoted));

    assert_eq!(errors(&promoted), Vec::<String>::new());
    let parts = parts(&promoted);
    assert_eq!(parts.len(), count, "{parts:?}");
    for part in parts {
        applied(&promoted, &ProjectChange::DemotePart(part));
    }
    assert_eq!(files(&promoted), files(&plain));
}

fn setting(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn change_settings(ids: &[&str], settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings,
    }
}

fn assign_type(id: &str, type_id: Option<&str>) -> ProjectChange {
    let setting = ParameterSetting {
        key: "typeRef".to_string(),
        value: type_id.map(|id| ParameterValue::Text(id.to_string())),
    };
    change_settings(&[id], vec![setting])
}

fn type_value(entity_id: &str, key: &str) -> OpeningTypeValue {
    OpeningTypeValue {
        entity_id: entity_id.to_string(),
        key: key.to_string(),
    }
}

fn save_as_type(entity_id: &str) -> ProjectChange {
    ProjectChange::SaveAsType(OpeningTypeSave {
        entity_id: entity_id.to_string(),
        name: "Neu".to_string(),
    })
}

fn delete(ids: &[&str]) -> ProjectChange {
    ProjectChange::DeleteObjects(ids.iter().map(|id| id.to_string()).collect())
}

fn transform(transformation: Transformation, copies: u32) -> ProjectChange {
    ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: vec!["wall-001".to_string()],
        transformation,
        copies,
    })
}

/// The values of the window and the door the types hold, one of each detail and a switch.
const KEYS: [&str; 5] = [
    "frame.widths.left",
    "glazing.panes",
    "sillInterior.thickness",
    "sillInterior",
    "sillExterior.projection",
];

#[test]
fn types_are_assigned_saved_and_changed_with_the_values_of_the_parts() {
    same_as_without_parts(|_| assign_type("window-001", Some("window-type-002")), 6);
    same_as_without_parts(|_| assign_type("window-001", None), 6);
    same_as_without_parts(|_| save_as_type("window-001"), 6);
    same_as_without_parts(|_| save_as_type("door-001"), 6);
    for key in KEYS {
        same_as_without_parts(
            |_| ProjectChange::TakeIntoType(type_value("window-001", key)),
            6,
        );
    }
}

/// The place of a detail in its window stays right when another one leaves before it.
#[test]
fn a_value_reset_to_the_type_leaves_the_other_details_in_their_place() {
    for key in KEYS {
        // The switch of a sill the type has on is not overridden.
        if key == "sillInterior" {
            continue;
        }
        same_as_without_parts(
            |_| ProjectChange::ResetToType(type_value("window-001", key)),
            6,
        );
    }
}

/// The values are shown at the promoted detail, so they go into the type and back from there
/// too; those of another detail do not.
#[test]
fn a_value_of_the_part_goes_into_the_type_and_back_by_its_own_id() {
    for change in [ProjectChange::TakeIntoType, ProjectChange::ResetToType] {
        let (at_window, at_part) = (promoted(), promoted());
        applied(
            &at_window,
            &change(type_value("window-001", "glazing.panes")),
        );
        applied_as_one_step(&at_part, &change(type_value("part-002", "glazing.panes")));
        assert_eq!(files(&at_part), files(&at_window));

        assert_eq!(
            refusal(&at_part, &change(type_value("part-002", "frame.depth"))),
            "frame.depth is no value of the detail glazing"
        );
    }
}

/// A type is one of the whole window: from its frame alone nobody expects it to change.
#[test]
fn a_part_has_no_type_of_its_own_to_assign_or_to_save() {
    let fixture = promoted();
    for change in [
        save_as_type("part-001"),
        assign_type("part-001", Some("window-type-002")),
        assign_type("part-001", None),
    ] {
        let message = refusal(&fixture, &change);
        assert!(message.contains("part-001"), "{message}");
        assert!(message.contains("keinen eigenen Typ"), "{message}");
        assert!(message.contains("window-001"), "{message}");
    }
}

#[test]
fn a_promoted_detail_is_not_lost_to_a_type_without_it() {
    let fixture = promoted();
    let names_the_way = |message: &str| {
        assert!(message.contains("„Detail zurücknehmen“"), "{message}");
    };
    for type_id in ["window-type-003", "window-type-004"] {
        names_the_way(&refusal(
            &fixture,
            &assign_type("window-001", Some(type_id)),
        ));
    }
    for (key, value) in [
        ("sillInterior", ParameterValue::Switch(false)),
        ("windowKind", ParameterValue::Text("empty".into())),
    ] {
        names_the_way(&refusal(
            &fixture,
            &change_settings(&["window-001"], vec![setting(key, value)]),
        ));
    }

    // The type itself becomes one of empty windows.
    let before = fixture.files();
    let empty = ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
        id: "window-type-001".to_string(),
        settings: vec![setting("windowKind", ParameterValue::Text("empty".into()))],
    }]);
    let blocked = apply_change(fixture.path(), &empty).unwrap();
    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    for error in blocked.report().diagnostics_of(ValidationSeverity::Error) {
        names_the_way(error.message());
    }
    assert_eq!(fixture.files(), before);
}

/// A type that goes leaves its values in its windows, those of a promoted detail in its part.
#[test]
fn a_deleted_type_leaves_its_values_in_the_parts() {
    same_as_without_parts(
        |_| {
            ProjectChange::ChangeOpeningTypes(vec![CadAttributeEdit::Delete {
                id: "window-type-001".to_string(),
            }])
        },
        6,
    );
}

#[test]
fn deleting_a_part_takes_it_back_with_all_that_sits_in_it() {
    for (number, (host, part)) in DETAILS.into_iter().enumerate() {
        let fixture = plain();
        let before = files(&fixture);
        promote(&fixture, host, part);
        put_freeform(&fixture, "freeform-001", "part-001");
        put_freeform(&fixture, "freeform-002", "freeform-001");
        assert_eq!(errors(&fixture), Vec::<String>::new());

        applied_as_one_step(&fixture, &delete(&["part-001"]));

        assert_eq!(files(&fixture), before, "{number} {part}");
        // None of the IDs comes back.
        let counters = &record(&fixture, "id-counters.json")["counters"];
        assert_eq!(counters["part"], 1, "{part}");
        assert_eq!(counters["freeform"], 2, "{part}");
    }
}

/// What was changed at the detail stays with the window.
#[test]
fn the_values_of_a_deleted_part_go_back_into_its_window() {
    let fixture = promoted();
    applied(
        &fixture,
        &change_settings(
            &["part-002"],
            vec![ParameterSetting::number("glazing.thickness", 0.03)],
        ),
    );

    let outcome = applied(&fixture, &delete(&["part-002"]));

    assert_eq!(
        record(&fixture, WINDOW)["parameters"]["glazing"],
        json!({ "panes": 2, "thickness": 0.03 })
    );
    assert_eq!(parts(&fixture).len(), 5);
    let mut paths: Vec<_> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .filter(|path| path != "id-counters.json")
        .collect();
    paths.sort();
    assert_eq!(paths, [path_of("part-002"), WINDOW.to_string()]);
}

#[test]
fn several_parts_of_one_or_two_openings_are_deleted_in_one_step() {
    let before = files(&plain());
    for ids in [
        [
            "part-001", "part-002", "part-003", "part-004", "part-005", "part-006",
        ],
        [
            "part-006", "part-003", "part-005", "part-001", "part-004", "part-002",
        ],
    ] {
        let fixture = promoted();
        applied_as_one_step(&fixture, &delete(&ids));
        assert_eq!(files(&fixture), before);
    }
    // Some of them, then the others.
    let fixture = promoted();
    applied(&fixture, &delete(&["part-003", "part-001"]));
    assert_eq!(errors(&fixture), Vec::<String>::new());
    applied(&fixture, &delete(&["part-002", "part-004", "part-006"]));
    applied(&fixture, &delete(&["part-005"]));
    assert_eq!(files(&fixture), before);
}

/// Of two `part` of one detail, a Validation Error, the first holds the values.
#[test]
fn deleting_mends_a_detail_promoted_twice() {
    let before = files(&plain());
    for ids in [
        vec!["part-001", "part-002"],
        vec!["part-002", "part-001"],
        vec!["part-001"],
        vec!["part-002"],
    ] {
        let fixture = plain();
        promote(&fixture, "window-001", "frame");
        let mut second = record(&fixture, &path_of("part-001"));
        second["id"] = json!("part-002");
        write(&fixture, &path_of("part-002"), &second);

        applied(&fixture, &delete(&ids));

        assert_eq!(errors(&fixture), Vec::<String>::new());
        for part in parts(&fixture) {
            applied(&fixture, &delete(&[part.as_str()]));
        }
        assert_eq!(files(&fixture), before, "{ids:?}");
    }
}

#[test]
fn a_part_chosen_with_its_window_or_wall_goes_with_it() {
    let fixture = promoted();
    put_freeform(&fixture, "freeform-001", "part-001");
    applied_as_one_step(&fixture, &delete(&["part-001", "window-001", "part-006"]));
    let snapshot = load(&fixture);
    let mut left: Vec<_> = snapshot
        .objects()
        .iter()
        .map(|object| object.id())
        .collect();
    left.sort_unstable();
    assert_eq!(left, ["door-001", "part-005", "wall-001"]);
    // The leaf alone went back into the door, which stays.
    assert_eq!(
        record(&fixture, DOOR)["parameters"]["leaf"],
        json!({ "thickness": 0.05 })
    );

    let fixture = promoted();
    applied_as_one_step(&fixture, &delete(&["part-002", "wall-001"]));
    assert!(load(&fixture).objects().is_empty());
}

/// The part has neither a Layer nor an AI Access: those of its window hold, also where the
/// file of the window would stay as it is.
#[test]
fn a_locked_window_keeps_its_parts() {
    let fixture = plain();
    applied(
        &fixture,
        &assign_type("window-001", Some("window-type-002")),
    );
    promote(&fixture, "window-001", "frame");
    let window = text(&fixture, WINDOW);
    let changes = [
        delete(&["part-001"]),
        change_settings(
            &["part-001"],
            vec![setting(
                "frame.sides",
                ParameterValue::Text("perSide".into()),
            )],
        ),
    ];
    let layers = text(&fixture, "cad/layers.json");
    fixture.write(
        "cad/layers.json",
        layers.replace("\"visible\": true", "\"visible\": true, \"locked\": true"),
    );
    for change in &changes {
        let blocked = apply_change(fixture.path(), change).unwrap();
        assert_eq!(blocked.status(), ChangeStatus::Blocked);
        let messages: Vec<_> = blocked
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .map(|error| error.message().to_string())
            .collect();
        assert!(
            messages
                .iter()
                .any(|message| message.contains("gesperrten Layer")),
            "{messages:?}"
        );
    }
    fixture.write("cad/layers.json", layers);

    applied(
        &fixture,
        &ProjectChange::ChangeAiAccess {
            entity_ids: vec!["window-001".to_string()],
            access: AiAccess::Locked,
        },
    );
    let ai = |change: &ProjectChange, allowed: &[&str]| {
        let allowed_once = allowed.iter().map(|id| id.to_string()).collect();
        apply_change_from(fixture.path(), change, &ChangeSource::Ai { allowed_once }).unwrap()
    };
    for change in &changes {
        let blocked = ai(change, &[]);
        assert_eq!(blocked.status(), ChangeStatus::Blocked);
        let locked: Vec<_> = blocked
            .locked_for_ai()
            .iter()
            .map(|locked| (locked.entity_id(), locked.lock()))
            .collect();
        assert_eq!(locked, [("window-001", AiLock::AiAccess)]);
    }
    assert_eq!(
        ai(&changes[0], &["window-001"]).status(),
        ChangeStatus::Accepted
    );
    assert_ne!(text(&fixture, WINDOW), window);
    assert!(parts(&fixture).is_empty());
}

#[test]
fn mirroring_a_window_swaps_the_frame_widths_in_its_part() {
    let flip = |_: &ProjectFixture| {
        ProjectChange::FlipOpenings(OpeningFlip {
            entity_ids: vec!["window-001".to_string(), "door-001".to_string()],
            flip: OpeningFlipKind::Hinge,
        })
    };
    same_as_without_parts(flip, 6);

    let fixture = promoted();
    applied(&fixture, &flip(&fixture));
    assert_eq!(
        record(&fixture, &path_of("part-001"))["parameters"]["frame"]["widths"],
        json!({ "top": 0.08, "bottom": 0.08, "left": 0.1, "right": 0.06 })
    );
}

/// Whatever takes the wall along or copies it takes the details along, each copy its own.
#[test]
fn moved_mirrored_split_and_copied_openings_have_their_own_parts() {
    let mirror = Transformation::Mirror {
        axis: [[5.0, 0.0], [5.0, 1.0]],
    };
    let along = Transformation::Move { offset: [0.0, 3.0] };
    same_as_without_parts(|_| transform(mirror, 0), 6);
    same_as_without_parts(|_| transform(mirror, 1), 12);
    // The unequal widths of the frame swap in the `part`, also in that of a copy (#654).
    let widths = json!({ "top": 0.08, "bottom": 0.08, "left": 0.1, "right": 0.06 });
    let fixture = promoted();
    let copied = applied(&fixture, &transform(mirror, 1));
    let frame_of = |path: &str| record(&fixture, path)["parameters"]["frame"]["widths"].clone();
    assert!(copied.new_entity_ids().contains(&"part-007".to_string()));
    assert_eq!(frame_of("objects/wall-002/part-007.json"), widths);
    assert_ne!(frame_of(&path_of("part-001")), widths);
    applied(&fixture, &transform(mirror, 0));
    assert_eq!(frame_of(&path_of("part-001")), widths);
    same_as_without_parts(|_| transform(along, 0), 6);
    same_as_without_parts(|_| transform(along, 2), 18);
    same_as_without_parts(
        |_| {
            ProjectChange::MultiplyOpening(MultiplyOpening {
                entity_id: "window-001".to_string(),
                count: 1,
                distance: 1.1,
            })
        },
        10,
    );
    // The window lies in the new part, the door in the old one.
    same_as_without_parts(
        |_| ProjectChange::SplitObjects {
            entity_ids: vec!["wall-001".to_string()],
            line: [[1.3, -1.0], [1.3, 1.0]],
        },
        6,
    );
    same_as_without_parts(
        |_| {
            ProjectChange::SplitWall(WallSplit {
                wall_id: "wall-001".to_string(),
                distance: 1.3,
                target: [1.3, 0.2],
                connections: Vec::new(),
            })
        },
        6,
    );
}

#[test]
fn copies_on_storeys_and_out_of_the_clipboard_have_their_own_parts() {
    let with_storey = |fixture: &ProjectFixture| {
        let mut storeys = record(fixture, "storeys.json");
        let mut upper = storeys["storeys"][0].clone();
        upper["id"] = json!("storey-upper");
        upper["name"] = json!("Upper");
        upper["elevation"] = json!(3.0);
        storeys["storeys"].as_array_mut().unwrap().push(upper);
        write(fixture, "storeys.json", &storeys);
    };
    same_as_without_parts(
        |fixture| {
            with_storey(fixture);
            ProjectChange::MoveToStoreys {
                entity_ids: vec!["wall-001".to_string()],
                storeys: vec!["storey-upper".to_string()],
                copy: true,
            }
        },
        12,
    );
    same_as_without_parts(
        |fixture| {
            with_storey(fixture);
            ProjectChange::Paste {
                clipboard: Clipboard::copy(&load(fixture), &["wall-001".to_string()]).unwrap(),
                storey: "storey-upper".to_string(),
            }
        },
        12,
    );
}

#[test]
fn an_opening_in_another_wall_keeps_its_parts() {
    let second_wall = |fixture: &ProjectFixture| {
        let mut wall = record(fixture, WALL);
        wall["id"] = json!("wall-002");
        // Against the first one, so that the sides swap.
        wall["placement"]["axis"] = json!([[4.0, 5.0, 0.0], [0.0, 5.0, 0.0]]);
        write(fixture, "objects/wall-002/object.json", &wall);
    };
    same_as_without_parts(
        |fixture| {
            second_wall(fixture);
            ProjectChange::RehostOpening(OpeningRehost {
                entity_id: "window-001".to_string(),
                host_ref: "wall-002".to_string(),
                center_distance: 2.0,
            })
        },
        6,
    );
}

/// The copy of a promoted frame, two levels below its wall, sits in the copy of its window, with
/// the copy of what sits in it, and changes alone.
#[test]
fn the_part_of_a_copy_is_changed_alone() {
    let mirror = Transformation::Mirror {
        axis: [[5.0, 0.0], [5.0, 1.0]],
    };
    for (change, wall, window) in [
        (transform(mirror, 1), "wall-002", "window-002"),
        (
            ProjectChange::MultiplyOpening(MultiplyOpening {
                entity_id: "window-001".to_string(),
                count: 1,
                distance: 1.1,
            }),
            "wall-001",
            "window-002",
        ),
    ] {
        let fixture = plain();
        promote(&fixture, "window-001", "frame");
        put_freeform(&fixture, "freeform-001", "part-001");
        let original = record(&fixture, &path_of("part-001"));
        let mut copied = original["parameters"].clone();
        if wall == "wall-002" {
            // The copy is the mirror image, its frame widths too (#654).
            copied["frame"]["widths"] =
                json!({ "top": 0.08, "bottom": 0.08, "left": 0.1, "right": 0.06 });
        }

        applied_as_one_step(&fixture, &change);

        let path = |id: &str| format!("objects/{wall}/{id}.json");
        let part = parts(&fixture)
            .into_iter()
            .find(|id| id != "part-001")
            .expect("a copy of the part");
        let copy = record(&fixture, &path(&part));
        assert_eq!(copy["references"], json!({ "hostRef": window }));
        assert_eq!(copy["parameters"], copied);
        let snapshot = load(&fixture);
        let hosted: Vec<_> = snapshot
            .objects()
            .iter()
            .filter(|object| object.host_reference() == Some(part.as_str()))
            .map(|object| object.object_type())
            .collect();
        assert_eq!(hosted, ["freeform"]);

        applied(
            &fixture,
            &change_settings(
                &[window],
                vec![ParameterSetting::number("frame.widths.left", 0.09)],
            ),
        );
        assert_eq!(
            record(&fixture, &path(&part))["parameters"]["frame"]["widths"]["left"],
            0.09
        );
        assert_eq!(record(&fixture, &path_of("part-001")), original);
    }
}
