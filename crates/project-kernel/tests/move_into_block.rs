//! „In Block aufnehmen“ and „Aus Block lösen“ (#642) at Seam A (ADR 0001): a Freiform or an
//! Objekt goes into another component and out of it again, with all that sits in it, its role,
//! host, Storey and file, in one change with one Undo Step.

use project_kernel::{
    AiAccess, AiLock, CadAttributeEdit, CadAttributeKind, ChangeOperation, ChangeOutcome,
    ChangeSource, ChangeStatus, Criterion, MergeInfo, MergeSession, MoveIntoBlock, NewStair,
    NewWall, NewWindow, ObjectTransform, OpeningAnchor, ParameterSetting, ParameterValue,
    ProjectChange, ProjectKernelError, StoreyEntry, TakeOver, Transformation, ValidationSeverity,
    WallSide, apply_change, apply_change_from, load_project, select_by_criteria,
    summarize_project_change, validate_project_path, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `wall-001` with `window-001`, `wall-002` with nothing in it, and as Blocks `freeform-001`
/// with `freeform-002` in it and `freeform-003` in that, and the Objekt `generic-001`.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for y in [0.0, 3.0] {
        accept(
            &fixture,
            &ProjectChange::CreateWall(NewWall {
                base_storey: "storey-ground".to_string(),
                start: [0.0, y],
                end: [6.0, y],
                parameters: vec![
                    ParameterSetting::number("height", 2.8),
                    ParameterSetting::number("thickness", 0.24),
                ],
                connections: Default::default(),
            }),
        );
    }
    accept(
        &fixture,
        &ProjectChange::CreateWindow(NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 1.5,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![ParameterSetting::number("width", 1.0)],
        }),
    );
    fixture.write(
        "assets/asset-001/asset.json",
        json!({
            "id": "asset-001",
            "recordSchemaVersion": 1,
            "type": "importedAsset",
            "name": "Griff"
        })
        .to_string(),
    );
    let size = json!({ "size": [0.8, 0.2, 0.2] });
    let mesh = json!({ "kind": "assetReference", "assetRef": "asset-001" });
    for (path, id, kind, host, parameters) in [
        (
            "freeform-001/object",
            "freeform-001",
            "freeform",
            None,
            &size,
        ),
        (
            "freeform-001/freeform-002",
            "freeform-002",
            "freeform",
            Some("freeform-001"),
            &size,
        ),
        (
            "freeform-001/freeform-003",
            "freeform-003",
            "freeform",
            Some("freeform-002"),
            &size,
        ),
        (
            "generic-001/object",
            "generic-001",
            "genericObject",
            None,
            &mesh,
        ),
    ] {
        fixture.write(
            &format!("objects/{path}.json"),
            written(&record(id, kind, host, parameters)),
        );
    }
    assert_valid(&fixture);
    fixture
}

/// The record of `id`: a Subblock in `host`, without one a Block on the ground Storey.
fn record(id: &str, kind: &str, host: Option<&str>, parameters: &Value) -> Value {
    let (role, references, frame) = match host {
        Some(host) => ("subblock", json!({ "hostRef": host }), "host"),
        None => ("block", json!({ "baseStorey": "storey-ground" }), "project"),
    };
    json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": kind,
        "role": role,
        "name": format!("Name of {id}"),
        "layerRef": "layer-001",
        "references": references,
        "placement": { "coordinateFrame": frame },
        "parameters": parameters
    })
}

/// The text of a record as Formwerk writes it.
fn written(record: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(record).unwrap())
}

fn into(entity_ids: &[&str], host: &str) -> ProjectChange {
    ProjectChange::MoveIntoBlock(MoveIntoBlock {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        host_ref: Some(host.to_string()),
    })
}

fn out(entity_ids: &[&str]) -> ProjectChange {
    ProjectChange::MoveIntoBlock(MoveIntoBlock {
        entity_ids: entity_ids.iter().map(|id| id.to_string()).collect(),
        host_ref: None,
    })
}

fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

/// The text of the error that keeps `change` from being checked at all; nothing is written.
fn error_of(fixture: &ProjectFixture, change: &ProjectChange) -> String {
    let before = fixture.files();
    let error = apply_change(fixture.path(), change).unwrap_err();
    assert_eq!(fixture.files(), before);
    error.to_string()
}

fn assert_valid(fixture: &ProjectFixture) {
    let report = validate_project_path(fixture.path()).unwrap();
    assert!(report.is_success(), "{report:?}");
}

/// The 3D Objects but the walls and the window: path below `objects/`, role, host and Base
/// Storey, by path.
fn placed(fixture: &ProjectFixture) -> Vec<String> {
    fixture
        .files()
        .into_iter()
        .filter_map(|(path, text)| {
            let path = path.strip_prefix("objects/")?.to_string();
            let json: Value = serde_json::from_str(&text).unwrap();
            let references = &json["references"];
            let text = |value: &Value| value.as_str().map(str::to_string);
            let place = match (
                text(&references["hostRef"]),
                text(&references["baseStorey"]),
            ) {
                (Some(host), None) => format!("in {host}"),
                (None, Some(storey)) => format!("on {storey}"),
                other => format!("{other:?}"),
            };
            ["freeform", "genericObject"]
                .contains(&json["type"].as_str()?)
                .then(|| format!("{path}: {} {place}", json["role"].as_str().unwrap()))
        })
        .collect()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

/// Rückgängig of `outcome` gives every file back as in `before`, Wiederholen as after it.
fn assert_undo_and_redo(
    fixture: &ProjectFixture,
    outcome: &ChangeOutcome,
    before: &[(String, String)],
) {
    let after = fixture.files();
    accept(fixture, outcome.undo().unwrap());
    assert_eq!(fixture.files(), before);
    accept(fixture, outcome.redo().unwrap());
    assert_eq!(fixture.files(), after);
}

#[test]
fn a_freeform_goes_into_a_window_with_its_chain_and_out_again_onto_the_storey_of_the_wall() {
    let fixture = project();
    let before = fixture.files();

    let taken = accept(&fixture, &into(&["freeform-001"], "window-001"));

    assert_eq!(
        placed(&fixture),
        [
            "generic-001/object.json: block on storey-ground",
            "wall-001/freeform-001.json: subblock in window-001",
            "wall-001/freeform-002.json: subblock in freeform-001",
            "wall-001/freeform-003.json: subblock in freeform-002",
        ]
    );
    // Its values, its name and its Layer stay; the Layer every 3D Object must have.
    assert_eq!(
        json_of(&fixture, "objects/wall-001/freeform-001.json"),
        record(
            "freeform-001",
            "freeform",
            Some("window-001"),
            &json!({ "size": [0.8, 0.2, 0.2] })
        )
    );
    assert!(!fixture.path().join("objects/freeform-001").exists());
    assert!(taken.new_entity_ids().is_empty());
    let entries = taken
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.operation()))
        .collect::<Vec<_>>();
    assert_eq!(
        entries,
        ["freeform-001", "freeform-002", "freeform-003"].map(|id| (id, ChangeOperation::Updated))
    );
    assert_valid(&fixture);
    assert_undo_and_redo(&fixture, &taken, &before);

    let inside = fixture.files();
    let released = accept(&fixture, &out(&["freeform-001"]));

    assert_eq!(fixture.files(), before);
    assert_undo_and_redo(&fixture, &released, &inside);
}

/// A stair (#603) hosts like every other Block (ADR 0022): what sits in it is found with it, goes
/// along with its copy and is deleted with it.
#[test]
fn a_freeform_goes_into_a_stair_and_from_then_on_along_with_it() {
    let fixture = project();
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 2.8,
    };
    accept(
        &fixture,
        &ProjectChange::ChangeStoreys(vec![
            storey(Some("storey-ground"), "EG", 0.0),
            storey(None, "OG", 2.8),
        ]),
    );
    accept(
        &fixture,
        &ProjectChange::CreateStair(NewStair {
            base_storey: "storey-ground".to_string(),
            top_storey: "storey-001".to_string(),
            walking_line: vec![[10.0, 1.0], [14.2, 1.0]],
            parameters: vec![],
        }),
    );
    let alone = fixture.files();

    let taken = accept(&fixture, &into(&["freeform-002"], "stair-001"));

    assert_eq!(
        placed(&fixture),
        [
            "freeform-001/object.json: block on storey-ground",
            "generic-001/object.json: block on storey-ground",
            "stair-001/freeform-002.json: subblock in stair-001",
            "stair-001/freeform-003.json: subblock in freeform-002",
        ]
    );
    assert_valid(&fixture);
    assert_undo_and_redo(&fixture, &taken, &alone);
    let found = |field: &str| {
        let criterion = Criterion {
            field: field.to_string(),
            operator: "is".to_string(),
            value: json!("stair-001"),
        };
        let snapshot = load_project(fixture.path()).unwrap();
        select_by_criteria(&snapshot, &[criterion], Some("storey-ground")).unwrap()
    };
    assert_eq!(found("host"), ["freeform-002"]);
    assert_eq!(
        found("block"),
        ["freeform-002", "freeform-003", "stair-001"]
    );

    // A stair locked for the AI gives nothing away either.
    let locked = accept(
        &fixture,
        &ProjectChange::ChangeAiAccess {
            entity_ids: vec!["stair-001".to_string()],
            access: AiAccess::Locked,
        },
    );
    let ai = ChangeSource::Ai {
        allowed_once: Default::default(),
    };
    let blocked = apply_change_from(fixture.path(), &out(&["freeform-002"]), &ai).unwrap();
    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    assert_eq!(blocked.locked_for_ai()[0].entity_id(), "stair-001");
    accept(&fixture, locked.undo().unwrap());

    // Out onto the Storey of the stair, and in again.
    accept(&fixture, &out(&["freeform-002"]));
    assert_eq!(
        placed(&fixture)[1..3],
        [
            "freeform-002/freeform-003.json: subblock in freeform-002",
            "freeform-002/object.json: block on storey-ground",
        ]
    );
    accept(&fixture, &into(&["freeform-002"], "stair-001"));

    // Copied together with what is listed beside it, and the original deleted.
    let copied = accept(
        &fixture,
        &ProjectChange::TransformObjects(ObjectTransform {
            entity_ids: vec!["stair-001".to_string(), "freeform-003".to_string()],
            transformation: Transformation::Move { offset: [0.0, 3.0] },
            copies: 1,
        }),
    );
    assert_eq!(
        copied.new_entity_ids(),
        ["stair-002", "freeform-004", "freeform-005"]
    );
    accept(
        &fixture,
        &ProjectChange::DeleteObjects(vec!["stair-001".to_string()]),
    );
    assert_eq!(
        placed(&fixture)[2..],
        [
            "stair-002/freeform-004.json: subblock in stair-002",
            "stair-002/freeform-005.json: subblock in freeform-004",
        ]
    );
    assert_valid(&fixture);
}

#[test]
fn a_component_from_the_middle_of_a_chain_stands_alone_with_what_sits_in_it() {
    let fixture = project();

    accept(&fixture, &out(&["freeform-002"]));

    assert_eq!(
        placed(&fixture),
        [
            "freeform-001/object.json: block on storey-ground",
            "freeform-002/freeform-003.json: subblock in freeform-002",
            "freeform-002/object.json: block on storey-ground",
            "generic-001/object.json: block on storey-ground",
        ]
    );
    assert_valid(&fixture);
}

#[test]
fn several_go_at_once_and_what_sits_in_one_of_them_goes_with_it() {
    let fixture = project();
    let before = fixture.files();
    let selection = ["freeform-003", "generic-001", "freeform-001"];

    let taken = accept(&fixture, &into(&selection, "wall-002"));

    assert_eq!(
        placed(&fixture),
        [
            "wall-002/freeform-001.json: subblock in wall-002",
            "wall-002/freeform-002.json: subblock in freeform-001",
            "wall-002/freeform-003.json: subblock in freeform-002",
            "wall-002/generic-001.json: subblock in wall-002",
        ]
    );
    assert_valid(&fixture);
    assert_undo_and_redo(&fixture, &taken, &before);

    accept(&fixture, &out(&selection));
    assert_eq!(fixture.files(), before);
}

#[test]
fn from_one_host_into_another_it_changes_the_folder_and_in_the_same_nothing() {
    let fixture = project();
    accept(&fixture, &into(&["generic-001"], "wall-002"));

    let same = accept(&fixture, &into(&["generic-001"], "wall-002"));
    assert!(same.changed_records().is_empty(), "{same:?}");

    accept(&fixture, &into(&["generic-001"], "freeform-003"));
    assert!(
        placed(&fixture)
            .contains(&"freeform-001/generic-001.json: subblock in freeform-003".to_string())
    );
    // Another host in the same Block: the file stays where it is.
    let nearer = accept(&fixture, &into(&["generic-001"], "freeform-001"));
    assert_eq!(nearer.changed_records().len(), 1);
    assert_valid(&fixture);
}

#[test]
fn nothing_goes_into_itself_or_into_what_sits_in_it() {
    let fixture = project();

    assert_eq!(
        error_of(
            &fixture,
            &into(&["generic-001", "freeform-001"], "freeform-003")
        ),
        "Die Freiform freeform-001 lässt sich nicht in freeform-003 aufnehmen: freeform-003 sitzt \
         selbst in freeform-001."
    );
    assert_eq!(
        error_of(&fixture, &into(&["freeform-001"], "freeform-001")),
        "Die Freiform freeform-001 lässt sich nicht in sich selbst aufnehmen."
    );
}

#[test]
fn only_a_freeform_or_an_object_goes_into_a_host_of_the_project() {
    let fixture = project();
    let cases = [
        (into(&[], "wall-001"), "no component given"),
        (
            into(&["window-001"], "wall-002"),
            "window-001 is no freeform or genericObject of the project",
        ),
        (
            out(&["wall-001"]),
            "wall-001 is no freeform or genericObject",
        ),
        (
            into(&["freeform-009"], "wall-001"),
            "freeform-009 is no freeform or genericObject",
        ),
        (
            into(&["freeform-001"], "wall-009"),
            "host wall-009 is no 3D Object of the project",
        ),
        (out(&["freeform-001"]), "freeform-001 sits in no component"),
    ];
    for (change, reason) in cases {
        let error = error_of(&fixture, &change);
        assert!(error.starts_with("invalid change: "), "{error}");
        assert!(error.contains(reason), "{error}");
    }
}

fn setting(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

/// Puts `wall-002` on the new Layer `layer-tragwerk`, which is locked.
fn lock_layer_of_wall_002(fixture: &ProjectFixture) {
    accept(
        fixture,
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Create {
            kind: CadAttributeKind::Layer,
            settings: vec![
                setting("name", ParameterValue::Text("Tragwerk".to_string())),
                setting("visible", ParameterValue::Switch(true)),
            ],
        }]),
    );
    let snapshot = load_project(fixture.path()).unwrap();
    let layer = snapshot
        .cad_attributes()
        .iter()
        .find(|layer| layer.name() == "Tragwerk")
        .unwrap()
        .id()
        .to_string();
    accept(
        fixture,
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["wall-002".to_string()],
            settings: vec![setting("layerRef", ParameterValue::Text(layer.clone()))],
        },
    );
    accept(
        fixture,
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Change {
            id: layer,
            settings: vec![setting("locked", ParameterValue::Switch(true))],
        }]),
    );
}

#[test]
fn a_host_on_a_locked_layer_takes_nothing_in_though_its_record_stays() {
    let fixture = project();
    lock_layer_of_wall_002(&fixture);
    let before = fixture.files();

    let outcome = apply_change(fixture.path(), &into(&["freeform-001"], "wall-002")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let errors = outcome
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| (error.project_entity_id(), error.message()))
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        [(
            Some("wall-002"),
            "Die Wand wall-002 liegt auf dem gesperrten Layer „Tragwerk“"
        )]
    );
    assert_eq!(fixture.files(), before);
}

#[test]
fn a_host_locked_for_the_ai_stops_only_the_ai_until_the_user_allows_it_once() {
    let fixture = project();
    accept(
        &fixture,
        &ProjectChange::ChangeAiAccess {
            entity_ids: vec!["wall-002".to_string()],
            access: AiAccess::Locked,
        },
    );
    let change = into(&["generic-001"], "wall-002");
    let ai = |allowed_once: &[&str]| ChangeSource::Ai {
        allowed_once: allowed_once.iter().map(|id| id.to_string()).collect(),
    };

    let blocked = apply_change_from(fixture.path(), &change, &ai(&[])).unwrap();

    assert_eq!(blocked.status(), ChangeStatus::Blocked);
    let locked = blocked
        .locked_for_ai()
        .iter()
        .map(|locked| (locked.entity_id(), locked.lock()))
        .collect::<Vec<_>>();
    assert_eq!(locked, [("wall-002", AiLock::AiAccess)]);

    let allowed = apply_change_from(fixture.path(), &change, &ai(&["wall-002"])).unwrap();
    assert_eq!(allowed.status(), ChangeStatus::Accepted);
    accept(&fixture, allowed.undo().unwrap());
    accept(&fixture, &change);
}

/// Taken out or put into another wall, a component leaves its host with less in it, though the
/// record of the host stays; one that goes along with its host leaves none.
#[test]
fn a_host_locked_for_the_ai_gives_nothing_away_until_the_user_allows_it_once() {
    let ai = |allowed_once: &[&str]| ChangeSource::Ai {
        allowed_once: allowed_once.iter().map(|id| id.to_string()).collect(),
    };
    let locked_of = |outcome: &ChangeOutcome| {
        outcome
            .locked_for_ai()
            .iter()
            .map(|locked| (locked.entity_id().to_string(), locked.lock()))
            .collect::<Vec<_>>()
    };
    for change in [out(&["generic-001"]), into(&["generic-001"], "wall-001")] {
        let fixture = project();
        accept(&fixture, &into(&["generic-001"], "wall-002"));
        accept(
            &fixture,
            &ProjectChange::ChangeAiAccess {
                entity_ids: vec!["wall-002".to_string()],
                access: AiAccess::Locked,
            },
        );
        let before = fixture.files();

        let blocked = apply_change_from(fixture.path(), &change, &ai(&[])).unwrap();

        assert_eq!(blocked.status(), ChangeStatus::Blocked);
        assert_eq!(
            locked_of(&blocked),
            [("wall-002".to_string(), AiLock::AiAccess)]
        );
        let errors = blocked
            .report()
            .diagnostics_of(ValidationSeverity::Error)
            .map(|error| (error.project_entity_id(), error.message()))
            .collect::<Vec<_>>();
        assert_eq!(
            errors,
            [(
                Some("wall-002"),
                "Die Wand wall-002 ist für die KI gesperrt"
            )]
        );
        assert_eq!(fixture.files(), before);

        let allowed = apply_change_from(fixture.path(), &change, &ai(&["wall-002"])).unwrap();
        assert_eq!(allowed.status(), ChangeStatus::Accepted);
        accept(&fixture, allowed.undo().unwrap());
        accept(&fixture, &change);
    }

    // A locked Layer locks the host for the AI too; the user still takes out of it.
    let fixture = project();
    accept(&fixture, &into(&["generic-001"], "wall-002"));
    lock_layer_of_wall_002(&fixture);
    let change = out(&["generic-001"]);
    let blocked = apply_change_from(fixture.path(), &change, &ai(&[])).unwrap();
    assert_eq!(
        locked_of(&blocked),
        [("wall-002".to_string(), AiLock::Layer)]
    );
    accept(&fixture, &change);

    // freeform-003 stays in freeform-002, which only its host freeform-001 loses.
    let fixture = project();
    accept(
        &fixture,
        &ProjectChange::ChangeAiAccess {
            entity_ids: vec!["freeform-001".to_string()],
            access: AiAccess::Locked,
        },
    );
    let both = out(&["freeform-002", "freeform-003"]);
    let blocked = apply_change_from(fixture.path(), &both, &ai(&[])).unwrap();
    assert_eq!(
        locked_of(&blocked),
        [("freeform-001".to_string(), AiLock::AiAccess)]
    );
}

#[test]
fn a_block_with_a_host_is_an_error_that_both_actions_mend() {
    for (change, expected) in [
        (
            out(&["generic-001"]),
            "generic-001/object.json: block on storey-ground",
        ),
        (
            into(&["generic-001"], "wall-002"),
            "wall-002/generic-001.json: subblock in wall-002",
        ),
    ] {
        let fixture = project();
        let mut block = json_of(&fixture, "objects/generic-001/object.json");
        block["references"]["hostRef"] = json!("wall-001");
        fixture.write("objects/generic-001/object.json", block.to_string());

        let report = validate_project_path(fixture.path()).unwrap();
        let errors = report
            .diagnostics_of(ValidationSeverity::Error)
            .map(|error| (error.project_entity_id(), error.code(), error.message()))
            .collect::<Vec<_>>();
        assert_eq!(
            errors,
            [(
                Some("generic-001"),
                Some("blockWithHost"),
                "block object generic-001 must not declare references.hostRef: what sits in \
                 wall-001 is a subblock"
            )]
        );

        accept(&fixture, &change);
        assert!(placed(&fixture).contains(&expected.to_string()));
        assert_valid(&fixture);
    }
}

#[test]
fn without_a_topmost_block_there_is_no_storey_to_stand_on() {
    let fixture = project();
    fixture.write(
        "objects/wall-009/freeform-009.json",
        record(
            "freeform-009",
            "freeform",
            Some("wall-009"),
            &json!({ "size": [1.0, 1.0, 1.0] }),
        )
        .to_string(),
    );

    assert_eq!(
        error_of(&fixture, &out(&["freeform-009"])),
        "Die Freiform freeform-009 lässt sich nicht herauslösen: Der oberste Block fehlt, und mit \
         ihm das Geschoss. In ein anderes Bauteil aufnehmen geht trotzdem."
    );
    assert!(matches!(
        apply_change(fixture.path(), &out(&["freeform-009"])),
        Err(ProjectKernelError::Refused { .. })
    ));
    // Into another host it goes, which mends the project.
    accept(&fixture, &into(&["freeform-009"], "wall-002"));
    assert_valid(&fixture);
}

#[test]
fn the_working_changes_say_where_it_went() {
    let fixture = project();
    let before = load_project(fixture.path()).unwrap();

    accept(&fixture, &into(&["freeform-001"], "wall-002"));

    let after = load_project(fixture.path()).unwrap();
    let summary = summarize_project_change(&before, &after);
    let entries = summary
        .entries()
        .iter()
        .map(|entry| {
            let paths = entry
                .parameter_changes()
                .iter()
                .map(|change| change.path())
                .collect::<Vec<_>>();
            (entry.summary(), paths)
        })
        .collect::<Vec<_>>();
    assert_eq!(
        entries,
        [
            (
                "Updated 3D Object freeform-001 hosted by wall-002",
                vec![
                    "role",
                    "references.baseStorey",
                    "references.hostRef",
                    "placement.coordinateFrame"
                ]
            ),
            (
                "Updated 3D Object freeform-002 hosted by freeform-001",
                vec![]
            ),
            (
                "Updated 3D Object freeform-003 hosted by freeform-002",
                vec![]
            ),
        ]
    );
}

/// The folder of `target` once `incoming` is merged into it, with every entry taken.
fn merged(
    common: &ProjectFixture,
    target: ProjectFixture,
    incoming: &ProjectFixture,
) -> ProjectFixture {
    let [common, ours, theirs] =
        [common, &target, incoming].map(|fixture| load_project(fixture.path()).unwrap());
    let info = MergeInfo {
        source: "entwurf".to_string(),
        target: "main".to_string(),
        source_commit: "1".repeat(40),
        target_commit: "2".repeat(40),
        base_commit: "3".repeat(40),
    };
    let mut session = MergeSession::start(common, ours, theirs, info).unwrap();
    session.keep_all();
    session.take_all_without_conflict();
    let outcome = session.finish("2026-11-19T10:12:00Z", "k3f9").unwrap();
    write_merge_outcome(target.path(), &outcome).unwrap();
    target
}

#[test]
fn a_merge_gives_the_file_the_name_its_new_role_asks_for() {
    // One branch takes the Freiform in or out, the other changes its size and puts one into it.
    let edited = |start: &dyn Fn() -> ProjectFixture, folder: &str, file: &str| {
        let fixture = start();
        let path = format!("objects/{folder}/{file}.json");
        let mut json = json_of(&fixture, &path);
        json["parameters"]["size"] = json!([1.0, 1.0, 1.0]);
        fixture.write(&path, json.to_string());
        fixture.write(
            &format!("objects/{folder}/freeform-009.json"),
            record(
                "freeform-009",
                "freeform",
                Some("freeform-001"),
                &json!({ "size": [0.1, 0.1, 0.1] }),
            )
            .to_string(),
        );
        assert_valid(&fixture);
        fixture
    };
    let taken = || {
        let fixture = project();
        accept(&fixture, &into(&["freeform-001"], "wall-002"));
        fixture
    };
    type Start<'a> = &'a dyn Fn() -> ProjectFixture;
    let cases: [(Start, &str, &str, ProjectChange, &str, &str); 2] = [
        (
            &project,
            "freeform-001",
            "object",
            into(&["freeform-001"], "wall-002"),
            "wall-002/freeform-001.json: subblock in wall-002",
            "wall-002",
        ),
        (
            &taken,
            "wall-002",
            "freeform-001",
            out(&["freeform-001"]),
            "freeform-001/object.json: block on storey-ground",
            "freeform-001",
        ),
    ];
    for (start, folder, file, change, expected, block) in cases {
        let moved = || {
            let fixture = start();
            accept(&fixture, &change);
            fixture
        };
        for into_moved in [true, false] {
            let edits = edited(start, folder, file);
            let result = if into_moved {
                merged(&start(), moved(), &edits)
            } else {
                merged(&start(), edits, &moved())
            };
            let places = placed(&result);
            assert!(places.contains(&expected.to_string()), "{places:?}");
            for id in ["freeform-002", "freeform-009"] {
                let nested = format!("{block}/{id}.json: subblock in freeform-001");
                assert!(places.contains(&nested), "{places:?}");
            }
            let path = expected.split(':').next().unwrap();
            assert_eq!(
                json_of(&result, &format!("objects/{path}"))["parameters"]["size"],
                json!([1.0, 1.0, 1.0])
            );
            assert_valid(&result);
        }
    }
}

#[test]
fn a_take_over_gives_the_file_the_name_its_new_role_asks_for() {
    // „Aus Branch übernehmen“ of the Freiform one branch took in or out, into the other and
    // back (#645).
    let block = project;
    let subblock = || {
        let fixture = project();
        accept(&fixture, &into(&["freeform-001"], "wall-002"));
        fixture
    };
    let as_block = [
        "freeform-001/freeform-002.json: subblock in freeform-001",
        "freeform-001/freeform-003.json: subblock in freeform-002",
        "freeform-001/object.json: block on storey-ground",
    ];
    let as_subblock = [
        "wall-002/freeform-001.json: subblock in wall-002",
        "wall-002/freeform-002.json: subblock in freeform-001",
        "wall-002/freeform-003.json: subblock in freeform-002",
    ];
    for (current, other, expected) in [
        (block(), subblock(), as_subblock),
        (subblock(), block(), as_block),
    ] {
        let state = |fixture: &ProjectFixture| load_project(fixture.path()).unwrap();
        accept(
            &current,
            &ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
                other: state(&other),
                common: state(&current),
                entity_ids: vec!["freeform-001".to_string()],
                info: MergeInfo {
                    source: "entwurf".to_string(),
                    target: "variante".to_string(),
                    source_commit: "1".repeat(40),
                    target_commit: "2".repeat(40),
                    base_commit: "3".repeat(40),
                },
                time: "2026-11-19T10:12:00Z".to_string(),
                short_id: "k3f9".to_string(),
                creation_times: None,
            })),
        );
        let places: Vec<String> = placed(&current)
            .into_iter()
            .filter(|place| place.contains("/freeform-") || place.starts_with("freeform-"))
            .collect();
        assert_eq!(places, expected);
        assert_valid(&current);
    }
}
