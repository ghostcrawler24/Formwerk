//! The View Overrides (#591) at Seam A (ADR 0001): `views/<view-id>/overrides/<id>.json` draws
//! one component otherwise in one View. It never says anything about the geometry: another type
//! and any other field are an error in the project and refused when set. It goes with its
//! component, by „Löschen“, in a merge and with „Aus Branch übernehmen“.

use std::path::{Path, PathBuf};

use project_kernel::{
    Appearance, ChangeOperation, ChangeOutcome, ChangeStatus, MergeFix, MergeInfo, MergePart,
    MergeResultOperation, MergeSession, NewWall, ParameterSetting, ParameterValue, ProjectChange,
    ProjectKernelError, ProjectSnapshot, StoreyEntry, TakeOver, ValidationSeverity,
    ViewOverrideReset, ViewOverrideSetting, WallConnections, apply_change, cad_attribute_usages,
    create_project, load_project, summarize_project_change, validate_project,
    view_override_appearances, view_override_parameter_list, view_override_record_path,
    view_override_values, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const NONE: [&str; 0] = [];
const VIEW: &str = "view-001";
const OVERRIDE: &str = "views/view-001/overrides/override-001.json";

#[test]
fn the_fixture_with_a_colour_is_valid_and_draws_the_wall_in_it() {
    let project = load_fixture("valid-view-documentation");

    assert_eq!(diagnostics(&project), NONE);
    assert_eq!(
        view_override_appearances(&project),
        [(
            "wall-001",
            &Appearance {
                color: Some("#cc0000".to_string()),
                ..Appearance::default()
            }
        )]
    );
}

#[test]
fn another_type_and_a_field_of_the_geometry_are_errors_that_say_why() {
    assert_eq!(
        diagnostics(&load_fixture("invalid-view-overrides")),
        [
            "error views/view-001/overrides/override-001.json: View Override override-001 has the \
             overrideType geometric: it must be graphical, because a View Override changes only \
             how a component is drawn, never its geometry",
            "error views/view-001/overrides/override-002.json: View Override override-002 offset \
             is no field of a View Override, which changes only how a component is drawn, never \
             its geometry",
        ]
    );
}

#[test]
fn the_parameter_list_has_the_five_fields_of_the_drawing() {
    let keys: Vec<String> = view_override_parameter_list()
        .into_iter()
        .map(|definition| {
            assert!(definition.optional, "{}", definition.key);
            definition.key
        })
        .collect();

    assert_eq!(keys, ["visibility", "pen", "color", "fill", "lineTypeRef"]);
    assert_eq!(
        view_override_record_path("lineTypeRef").as_deref(),
        Some("parameters.lineTypeRef")
    );
}

#[test]
fn setting_changing_and_removing_are_one_undo_step_each() {
    let fixture = project();
    let empty = files(&fixture);

    let created = set(&fixture, &["wall-001"], vec![text("color", "#cc0000")]);
    assert_eq!(created.status(), ChangeStatus::Accepted);
    assert_eq!(created.new_entity_ids(), ["override-001"]);
    assert_eq!(
        json_of(&fixture, OVERRIDE),
        json!({
            "id": "override-001",
            "recordSchemaVersion": 1,
            "type": "viewOverride",
            "overrideType": "graphical",
            "references": { "viewRef": VIEW, "targetObjectRef": "wall-001" },
            "parameters": { "color": "#cc0000" },
        })
    );
    let with_color = files(&fixture);
    let uses = |project: &ProjectSnapshot| {
        let usages = cad_attribute_usages(project);
        usages.get("line-type-002").copied().unwrap_or_default()
    };
    // „Gestrichelt“ is that of the supplied Umbau-Filters for a demolition (#587).
    let by_filters = uses(&load(&fixture));

    let changed = set(
        &fixture,
        &["wall-001"],
        vec![
            number("pen", 7.0),
            text("fill", "#ffeeee"),
            text("lineTypeRef", "line-type-002"),
            text("visibility", "visible"),
        ],
    );
    assert_eq!(changed.new_entity_ids(), NONE, "the one it has changes");
    assert_eq!(
        json_of(&fixture, OVERRIDE)["parameters"],
        json!({
            "color": "#cc0000",
            "visibility": "visible",
            "pen": 7,
            "fill": "#ffeeee",
            "lineTypeRef": "line-type-002",
        })
    );
    let project = load(&fixture);
    assert_eq!(
        view_override_values(&project, &project.view_overrides()[0]),
        [
            text("visibility", "visible"),
            number("pen", 7.0),
            text("color", "#cc0000"),
            text("fill", "#ffeeee"),
            text("lineTypeRef", "line-type-002"),
        ]
    );
    assert_eq!(
        uses(&project),
        by_filters + 1,
        "the override uses the Line Type"
    );
    let with_all = files(&fixture);

    let removed = reset(&fixture, &["wall-001"]).unwrap();
    assert_eq!(removed.status(), ChangeStatus::Accepted);
    assert_eq!(files(&fixture), empty);

    for (outcome, before) in [
        (&removed, &with_all),
        (&changed, &with_color),
        (&created, &empty),
    ] {
        apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
        assert_eq!(&files(&fixture), before);
    }

    let next = set(&fixture, &["wall-001"], vec![number("pen", 3.0)]);
    assert_eq!(next.new_entity_ids(), ["override-002"], "no ID comes back");
}

#[test]
fn without_its_last_field_the_override_goes_and_nothing_to_remove_writes_nothing() {
    let fixture = project();
    let empty = files(&fixture);

    let outcome = set(&fixture, &["wall-001"], vec![without("color")]);
    assert!(outcome.changed_records().is_empty());

    set(
        &fixture,
        &["wall-001"],
        vec![text("color", "#cc0000"), number("pen", 7.0)],
    );
    set(&fixture, &["wall-001"], vec![without("color")]);
    assert_eq!(
        json_of(&fixture, OVERRIDE)["parameters"],
        json!({ "pen": 7 })
    );

    set(&fixture, &["wall-001"], vec![without("pen")]);
    assert_eq!(files(&fixture), empty);
}

#[test]
fn several_components_change_in_one_step_and_keep_their_other_fields() {
    let fixture = project();
    set(&fixture, &["wall-001"], vec![number("pen", 7.0)]);

    let outcome = set(
        &fixture,
        &["wall-001", "wall-002", "wall-001"],
        vec![text("color", "#cc0000")],
    );

    assert_eq!(outcome.new_entity_ids(), ["override-002"]);
    let project = load(&fixture);
    let looks: Vec<(&str, Option<u32>, Option<&str>)> = view_override_appearances(&project)
        .into_iter()
        .map(|(id, look)| (id, look.pen, look.color.as_deref()))
        .collect();
    assert_eq!(
        looks,
        [
            ("wall-001", Some(7), Some("#cc0000")),
            ("wall-002", None, Some("#cc0000")),
        ]
    );
}

#[test]
fn what_is_not_about_the_drawing_is_refused_with_the_reason_and_writes_nothing() {
    let fixture = project();
    let before = fixture.files();

    for (view, ids, setting, reason) in [
        (
            VIEW,
            &["wall-001"][..],
            number("offset", 0.5),
            "offset is no field of a View Override, which changes only how a component is drawn, \
             never its geometry",
        ),
        (
            VIEW,
            &["wall-001"],
            text("overrideType", "geometric"),
            "overrideType is no field of a View Override, which changes only how a component is \
             drawn, never its geometry",
        ),
        (
            "view-009",
            &["wall-001"],
            number("pen", 7.0),
            "view-009 is no View",
        ),
        (
            VIEW,
            &["wall-009"],
            number("pen", 7.0),
            "wall-009 is no 3D Object of the project",
        ),
        (
            VIEW,
            &["wall-003"],
            number("pen", 7.0),
            "wall-003 is not on Storey storey-ground, which View view-001 shows",
        ),
        (
            VIEW,
            &[],
            number("pen", 7.0),
            "a View Override needs at least one component",
        ),
    ] {
        let error =
            apply_change(fixture.path(), &setting_in(view, ids, vec![setting])).expect_err(reason);
        assert_eq!(reason_of(error), reason);
    }

    // A value a drawing cannot have is blocked by the validation.
    for setting in [
        number("pen", 300.0),
        text("color", "rot"),
        text("lineTypeRef", "line-type-099"),
    ] {
        let outcome = set(&fixture, &["wall-001"], vec![setting]);
        assert_eq!(outcome.status(), ChangeStatus::Blocked);
    }
    assert_eq!(fixture.files(), before);
}

#[test]
fn deleting_the_wall_takes_its_override_and_that_of_its_window_in_the_same_step() {
    let fixture = project();
    write_window(&fixture);
    set(
        &fixture,
        &["wall-001", "window-001", "wall-002"],
        vec![text("color", "#cc0000")],
    );
    let before = files(&fixture);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::DeleteObjects(vec!["wall-001".to_string()]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(override_targets(&load(&fixture)), ["wall-002"]);
    assert_eq!(diagnostics(&load(&fixture)), NONE);

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn an_override_that_draws_nothing_and_a_second_one_are_warnings_and_can_be_cleaned_up() {
    let fixture = project();
    write_override(&fixture, "override-001", "wall-009", json!({ "pen": 7 }));
    write_override(&fixture, "override-002", "wall-003", json!({ "pen": 7 }));
    write_override(
        &fixture,
        "override-003",
        "wall-001",
        json!({ "color": "#cc0000", "fill": "#ffeeee" }),
    );
    write_override(&fixture, "override-004", "wall-001", json!({ "pen": 3 }));

    let project = load(&fixture);
    assert_eq!(
        diagnostics(&project),
        [
            "warning views/view-001/overrides/override-002.json: View Override override-002 \
             changes nothing: wall-003 is on Storey storey-001, but View view-001 shows Storey \
             storey-ground",
            "warning views/view-001/overrides/override-004.json: View Override override-004 is \
             the second one of wall-001 in View view-001 beside override-003; where both say \
             something, it counts",
            "warning views/view-001/overrides/override-001.json: view override override-001 is \
             orphaned: related 3D Object wall-009 is missing",
        ]
    );
    let drawn: Vec<&str> = view_override_appearances(&project)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    assert_eq!(drawn, ["wall-001", "wall-001"]);

    // The next setting makes the two one, drawn as before: the later pen brings its colour.
    set(&fixture, &["wall-001"], vec![text("visibility", "visible")]);
    assert_eq!(
        json_of(&fixture, "views/view-001/overrides/override-003.json")["parameters"],
        json!({ "fill": "#ffeeee", "pen": 3, "visibility": "visible" })
    );
    // One goes by the ID of its missing component, one by its own.
    reset(&fixture, &["wall-009", "override-002"]).unwrap();
    assert_eq!(override_targets(&load(&fixture)), ["wall-001"]);
    assert_eq!(diagnostics(&load(&fixture)), NONE);

    assert_eq!(
        reason_of(reset(&fixture, &["wall-009"]).unwrap_err()),
        "wall-009 is neither a component nor a View Override of View view-001"
    );
    let nothing = reset(&fixture, &["wall-002"]).unwrap();
    assert!(nothing.changed_records().is_empty());
}

#[test]
fn a_view_reference_to_another_view_than_its_folder_is_an_error() {
    let fixture = project();
    let mut record = override_json("override-001", "wall-001", json!({ "pen": 7 }));
    record["references"]["viewRef"] = json!("view-002");
    fixture.write(OVERRIDE, record.to_string());

    assert_eq!(
        diagnostics(&load(&fixture)),
        [
            "error views/view-001/overrides/override-001.json: View Override override-001 names \
             View view-002 in viewRef, but belongs to View view-001"
        ]
    );
}

#[test]
fn the_change_summary_names_the_component_of_an_override() {
    let fixture = project();
    set(&fixture, &["wall-001"], vec![number("pen", 7.0)]);
    let before = load(&fixture);
    set(&fixture, &["wall-001"], vec![number("pen", 3.0)]);

    let summary = summarize_project_change(&before, &load(&fixture));

    let [entry] = summary.entries() else {
        panic!("one entry: {summary:?}");
    };
    assert_eq!(entry.operation(), ChangeOperation::Updated);
    assert_eq!(entry.record_name(), Some("wall-001"));
    assert_eq!(entry.parameter_changes()[0].path(), "parameters.pen");
}

#[test]
fn a_merge_takes_an_override_per_field() {
    let base = project();
    set(
        &base,
        &["wall-001"],
        vec![number("pen", 7.0), text("fill", "#ffeeee")],
    );
    let target = copy(&base);
    set(&target, &["wall-001"], vec![number("pen", 3.0)]);
    let incoming = copy(&base);
    set(&incoming, &["wall-001"], vec![text("fill", "#eeffee")]);

    let session = merged([&base, &target, &incoming]);

    assert_eq!(
        session.part("override-001"),
        Some(MergePart::ViewOverride {
            entity_id: "wall-001".to_string()
        })
    );
    let outcome = session.finish("2026-12-30T10:00:00Z", "k3f9").unwrap();
    let record = outcome
        .records()
        .iter()
        .find(|record| record.path() == Path::new(OVERRIDE))
        .and_then(|record| record.after())
        .expect("the merge writes the override");
    let record: Value = serde_json::from_str(record).unwrap();
    assert_eq!(record["parameters"], json!({ "pen": 3, "fill": "#eeffee" }));
}

#[test]
fn a_component_the_merge_deletes_takes_the_override_of_the_other_branch_along() {
    let delete = ProjectChange::DeleteObjects(vec!["wall-001".to_string()]);
    let base = project();
    let deleted = copy(&base);
    apply_change(deleted.path(), &delete).unwrap();
    let overridden = copy(&base);
    set(&overridden, &["wall-001"], vec![number("pen", 7.0)]);

    // The override of the target goes, the one of the incoming branch does not come.
    for (target, incoming) in [(&overridden, &deleted), (&deleted, &overridden)] {
        let session = merged([&base, target, incoming]);
        let state = session.state();
        let result = state.result().expect("no contradiction");

        assert_eq!(result.report().diagnostics().len(), 0);
        assert!(
            result
                .entries()
                .iter()
                .all(|entry| entry.operation() == MergeResultOperation::Deleted)
        );
        let outcome = session.finish("2026-12-30T10:00:00Z", "k3f9").unwrap();
        let merged = copy(target);
        write_merge_outcome(merged.path(), &outcome).unwrap();
        let after = load(&merged);
        assert!(after.view_overrides().is_empty());
        assert!(after.first_object("wall-001").is_none());
    }
}

#[test]
fn a_window_a_merge_leaves_out_takes_its_override_along() {
    let base = project();
    let target = copy(&base);
    // The wall ends before the window the other branch puts into it.
    let wall = json_of(&target, "objects/wall-001/object.json");
    let mut shorter = wall.clone();
    shorter["placement"]["axis"][1][0] = json!(1.0);
    target.write("objects/wall-001/object.json", shorter.to_string());
    let incoming = copy(&base);
    write_window(&incoming);
    set(&incoming, &["window-001"], vec![number("pen", 7.0)]);

    let mut session = merged([&base, &target, &incoming]);
    session.fix("window-001", MergeFix::Omit).unwrap();

    let state = session.state();
    let result = state.result().unwrap();
    assert!(result.report().is_success());
    let outcome = session.finish("2026-12-30T10:00:00Z", "k3f9").unwrap();
    write_merge_outcome(target.path(), &outcome).unwrap();
    let after = load(&target);
    assert!(after.view_overrides().is_empty());
}

#[test]
fn a_take_over_takes_the_override_of_a_window_the_other_branch_deleted_along() {
    let common = project();
    write_window(&common);
    let current = copy(&common);
    set(&current, &["window-001"], vec![number("pen", 7.0)]);
    let other = copy(&common);
    apply_change(
        other.path(),
        &ProjectChange::DeleteObjects(vec!["window-001".to_string()]),
    )
    .unwrap();

    let outcome = apply_change(
        current.path(),
        &ProjectChange::TakeOverFromBranch(Box::new(TakeOver {
            other: load(&other),
            common: load(&common),
            entity_ids: vec!["wall-001".to_string()],
            info: info(),
            time: "2026-12-30T10:00:00Z".to_string(),
            short_id: "k3f9".to_string(),
            creation_times: None,
        })),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let after = load(&current);
    assert!(after.first_object("window-001").is_none());
    assert!(after.view_overrides().is_empty());
}

/// A new project with the walls `wall-001` and `wall-002` on `storey-ground`, whose floor plan
/// View is `view-001`, and `wall-003` on `storey-001`.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    let ground = load(&fixture).storeys()[0].clone();
    let storeys = vec![
        StoreyEntry {
            id: Some(ground.id().to_string()),
            name: ground.name().to_string(),
            elevation: 0.0,
            height: 3.0,
        },
        StoreyEntry {
            id: None,
            name: "Obergeschoss".to_string(),
            elevation: 3.0,
            height: 3.0,
        },
    ];
    apply_change(fixture.path(), &ProjectChange::ChangeStoreys(storeys)).unwrap();
    for (storey, y) in [
        ("storey-ground", 0.0),
        ("storey-ground", 3.0),
        ("storey-001", 0.0),
    ] {
        let outcome = apply_change(
            fixture.path(),
            &ProjectChange::CreateWall(NewWall {
                base_storey: storey.to_string(),
                start: [0.0, y],
                end: [4.0, y],
                parameters: vec![number("height", 2.8), number("thickness", 0.24)],
                connections: WallConnections::default(),
            }),
        )
        .unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
    }
    fixture
}

/// The window `window-001` in the middle of `wall-001`, written by hand.
fn write_window(fixture: &ProjectFixture) {
    let layer = json_of(fixture, "objects/wall-001/object.json")["layerRef"].clone();
    fixture.write(
        "objects/wall-001/window-001.json",
        json!({
            "id": "window-001",
            "recordSchemaVersion": 1,
            "type": "window",
            "role": "subblock",
            "layerRef": layer,
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": {
                "opening": { "centerDistanceAlongHost": 2, "width": 1, "height": 1 },
                "sillHeight": 1,
            },
        })
        .to_string(),
    );
}

fn override_json(id: &str, entity_id: &str, parameters: Value) -> Value {
    json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "viewOverride",
        "overrideType": "graphical",
        "references": { "viewRef": VIEW, "targetObjectRef": entity_id },
        "parameters": parameters,
    })
}

fn write_override(fixture: &ProjectFixture, id: &str, entity_id: &str, parameters: Value) {
    fixture.write(
        &format!("views/{VIEW}/overrides/{id}.json"),
        override_json(id, entity_id, parameters).to_string(),
    );
}

fn setting_in(view: &str, ids: &[&str], settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::SetViewOverride(ViewOverrideSetting {
        view_id: view.to_string(),
        entity_ids: ids.iter().map(|id| id.to_string()).collect(),
        settings,
    })
}

fn set(fixture: &ProjectFixture, ids: &[&str], settings: Vec<ParameterSetting>) -> ChangeOutcome {
    apply_change(fixture.path(), &setting_in(VIEW, ids, settings)).unwrap()
}

fn reset(fixture: &ProjectFixture, ids: &[&str]) -> Result<ChangeOutcome, ProjectKernelError> {
    apply_change(
        fixture.path(),
        &ProjectChange::ResetViewOverrides(ViewOverrideReset {
            view_id: VIEW.to_string(),
            ids: ids.iter().map(|id| id.to_string()).collect(),
        }),
    )
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Number(value)),
    }
}

fn without(key: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: None,
    }
}

fn reason_of(error: ProjectKernelError) -> String {
    match error {
        ProjectKernelError::InvalidChange { reason } => reason,
        other => panic!("an invalid change, not {other:?}"),
    }
}

/// The merge of `[base, target, incoming]` with everything kept and taken.
fn merged(states: [&ProjectFixture; 3]) -> MergeSession {
    let [base, target, incoming] = states.map(load);
    let mut session = MergeSession::start(base, target, incoming, info()).unwrap();
    session.keep_all();
    session.take_all_without_conflict();
    session
}

fn info() -> MergeInfo {
    MergeInfo {
        target: "main".to_string(),
        source: "variante".to_string(),
        base_commit: "b".repeat(40),
        target_commit: "t".repeat(40),
        source_commit: "s".repeat(40),
    }
}

/// The components the overrides of `project` name, by path.
fn override_targets(project: &ProjectSnapshot) -> Vec<&str> {
    project
        .view_overrides_of(VIEW)
        .filter_map(|view_override| view_override.related_object_reference())
        .collect()
}

fn load(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).unwrap()
}

fn load_fixture(name: &str) -> ProjectSnapshot {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    load_project(path).unwrap()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    let text = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    serde_json::from_str(&text).unwrap()
}

/// Severity, path and message of every diagnostic.
fn diagnostics(project: &ProjectSnapshot) -> Vec<String> {
    validate_project(project)
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let severity = match diagnostic.severity() {
                ValidationSeverity::Error => "error",
                ValidationSeverity::Warning => "warning",
            };
            let path = diagnostic.path().map_or(String::new(), |path| {
                path.to_string_lossy().replace('\\', "/")
            });
            format!("{severity} {path}: {}", diagnostic.message())
        })
        .collect()
}

/// Every file but `id-counters.json`, whose counters Rückgängig keeps (ADR 0005).
fn files(fixture: &ProjectFixture) -> Vec<(String, String)> {
    fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect()
}

/// A copy of the project in `fixture`.
fn copy(fixture: &ProjectFixture) -> ProjectFixture {
    let copy = ProjectFixture::empty_folder("Kopie");
    for (path, text) in fixture.files() {
        copy.write(&path, text);
    }
    copy
}
