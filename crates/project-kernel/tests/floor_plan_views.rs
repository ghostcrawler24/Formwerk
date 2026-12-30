//! The floor plan View of each Storey (#577) at Seam A: `views/view-001/view.json` with
//! `viewType` `floorPlan`, a name and `storeyRef`. A new project brings it along, „Geschosse
//! ändern“ keeps it with its Storey, validation reports what does not fit together, and no
//! merge leaves a View without its Storey or a Storey without its View unnoticed. The old
//! format (`viewType` `plan`) and projects without floor plan Views stay valid.

use std::collections::BTreeMap;
use std::path::Path;

use project_kernel::{
    ChangeSource, ChangeStatus, IdRandom, IdScheme, MergeAnswer, MergeError, MergeInfo,
    MergeSession, ProjectChange, StoreyEntry, ValidationReport, ValidationSeverity, apply_change,
    apply_change_with_scheme, create_project, load_project, validate_project, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `views/view-001/view.json` of every new project.
const GROUND_VIEW: &str = r#"{
  "id": "view-001",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Erdgeschoss",
  "storeyRef": "storey-ground"
}
"#;

const ANNOTATION: &str = "views/view-002/annotations/annotation-001.json";
const OVERRIDE: &str = "views/view-002/overrides/override-001.json";

#[test]
fn a_new_project_has_the_floor_plan_view_of_its_storey() {
    let fixture = new_project();

    assert_eq!(
        text(&fixture, "views/view-001/view.json").as_deref(),
        Some(GROUND_VIEW)
    );
    assert_eq!(counter(&fixture, "view"), json!(1));
    let project = load_project(fixture.path()).unwrap();
    let view = project.floor_plan_view("storey-ground").unwrap();
    assert_eq!(
        (view.id(), view.view_type(), view.name()),
        ("view-001", "floorPlan", Some("Erdgeschoss"))
    );
    assert_eq!(view.storey_reference(), Some("storey-ground"));
    assert_eq!(diagnostics(&validate_project(&project)), NONE);
}

#[test]
fn a_new_storey_gets_its_view_in_the_same_change_and_undo_takes_both_back() {
    let fixture = new_project();
    let before = files(&fixture);

    let outcome = apply_change(fixture.path(), &with_upper_storey(None)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        outcome.new_entity_ids(),
        ["storey-001"],
        "the Storeys alone"
    );
    assert_eq!(
        json_of(&fixture, "views/view-002/view.json"),
        json!({
            "id": "view-002",
            "recordSchemaVersion": 1,
            "type": "view",
            "viewType": "floorPlan",
            "name": "Obergeschoss",
            "storeyRef": "storey-001",
        })
    );
    let after = files(&fixture);

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
    assert!(!fixture.path().join("views/view-002").exists());

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();
    assert_eq!(files(&fixture), after);
}

#[test]
fn a_deleted_storey_takes_its_view_with_annotations_and_overrides_along() {
    let fixture = two_storeys();
    write_annotation(&fixture);
    fixture.write(
        OVERRIDE,
        r#"{"id":"override-001","recordSchemaVersion":1,"type":"viewOverride","overrideType":"graphical","references":{"viewRef":"view-002"}}"#,
    );
    let before = files(&fixture);

    let outcome = apply_change(fixture.path(), &only_ground()).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(!fixture.path().join("views/view-002").exists());
    assert_eq!(
        text(&fixture, "views/view-001/view.json").as_deref(),
        Some(GROUND_VIEW)
    );
    assert_eq!(
        (
            counter(&fixture, "annotation"),
            counter(&fixture, "override")
        ),
        (json!(1), json!(1)),
        "their IDs never come back"
    );

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);

    apply_change(fixture.path(), outcome.redo().unwrap()).unwrap();
    apply_change(fixture.path(), &with_upper_storey(None)).unwrap();
    assert!(fixture.path().join("views/view-003/view.json").is_file());
}

#[test]
fn a_renamed_storey_renames_its_view_which_keeps_its_id_and_a_name_of_its_own_stays() {
    let fixture = new_project();
    let rename = |name: &str| ProjectChange::ChangeStoreys(vec![ground(name)]);

    let outcome = apply_change(fixture.path(), &rename("Parterre")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        text(&fixture, "views/view-001/view.json").unwrap(),
        GROUND_VIEW.replace("Erdgeschoss", "Parterre")
    );

    let own_name = GROUND_VIEW.replace("Erdgeschoss", "Werkplan");
    fixture.write("views/view-001/view.json", &own_name);
    apply_change(fixture.path(), &rename("Erdgeschoss")).unwrap();
    assert_eq!(text(&fixture, "views/view-001/view.json"), Some(own_name));
}

#[test]
fn a_new_storey_on_a_branch_gets_a_view_with_a_branch_id() {
    let fixture = new_project();
    let scheme = IdScheme::branch("DV", IdRandom::seeded(1)).unwrap();

    let outcome = apply_change_with_scheme(
        fixture.path(),
        &with_upper_storey(None),
        &ChangeSource::User,
        &scheme,
    )
    .unwrap();

    assert_eq!(outcome.new_entity_ids(), ["storey~DV-m23ynw"]);
    let view = json_of(&fixture, "views/view~DV-02smkj/view.json");
    assert_eq!(
        (&view["id"], &view["storeyRef"]),
        (&json!("view~DV-02smkj"), &json!("storey~DV-m23ynw"))
    );
    assert_eq!(diagnostics(outcome.report()), NONE);
}

#[test]
fn a_view_that_does_not_fit_is_a_validation_error_with_its_reason() {
    let view = |id: &str, view_type: &str, rest: &str| {
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"view","viewType":"{view_type}","name":"X"{rest}}}"#
        )
    };
    let ground = r#","storeyRef":"storey-ground""#;
    let missing = r#","storeyRef":"storey-009""#;
    for (id, record, message, code) in [
        (
            "view-002",
            view("view-002", "floorPlan", missing),
            "floor plan View view-002 references missing Storey storey-009",
            "viewStoreyMissing",
        ),
        (
            "view-002",
            view("view-002", "floorPlan", ""),
            "floor plan View view-002 must name its Storey in storeyRef",
            "viewStoreyMissing",
        ),
        (
            "view-002",
            view("view-002", "floorPlan", ground),
            "Storey storey-ground already has the floor plan View view-001",
            "secondFloorPlanView",
        ),
        (
            "view-002",
            view("view-002", "roofPlan", ground),
            "View view-002 has the unknown viewType roofPlan",
            "unknownViewType",
        ),
    ] {
        let fixture = new_project();
        fixture.write(&format!("views/{id}/view.json"), record);
        let report = validate_project(&load_project(fixture.path()).unwrap());
        assert_eq!(
            errors(&report),
            [(
                Some(format!("views/{id}/view.json")),
                message.to_string(),
                Some(code.to_string())
            )]
        );
    }
}

#[test]
fn a_floor_plan_view_needs_a_main_or_branch_id_with_the_prefix_view() {
    for (id, code) in [
        ("grundriss", "idForm"),
        ("view~dv-1", "idForm"),
        ("plan-001", "idPrefixMismatch"),
    ] {
        let fixture = new_project();
        std::fs::remove_dir_all(fixture.path().join("views")).unwrap();
        fixture.write(
            &format!("views/{id}/view.json"),
            GROUND_VIEW.replace("view-001", id),
        );
        let report = validate_project(&load_project(fixture.path()).unwrap());
        assert!(
            errors(&report)
                .iter()
                .any(|(_, _, found)| found.as_deref() == Some(code)),
            "{id}: {:?}",
            report.diagnostics()
        );
    }
}

#[test]
fn the_old_format_and_a_project_without_views_stay_valid() {
    let fixture = new_project();
    std::fs::remove_dir_all(fixture.path().join("views")).unwrap();
    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert_eq!(diagnostics(&report), NONE);

    fixture.write(
        "views/plan/view.json",
        r#"{"id":"plan","recordSchemaVersion":1,"type":"view","viewType":"plan","dependencies":{"storeyRefs":["storey-ground"]},"display":{"style":"hiddenLine"}}"#,
    );
    let project = load_project(fixture.path()).unwrap();
    assert_eq!(diagnostics(&validate_project(&project)), NONE);
    assert!(project.floor_plan_view("storey-ground").is_none());
}

#[test]
fn a_storey_without_a_view_beside_one_with_a_view_is_a_warning() {
    let fixture = two_storeys();
    std::fs::remove_dir_all(fixture.path().join("views/view-002")).unwrap();

    let report = validate_project(&load_project(fixture.path()).unwrap());

    assert!(report.is_success());
    assert_eq!(diagnostics(&report), [STOREY_WITHOUT_VIEW]);
}

/// As the warning asks for it (#595): with a new ID, for the one of the missing View never comes
/// back.
#[test]
fn a_storey_without_a_view_gets_one_named_after_it_and_undo_takes_it_back() {
    let fixture = two_storeys();
    std::fs::remove_file(fixture.path().join("views/view-002/view.json")).unwrap();
    let before = files(&fixture);

    let outcome = apply_change(fixture.path(), &create_view("storey-001")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let view = json_of(&fixture, "views/view-003/view.json");
    assert_eq!(
        (&view["name"], &view["storeyRef"], &view["viewType"]),
        (
            &json!("Obergeschoss"),
            &json!("storey-001"),
            &json!("floorPlan")
        )
    );
    assert_eq!(counter(&fixture, "view"), json!(3));
    let project = load_project(fixture.path()).unwrap();
    assert_eq!(diagnostics(&validate_project(&project)), NONE);

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn a_storey_that_has_its_view_and_an_unknown_one_get_none() {
    let fixture = new_project();
    let before = fixture.files();

    for (storey_id, reason) in [
        (
            "storey-ground",
            "invalid change: Storey storey-ground already has the floor plan View view-001",
        ),
        ("storey-009", "invalid change: storey-009 is no Storey"),
    ] {
        let error = apply_change(fixture.path(), &create_view(storey_id)).unwrap_err();
        assert_eq!(error.to_string(), reason);
    }
    assert_eq!(fixture.files(), before);
}

#[test]
fn an_annotation_or_override_without_its_view_is_an_error() {
    let fixture = new_project();
    write_annotation(&fixture);

    let report = validate_project(&load_project(fixture.path()).unwrap());

    assert_eq!(diagnostics(&report), [ANNOTATION_WITHOUT_VIEW]);
}

#[test]
fn merge_of_a_deleted_storey_with_an_annotation_added_in_its_view_leaves_nothing_unnoticed() {
    // The target deleted the Storey, the incoming branch annotated its View.
    let base = two_storeys();
    let deleted = copy_of(&base);
    apply_change(deleted.path(), &only_ground()).unwrap();
    let annotated = copy_of(&base);
    write_annotation(&annotated);

    let mut session = start(&base, &deleted, &annotated);
    session.keep_all();
    session.take_all_without_conflict();
    let state = session.state();
    assert_eq!(
        diagnostics(state.result().unwrap().report()),
        [ANNOTATION_WITHOUT_VIEW]
    );
    assert_eq!(
        session.finish("2026-12-29T10:00:00Z", "a1a1").unwrap_err(),
        MergeError::ResultHasErrors { error_count: 1 }
    );
    session
        .answer(&format!("new:{ANNOTATION}"), MergeAnswer::Skip)
        .unwrap();
    assert_eq!(
        diagnostics(session.state().result().unwrap().report()),
        NONE,
        "without the annotation Storey and View are both gone"
    );

    // The other way round: the target annotated, the incoming branch deletes.
    let mut session = start(&base, &annotated, &deleted);
    session.keep_all();
    session.take_all_without_conflict();
    assert_eq!(
        diagnostics(session.state().result().unwrap().report()),
        [ANNOTATION_WITHOUT_VIEW]
    );
}

#[test]
fn a_merge_that_takes_only_one_of_storey_and_view_shows_it() {
    let base = two_storeys();
    let deleted = copy_of(&base);
    apply_change(deleted.path(), &only_ground()).unwrap();
    let decided = |storey: MergeAnswer, view: MergeAnswer| {
        let mut session = start(&base, &base, &deleted);
        session.answer("del:storey-001", storey).unwrap();
        session.answer("del:view-002", view).unwrap();
        diagnostics(session.state().result().unwrap().report())
    };

    assert_eq!(decided(MergeAnswer::Take, MergeAnswer::Take), NONE);
    assert_eq!(
        decided(MergeAnswer::Skip, MergeAnswer::Take),
        [STOREY_WITHOUT_VIEW]
    );
    assert_eq!(
        decided(MergeAnswer::Take, MergeAnswer::Skip),
        ["error: floor plan View view-002 references missing Storey storey-001"]
    );
}

#[test]
fn a_storey_of_a_branch_arrives_in_main_with_its_view() {
    let base = new_project();
    let branch = copy_of(&base);
    let scheme = IdScheme::branch("DV", IdRandom::seeded(1)).unwrap();
    apply_change_with_scheme(
        branch.path(),
        &with_upper_storey(None),
        &ChangeSource::User,
        &scheme,
    )
    .unwrap();
    let main = copy_of(&base);

    let mut session = start(&base, &main, &branch);
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-12-29T10:00:00Z", "a1a1", &BTreeMap::new())
        .unwrap();
    write_merge_outcome(main.path(), &outcome).unwrap();

    let view = json_of(&main, "views/view-002/view.json");
    assert_eq!(
        (&view["id"], &view["branchId"], &view["storeyRef"]),
        (
            &json!("view-002"),
            &json!("view~DV-02smkj"),
            &json!("storey-001")
        )
    );
    let report = validate_project(&load_project(main.path()).unwrap());
    assert_eq!(diagnostics(&report), NONE);
}

#[test]
fn a_pull_moves_the_view_up_with_the_own_new_storey() {
    // Both created storey-001 with view-002, of the same name but at another elevation.
    let base = new_project();
    let own = copy_of(&base);
    apply_change(own.path(), &upper_storey_at(None, 3.2)).unwrap();
    let pulled = copy_of(&base);
    apply_change(pulled.path(), &upper_storey_at(None, 3.0)).unwrap();
    let load = |fixture: &ProjectFixture| load_project(fixture.path()).unwrap();

    let session =
        MergeSession::start_into_main(load(&base), load(&own), load(&pulled), info()).unwrap();

    assert_eq!(
        session
            .moved()
            .iter()
            .map(|moved| (moved.from(), moved.to()))
            .collect::<Vec<_>>(),
        [("storey-001", "storey-002"), ("view-002", "view-003")]
    );
}

/// No diagnostics.
const NONE: [&str; 0] = [];
const STOREY_WITHOUT_VIEW: &str = "warning: Storey storey-001 has no floor plan View";
const ANNOTATION_WITHOUT_VIEW: &str =
    "error: Annotation Object annotation-001 belongs to View view-002, which is missing";

fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

/// A new project with the second Storey `storey-001` „Obergeschoss“ and its View `view-002`.
fn two_storeys() -> ProjectFixture {
    let fixture = new_project();
    apply_change(fixture.path(), &with_upper_storey(None)).unwrap();
    fixture
}

fn ground(name: &str) -> StoreyEntry {
    StoreyEntry {
        id: Some("storey-ground".to_string()),
        name: name.to_string(),
        elevation: 0.0,
        height: 3.0,
    }
}

fn only_ground() -> ProjectChange {
    ProjectChange::ChangeStoreys(vec![ground("Erdgeschoss")])
}

fn with_upper_storey(id: Option<&str>) -> ProjectChange {
    upper_storey_at(id, 3.0)
}

fn upper_storey_at(id: Option<&str>, elevation: f64) -> ProjectChange {
    ProjectChange::ChangeStoreys(vec![
        StoreyEntry {
            height: elevation,
            ..ground("Erdgeschoss")
        },
        StoreyEntry {
            id: id.map(str::to_string),
            name: "Obergeschoss".to_string(),
            elevation,
            height: 3.0,
        },
    ])
}

fn write_annotation(fixture: &ProjectFixture) {
    fixture.write(
        ANNOTATION,
        r#"{"id":"annotation-001","recordSchemaVersion":1,"type":"annotationObject","annotationType":"text","references":{"viewRef":"view-002"}}"#,
    );
}

fn copy_of(fixture: &ProjectFixture) -> ProjectFixture {
    let copy = ProjectFixture::empty_folder("Musterhaus");
    for (path, text) in fixture.files() {
        copy.write(&path, text);
    }
    copy
}

fn start(
    base: &ProjectFixture,
    target: &ProjectFixture,
    incoming: &ProjectFixture,
) -> MergeSession {
    let load = |fixture: &ProjectFixture| load_project(fixture.path()).unwrap();
    MergeSession::start(load(base), load(target), load(incoming), info()).unwrap()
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

fn create_view(storey_id: &str) -> ProjectChange {
    ProjectChange::CreateFloorPlanView(storey_id.to_string())
}

/// Every file but `id-counters.json`, whose counters Rückgängig keeps (ADR 0005).
fn files(fixture: &ProjectFixture) -> Vec<(String, String)> {
    fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect()
}

fn text(fixture: &ProjectFixture, path: &str) -> Option<String> {
    std::fs::read_to_string(fixture.path().join(Path::new(path))).ok()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&text(fixture, path).unwrap_or_else(|| panic!("{path} exists"))).unwrap()
}

fn counter(fixture: &ProjectFixture, prefix: &str) -> Value {
    json_of(fixture, "id-counters.json")["counters"][prefix].clone()
}

/// Severity and message of every diagnostic.
fn diagnostics(report: &ValidationReport) -> Vec<String> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let severity = match diagnostic.severity() {
                ValidationSeverity::Error => "error",
                ValidationSeverity::Warning => "warning",
            };
            format!("{severity}: {}", diagnostic.message())
        })
        .collect()
}

/// Path, message and code of every error.
fn errors(report: &ValidationReport) -> Vec<(Option<String>, String, Option<String>)> {
    report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| {
            (
                error
                    .path()
                    .map(|path| path.to_string_lossy().replace('\\', "/")),
                error.message().to_string(),
                error.code().map(str::to_string),
            )
        })
        .collect()
}
