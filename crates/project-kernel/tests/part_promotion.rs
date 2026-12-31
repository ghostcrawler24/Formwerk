//! „Detail fördern“ and „Detail zurücknehmen“ (#643, ADR 0022) at Seam A (ADR 0001): a detail
//! of a window or door becomes a Subblock of the kind `part` with its own values, and goes back
//! into its host with the file of the host as it was.

use std::collections::BTreeSet;

use project_kernel::{
    AiAccess, AiLock, ChangeOutcome, ChangeSource, ChangeStatus, Criterion, MoveIntoBlock,
    OpeningTypeValue, ParameterSetting, ParameterValue, PartPromotion, ProjectChange,
    ProjectKernelError, ProjectSnapshot, ValidationSeverity, ValueOrigin, ViewOverrideSetting,
    apply_change, apply_change_from, cad_attribute_usages, component_module, load_project,
    migrate_views_in_folder, object_parameter_list, object_parameters, objects_locked_for_ai,
    objects_on_locked_layers, objects_with_renovation_status, parameter_list, parameter_origins,
    parameter_record_path, preset_parameter_list, renovation_plan_status, select_by_criteria,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW: &str = "objects/wall-001/window-001.json";
const DOOR: &str = "objects/wall-001/door-001.json";
const PART: &str = "objects/wall-001/part-001.json";

/// The wall `wall-001` with the window `window-001` and the door `door-001`, whose files are as
/// Formwerk writes them, with `window` and `door` as further values of their `parameters`.
fn project(window: Value, door: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    for (path, text, values) in [
        (
            WINDOW,
            include_str!(
                "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
            ),
            window,
        ),
        (
            DOOR,
            include_str!(
                "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json"
            ),
            door,
        ),
    ] {
        let mut record: Value = serde_json::from_str(text).unwrap();
        for (key, value) in values.as_object().unwrap() {
            record["parameters"][key] = value.clone();
        }
        write(&fixture, path, &record);
    }
    fixture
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

fn promotion(entity_id: &str, part: &str) -> ProjectChange {
    ProjectChange::PromotePart(PartPromotion {
        entity_id: entity_id.to_string(),
        part: part.to_string(),
    })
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

#[test]
fn a_promoted_frame_is_a_subblock_with_the_values_the_window_had() {
    let fixture = project(
        json!({ "frame": { "width": 0.09, "depth": 0.1 }, "glazing": { "panes": 2 } }),
        json!({}),
    );

    let outcome = applied(&fixture, &promotion("window-001", "frame"));

    assert_eq!(outcome.new_entity_ids(), ["part-001"]);
    let part = record(&fixture, PART);
    assert_eq!(part["id"], "part-001");
    assert_eq!(part["type"], "part");
    assert_eq!(part["role"], "subblock");
    assert_eq!(part["name"], "Rahmen");
    assert_eq!(part["references"], json!({ "hostRef": "window-001" }));
    assert_eq!(part["parameters"]["part"], "frame");
    assert_eq!(
        part["parameters"]["frame"],
        json!({ "width": 0.09, "depth": 0.1 })
    );
    // Layer, Storey and Renovation Status come from the host.
    for field in ["layerRef", "renovationStatus", "placement"] {
        assert_eq!(part.get(field), None, "{field}");
    }
    let window = record(&fixture, WINDOW);
    assert_eq!(window["parameters"].get("frame"), None);
    assert_eq!(window["parameters"]["glazing"], json!({ "panes": 2 }));
}

/// Every detail with its host, its field and own values of it.
fn details() -> [(&'static str, &'static str, &'static str, Value); 6] {
    [
        (
            "window-001",
            "frame",
            "frame",
            json!({ "depth": 0.1, "width": 0.09 }),
        ),
        ("window-001", "glazing", "glazing", json!({ "panes": 2 })),
        ("window-001", "sill-interior", "sillInterior", json!({})),
        (
            "window-001",
            "sill-exterior",
            "sillExterior",
            json!({ "projection": 0.05 }),
        ),
        (
            "door-001",
            "door-frame",
            "doorFrame",
            json!({ "width": 0.07 }),
        ),
        ("door-001", "leaf", "leaf", json!({ "thickness": 0.05 })),
    ]
}

/// The project with own values of every detail, among the other parameters of its host.
fn furnished() -> ProjectFixture {
    let mut window = json!({ "exteriorSide": "right" });
    let mut door = json!({ "hingeSide": "right" });
    for (host, _, field, values) in details() {
        let record = if host == "window-001" {
            &mut window
        } else {
            &mut door
        };
        record[field] = values;
    }
    window["installationGap"] = json!(0.01);
    door["undercut"] = json!(0.01);
    project(window, door)
}

fn path_of(entity_id: &str) -> String {
    format!("objects/wall-001/{entity_id}.json")
}

fn load(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).expect("the project loads")
}

fn demotion(id: &str) -> ProjectChange {
    ProjectChange::DemotePart(id.to_string())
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

/// The Validation Errors of the project, each with its code.
fn errors(fixture: &ProjectFixture) -> Vec<(Option<String>, String)> {
    validate_project(&load(fixture))
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| {
            (
                error.code().map(str::to_string),
                error.message().to_string(),
            )
        })
        .collect()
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

fn value(snapshot: &ProjectSnapshot, id: &str, key: &str) -> Option<ParameterValue> {
    object_parameters(snapshot, id)
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{id} has no parameter {key}"))
        .value
}

/// Window Types `window-type-001` with a frame and a sill inside and `window-type-002` with
/// neither; the window has the first.
fn with_type(fixture: &ProjectFixture) {
    fixture.write(
        "cad/window-types.json",
        json!({ "recordSchemaVersion": 1, "entries": [
            { "id": "window-type-001", "code": "F01", "name": "Holz", "values": {
                "frame": { "width": 0.12, "depth": 0.11 }, "sillInterior": { "projection": 0.2 }
            } },
            { "id": "window-type-002", "code": "F02", "name": "Schlicht", "values": {} },
        ] })
        .to_string(),
    );
    let mut window = record(fixture, WINDOW);
    window["references"]["typeRef"] = json!("window-type-001");
    write(fixture, WINDOW, &window);
}

#[test]
fn every_detail_goes_into_its_part_and_back_character_by_character() {
    for (host, part, field, values) in details() {
        let fixture = furnished();
        let before = text(&fixture, &path_of(host));

        applied(&fixture, &promotion(host, part));
        assert_eq!(errors(&fixture), [], "{part}");
        assert_eq!(
            record(&fixture, PART)["parameters"][field],
            values,
            "{part}"
        );

        applied(&fixture, &demotion("part-001"));
        assert_eq!(text(&fixture, &path_of(host)), before, "{part}");
        assert!(!fixture.path().join(PART).exists(), "{part}");
    }
}

#[test]
fn details_promoted_together_go_back_in_any_order() {
    let windows: Vec<_> = details().into_iter().take(4).collect();
    for turn in 0..4 {
        for reversed in [false, true] {
            let fixture = furnished();
            let before = text(&fixture, WINDOW);
            for (host, part, ..) in &windows {
                applied(&fixture, &promotion(host, part));
            }
            let mut order: Vec<usize> = (0..4).map(|index| (index + turn) % 4 + 1).collect();
            if reversed {
                order.reverse();
            }
            for number in order {
                applied(&fixture, &demotion(&format!("part-{number:03}")));
            }
            assert_eq!(text(&fixture, WINDOW), before, "{turn} {reversed}");
        }
    }
}

#[test]
fn a_detail_without_values_of_its_own_leaves_the_file_of_its_host_alone() {
    let fixture = project(json!({}), json!({}));
    let before = text(&fixture, WINDOW);

    applied(&fixture, &promotion("window-001", "frame"));
    assert_eq!(text(&fixture, WINDOW), before);
    assert_eq!(
        record(&fixture, PART)["parameters"],
        json!({ "part": "frame", "frame": {} })
    );

    applied(&fixture, &demotion("part-001"));
    assert_eq!(text(&fixture, WINDOW), before);
}

#[test]
fn undo_gives_every_file_back_and_the_id_stays_retired() {
    let fixture = furnished();
    let start = fixture.files();
    let promoted = applied(&fixture, &promotion("window-001", "frame"));
    let with_part = fixture.files();
    let demoted = applied(&fixture, &demotion("part-001"));

    applied(&fixture, demoted.undo().expect("an Undo Step"));
    assert_eq!(fixture.files(), with_part);
    applied(&fixture, demoted.redo().expect("a Redo Step"));

    let again = applied(&fixture, &promotion("window-001", "frame"));
    assert_eq!(again.new_entity_ids(), ["part-002"]);
    applied(&fixture, again.undo().unwrap());
    applied(&fixture, demoted.undo().unwrap());
    applied(&fixture, promoted.undo().unwrap());
    // Only the counter stays, so that no ID comes back.
    let (counters, files): (Vec<_>, Vec<_>) = fixture
        .files()
        .into_iter()
        .partition(|(path, _)| path == "id-counters.json");
    assert_eq!(files, start);
    let counters: Value = serde_json::from_str(&counters[0].1).unwrap();
    assert_eq!(counters["counters"]["part"], 2);
}

#[test]
fn a_part_taken_back_takes_its_view_override_along() {
    let fixture = furnished();
    migrate_views_in_folder(&load(&fixture)).unwrap();
    applied(&fixture, &promotion("window-001", "frame"));
    let view = load(&fixture).views()[0].id().to_string();
    applied(
        &fixture,
        &ProjectChange::SetViewOverride(ViewOverrideSetting {
            view_id: view,
            entity_ids: vec!["part-001".to_string(), "window-001".to_string()],
            settings: vec![setting("color", ParameterValue::Text("#cc0000".into()))],
        }),
    );
    let targets = || -> Vec<String> {
        let snapshot = load(&fixture);
        let overrides = snapshot.view_overrides().iter();
        overrides
            .filter_map(|item| item.related_object_reference())
            .map(str::to_string)
            .collect()
    };
    assert_eq!(targets(), ["part-001", "window-001"]);

    let demoted = applied(&fixture, &demotion("part-001"));

    assert_eq!(targets(), ["window-001"]);
    assert_eq!(errors(&fixture), []);
    applied(&fixture, demoted.undo().expect("an Undo Step"));
    assert_eq!(targets(), ["part-001", "window-001"]);
}

#[test]
fn only_a_detail_the_opening_has_can_be_promoted_and_only_once() {
    let fixture = project(json!({ "windowKind": "empty" }), json!({}));
    let refused = |id: &str, part: &str| refusal(&fixture, &promotion(id, part));
    assert_eq!(
        refused("wall-001", "frame"),
        "wall-001 is no window or door of the project"
    );
    assert_eq!(
        refused("window-001", "handle"),
        "handle is no detail of a window"
    );
    assert_eq!(
        refused("window-001", "leaf"),
        "leaf is no detail of a window"
    );
    assert_eq!(refused("door-001", "frame"), "frame is no detail of a door");
    assert_eq!(refused("window-001", "frame"), "window-001 has no frame");
    assert_eq!(
        refused("window-001", "glazing"),
        "window-001 has no glazing"
    );
    assert_eq!(
        refused("window-001", "sill-interior"),
        "window-001 has no sill-interior"
    );

    applied(&fixture, &promotion("door-001", "leaf"));
    assert_eq!(
        refused("door-001", "leaf"),
        "the leaf of door-001 is promoted already: part-001"
    );
}

#[test]
fn a_part_other_components_sit_in_cannot_be_taken_back() {
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    let mut hook: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-nested-subblocks/objects/wall-001/freeform-001.json"
    ))
    .unwrap();
    hook["references"]["hostRef"] = json!("part-001");
    write(&fixture, "objects/wall-001/freeform-001.json", &hook);
    // Wall, window, promoted frame and what sits in it: a valid project over four levels.
    assert_eq!(errors(&fixture), []);

    assert_eq!(
        refusal(&fixture, &demotion("part-001")),
        "freeform-001 sits in part-001, so it cannot be taken back"
    );
    assert_eq!(
        refusal(&fixture, &demotion("window-001")),
        "window-001 is no promoted detail of the project"
    );
}

#[test]
fn the_value_of_the_part_goes_before_the_type_of_the_host_and_that_before_the_standard() {
    let fixture = project(json!({ "frame": { "width": 0.09 } }), json!({}));
    with_type(&fixture);
    let read = |id: &str, key: &str| value(&load(&fixture), id, key);
    applied(&fixture, &promotion("window-001", "frame"));
    applied(&fixture, &promotion("window-001", "glazing"));

    for id in ["window-001", "part-001"] {
        assert_eq!(read(id, "frame.width"), Some(ParameterValue::Number(0.09)));
        assert_eq!(read(id, "frame.depth"), Some(ParameterValue::Number(0.11)));
    }
    assert_eq!(
        read("part-002", "glazing.panes"),
        read("window-001", "glazing.panes")
    );
    let origins = parameter_origins(&load(&fixture), "part-001").unwrap();
    assert!(origins.iter().all(|(key, _)| key.starts_with("frame.")));
    assert!(origins.contains(&("frame.width".to_string(), ValueOrigin::Override)));
    assert!(origins.contains(&("frame.depth".to_string(), ValueOrigin::Type)));

    // Taken back into the type, the value leaves the part, not the window.
    applied(
        &fixture,
        &ProjectChange::ResetToType(OpeningTypeValue {
            entity_id: "window-001".to_string(),
            key: "frame.width".to_string(),
        }),
    );
    assert_eq!(record(&fixture, PART)["parameters"]["frame"], json!({}));
    assert_eq!(
        read("part-001", "frame.width"),
        Some(ParameterValue::Number(0.12))
    );
}

#[test]
fn a_promoted_sill_is_on_without_values_and_stays_where_only_it_keeps_it() {
    let fixture = project(json!({}), json!({}));
    with_type(&fixture);
    let before = text(&fixture, WINDOW);
    applied(&fixture, &promotion("window-001", "sill-interior"));
    assert_eq!(text(&fixture, WINDOW), before);

    // The type loses the sill; the window has it by its part.
    let types = text(&fixture, "cad/window-types.json");
    fixture.write(
        "cad/window-types.json",
        types.replace("\"sillInterior\":{\"projection\":0.2}", "\"division\":{}"),
    );
    let on = |fixture: &ProjectFixture| value(&load(fixture), "window-001", "sillInterior");
    assert_eq!(on(&fixture), Some(ParameterValue::Switch(true)));
    applied(&fixture, &demotion("part-001"));
    assert_eq!(on(&fixture), Some(ParameterValue::Switch(true)));
}

#[test]
fn a_setting_at_the_window_or_at_the_part_is_written_into_the_part() {
    for id in ["window-001", "part-001"] {
        let fixture = furnished();
        applied(&fixture, &promotion("window-001", "frame"));
        let window = text(&fixture, WINDOW);

        let outcome = applied(
            &fixture,
            &change_settings(&[id], vec![ParameterSetting::number("frame.width", 0.1)]),
        );

        assert_eq!(outcome.changed_records().len(), 1, "{id}");
        assert_eq!(text(&fixture, WINDOW), window, "{id}");
        assert_eq!(
            record(&fixture, PART)["parameters"]["frame"],
            json!({ "depth": 0.1, "width": 0.1 }),
            "{id}"
        );
    }
    // Both chosen together, too, are one change of one file.
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    let both = applied(
        &fixture,
        &change_settings(
            &["window-001", "part-001"],
            vec![ParameterSetting::number("frame.width", 0.1)],
        ),
    );
    assert_eq!(both.changed_records().len(), 1);
}

#[test]
fn a_setting_of_the_window_itself_leaves_the_part_alone() {
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    let part = text(&fixture, PART);

    applied(
        &fixture,
        &change_settings(
            &["window-001"],
            vec![ParameterSetting::number("glazing.thickness", 0.03)],
        ),
    );

    assert_eq!(text(&fixture, PART), part);
    assert_eq!(
        record(&fixture, WINDOW)["parameters"]["glazing"],
        json!({ "panes": 2, "thickness": 0.03 })
    );
}

#[test]
fn a_setting_at_the_part_holds_the_conditions_of_the_window() {
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));

    let per_side = change_settings(
        &["part-001"],
        vec![ParameterSetting::number("frame.widths.top", 0.1)],
    );
    assert!(refusal(&fixture, &per_side).contains("frame.widths.top does not apply"));
    // The field of another detail and that of the window are none of the part.
    for key in ["glazing.thickness", "width", "layerRef", "renovationStatus"] {
        refusal(
            &fixture,
            &change_settings(&["part-001"], vec![ParameterSetting::number(key, 0.1)]),
        );
    }
    refusal(
        &fixture,
        &change_settings(
            &["part-001"],
            vec![setting("part", ParameterValue::Text("glazing".into()))],
        ),
    );
    applied(
        &fixture,
        &change_settings(
            &["part-001"],
            vec![setting(
                "frame.sides",
                ParameterValue::Text("perSide".into()),
            )],
        ),
    );
    applied(&fixture, &per_side);
    assert_eq!(
        record(&fixture, PART)["parameters"]["frame"]["widths"]["top"],
        0.1
    );
}

#[test]
fn a_promoted_detail_cannot_be_switched_off() {
    let fixture = furnished();
    with_type(&fixture);
    applied(&fixture, &promotion("window-001", "sill-exterior"));
    applied(&fixture, &promotion("window-001", "frame"));

    let off = |key: &str, value| {
        refusal(
            &fixture,
            &change_settings(&["window-001"], vec![setting(key, value)]),
        )
    };
    let message = off("sillExterior", ParameterValue::Switch(false));
    assert!(
        message.contains("Fensterbank außen von window-001"),
        "{message}"
    );
    assert!(message.contains("part-001"), "{message}");
    assert!(message.contains("„Detail zurücknehmen“"), "{message}");
    let message = off("windowKind", ParameterValue::Text("empty".into()));
    assert!(message.contains("part-00"), "{message}");
    // A type without the sill, and the sill reset to the type, which lacks it.
    off("typeRef", ParameterValue::Text("window-type-002".into()));
    refusal(
        &fixture,
        &ProjectChange::ResetToType(OpeningTypeValue {
            entity_id: "window-001".to_string(),
            key: "sillExterior".to_string(),
        }),
    );
}

#[test]
fn a_part_has_only_the_parameters_of_its_detail() {
    let fixture = furnished();
    for (host, part, ..) in details() {
        applied(&fixture, &promotion(host, part));
    }
    let snapshot = load(&fixture);
    let keys = |id: &str| -> Vec<String> {
        object_parameter_list(&snapshot, id)
            .unwrap()
            .into_iter()
            .map(|parameter| parameter.key)
            .collect()
    };
    assert_eq!(
        keys("part-002"),
        [
            "part",
            "glazing.thickness",
            "glazing.materialRef",
            "glazing.panes",
            "description"
        ]
    );
    assert_eq!(
        keys("part-003"),
        [
            "part",
            "sillInterior.projection",
            "sillInterior.thickness",
            "sillInterior.sideOverhang",
            "sillInterior.materialRef",
            "description"
        ]
    );
    // Every parameter a condition of the list asks for is in the list.
    for (number, (_, part, field, _)) in details().into_iter().enumerate() {
        let id = format!("part-{:03}", number + 1);
        let list = object_parameter_list(&snapshot, &id).unwrap();
        for parameter in &list {
            if let Some(condition) = &parameter.condition {
                assert!(
                    list.iter().any(|other| other.key == condition.key),
                    "{part}"
                );
            }
        }
        assert_eq!(
            value(&snapshot, &id, "part"),
            Some(ParameterValue::Text(part.into()))
        );
        assert!(
            keys(&id)
                .iter()
                .any(|key| key.starts_with(&format!("{field}.")))
        );
    }
    // The kind has those of every detail; no tool draws it, so it has no presets.
    let all = parameter_list("part").unwrap();
    assert!(
        ["frame.width", "leaf.thickness"]
            .iter()
            .all(|key| all.iter().any(|parameter| parameter.key == *key))
    );
    assert!(
        all.iter()
            .all(|parameter| parameter.key != "renovationStatus")
    );
    assert_eq!(preset_parameter_list("part"), None);
    let path = |key| parameter_record_path("part", key);
    assert_eq!(path("part").as_deref(), Some("parameters.part"));
    assert_eq!(
        path("leaf.thickness").as_deref(),
        Some("parameters.leaf.thickness")
    );
    assert_eq!(path("width"), None);
}

#[test]
fn a_part_that_does_not_fit_its_host_is_a_validation_error() {
    let codes = |edit: &dyn Fn(&mut Value)| {
        let fixture = furnished();
        applied(&fixture, &promotion("window-001", "frame"));
        let mut part = record(&fixture, PART);
        edit(&mut part);
        write(&fixture, PART, &part);
        errors(&fixture)
            .into_iter()
            .map(|(_, message)| message)
            .collect::<Vec<_>>()
            .join("; ")
    };
    assert_eq!(codes(&|_| {}), "");
    let unknown = codes(&|part| part["parameters"]["part"] = json!("handle"));
    assert!(unknown.contains("must declare parameters.part as one of frame, glazing,"));
    let wall = codes(&|part| part["references"]["hostRef"] = json!("wall-001"));
    assert!(
        wall.contains("requires a window host, got wall host wall-001"),
        "{wall}"
    );
    let door = codes(&|part| part["references"]["hostRef"] = json!("door-001"));
    assert!(
        door.contains("requires a window host, got door host door-001"),
        "{door}"
    );
    let block = codes(&|part| part["role"] = json!("block"));
    assert!(
        block.contains("part objects must use role subblock"),
        "{block}"
    );
    let empty = codes(&|part| {
        part["parameters"].as_object_mut().unwrap().remove("frame");
    });
    assert!(empty.contains("must declare parameters.frame"), "{empty}");
    let foreign = codes(&|part| part["parameters"]["glazing"] = json!({}));
    assert!(foreign.contains("parameters.glazing is no value of the detail frame"));
    let position = codes(&|part| part["parameters"]["hostPosition"] = json!(-1));
    assert!(
        position.contains("parameters.hostPosition must be"),
        "{position}"
    );
    // What its host decides stands there alone.
    for (field, value) in [
        ("layerRef", json!("layer-001")),
        ("renovationStatus", json!("existing")),
    ] {
        let twice = codes(&|part| part[field] = value.clone());
        assert!(
            twice.contains(&format!("must not declare {field}")),
            "{twice}"
        );
    }
    let storey = codes(&|part| part["references"]["baseStorey"] = json!("storey-ground"));
    assert!(
        storey.contains("must not declare references.baseStorey"),
        "{storey}"
    );
}

#[test]
fn two_parts_of_one_detail_and_values_left_in_the_host_are_validation_errors() {
    let fixture = furnished();
    let before = text(&fixture, WINDOW);
    applied(&fixture, &promotion("window-001", "frame"));
    let mut second = record(&fixture, PART);
    second["id"] = json!("part-002");
    write(&fixture, "objects/wall-001/part-002.json", &second);

    let found = errors(&fixture);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0.as_deref(), Some("duplicatePart"));
    assert!(found[0].1.starts_with("part part-002"), "{}", found[0].1);

    // „Detail zurücknehmen“ mends it, whichever goes.
    for (goes, stays) in [("part-001", "part-002"), ("part-002", "part-001")] {
        let copy = furnished();
        applied(&copy, &promotion("window-001", "frame"));
        write(&copy, "objects/wall-001/part-002.json", &second);
        applied(&copy, &demotion(goes));
        assert_eq!(errors(&copy), []);
        applied(&copy, &demotion(stays));
        assert_eq!(text(&copy, WINDOW), before);
    }

    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    fixture.write(WINDOW, before);
    let found = errors(&fixture);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0.as_deref(), Some("detailInHost"));
}

#[test]
fn a_promoted_frame_of_an_empty_window_is_an_error_taking_it_back_mends() {
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    let mut window = record(&fixture, WINDOW);
    window["parameters"]["windowKind"] = json!("empty");
    write(&fixture, WINDOW, &window);
    let found = errors(&fixture);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].1.contains("„Detail zurücknehmen“"),
        "{}",
        found[0].1
    );

    applied(&fixture, &demotion("part-001"));
    assert_eq!(errors(&fixture), []);
}

#[test]
fn the_building_material_of_a_part_is_used_and_must_exist() {
    let fixture = project(json!({}), json!({}));
    applied(&fixture, &promotion("window-001", "frame"));
    let mut part = record(&fixture, PART);
    part["parameters"]["frame"]["materialRef"] = json!("material-099");
    write(&fixture, PART, &part);
    let found = errors(&fixture);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(
        found[0].1,
        "part part-001 parameters.frame.materialRef references missing Building Material material-099"
    );
    assert_eq!(
        cad_attribute_usages(&load(&fixture)).get("material-099"),
        Some(&1)
    );
}

#[test]
fn layer_renovation_status_and_ai_lock_of_the_window_hold_for_its_part() {
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    let layers = text(&fixture, "cad/layers.json");
    fixture.write(
        "cad/layers.json",
        layers.replace("\"visible\": true", "\"visible\": true, \"locked\": true"),
    );
    let part = |ids: BTreeSet<String>| ids.contains("part-001");
    assert!(part(objects_on_locked_layers(&load(&fixture))));
    fixture.write("cad/layers.json", layers);

    // The wall too: what sits in a new one counts as new.
    applied(
        &fixture,
        &change_settings(
            &["wall-001", "window-001"],
            vec![setting(
                "renovationStatus",
                ParameterValue::Text("existing".into()),
            )],
        ),
    );
    let snapshot = load(&fixture);
    assert_eq!(renovation_plan_status(&snapshot, "part-001"), "existing");
    assert!(part(objects_with_renovation_status(
        &snapshot,
        &["existing"]
    )));
    assert!(!part(objects_with_renovation_status(&snapshot, &["new"])));
    for (field, value) in [("layer", "layer-001"), ("renovationStatus", "existing")] {
        let found = select_by_criteria(&snapshot, &[criterion(field, value)], None).unwrap();
        assert!(found.iter().any(|id| id == "part-001"), "{field}");
    }

    applied(
        &fixture,
        &ProjectChange::ChangeAiAccess {
            entity_ids: vec!["window-001".to_string()],
            access: AiAccess::Locked,
        },
    );
    assert!(part(objects_locked_for_ai(&load(&fixture))));
    let change = change_settings(
        &["part-001"],
        vec![ParameterSetting::number("frame.width", 0.1)],
    );
    let ai = |allowed_once: Vec<String>| {
        apply_change_from(fixture.path(), &change, &ChangeSource::Ai { allowed_once }).unwrap()
    };
    let blocked = ai(Vec::new());
    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    // The window is asked for, not the part, which has no lock of its own.
    let locked: Vec<_> = blocked
        .locked_for_ai()
        .iter()
        .map(|locked| (locked.entity_id(), locked.lock()))
        .collect();
    assert_eq!(locked, [("window-001", AiLock::AiAccess)]);
    assert_eq!(
        ai(vec!["window-001".to_string()]).status(),
        ChangeStatus::Accepted
    );

    // The same when something goes into the part (#642).
    let mut freeform: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-freeform/objects/freeform-001/object.json"
    ))
    .unwrap();
    freeform["references"]["baseStorey"] = json!("storey-ground");
    write(&fixture, "objects/freeform-001/object.json", &freeform);
    let into_part = ProjectChange::MoveIntoBlock(MoveIntoBlock {
        entity_ids: vec!["freeform-001".to_string()],
        host_ref: Some("part-001".to_string()),
    });
    let ai = ChangeSource::Ai {
        allowed_once: Vec::new(),
    };
    let blocked = apply_change_from(fixture.path(), &into_part, &ai).unwrap();
    let locked: Vec<_> = blocked.locked_for_ai().iter().collect();
    assert_eq!(locked.len(), 1);
    assert_eq!(locked[0].entity_id(), "window-001");
    applied(&fixture, &into_part);
    assert_eq!(errors(&fixture), []);
}

#[test]
fn a_part_has_the_box_of_its_host_its_key_values_and_no_quantities() {
    let fixture = furnished();
    applied(&fixture, &promotion("window-001", "frame"));
    let snapshot = load(&fixture);
    let bounds = |id: &str| {
        let record = snapshot
            .record(std::path::PathBuf::from(path_of(id)))
            .unwrap();
        let object = snapshot.objects().iter().find(|object| object.id() == id);
        let module = component_module(object.unwrap().kind()).unwrap();
        let json = record.json().unwrap();
        (
            module.bounding_box(&snapshot, json),
            module.plan_parts(&snapshot, json),
            module.key_values(&snapshot, json),
            module.lists_quantities(),
        )
    };
    let (window, part) = (bounds("window-001"), bounds("part-001"));
    assert!(part.0.is_some());
    assert_eq!(part.0, window.0);
    assert_eq!(part.1, window.1);
    assert_eq!(
        part.2,
        [
            ("part", json!("frame")),
            ("width", json!(0.09)),
            ("depth", json!(0.1))
        ]
    );
    assert!(!part.3);
}

fn criterion(field: &str, value: &str) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: "is".to_string(),
        value: json!(value),
    }
}

/// The fixture that shows the format: valid, with the keys in the order „Detail fördern“ writes.
#[test]
fn the_fixture_is_valid_and_goes_back_into_its_window() {
    let fixture = ProjectFixture::empty_folder("valid-part");
    let source = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-part");
    for path in [
        "project.json",
        "storeys.json",
        "cad/layers.json",
        "objects/wall-001/object.json",
        "objects/wall-001/window-001.json",
        PART,
        "objects/wall-001/freeform-001.json",
    ] {
        fixture.write(path, std::fs::read(source.join(path)).unwrap());
    }
    assert_eq!(errors(&fixture), []);
    let written = record(&fixture, PART);

    applied(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["freeform-001".to_string()]),
    );
    applied(&fixture, &demotion("part-001"));
    applied(&fixture, &promotion("window-001", "frame"));

    let mut again = record(&fixture, "objects/wall-001/part-002.json");
    again["id"] = json!("part-001");
    assert_eq!(again.to_string(), written.to_string());
}
