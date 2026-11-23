//! The kernel checks the form of the IDs (#457, ADR 0019): `idForm`, `branchIdField`,
//! `branchIdOnMain`, doubled IDs including `branchId`, and the folder name against the `id`.

use project_kernel::{IdRandom, IdScheme, load_project, validate_project};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn wall(id: &str, extra: &str) -> String {
    format!(
        r#"{{"id":"{id}"{extra},"recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","axis":[[0,0,0],[4,0,0]]}},"parameters":{{"height":2.8,"thickness":0.24}}}}"#
    )
}

fn window(id: &str) -> String {
    format!(
        r#"{{"id":"{id}","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{{"hostRef":"wall-001"}},"placement":{{"coordinateFrame":"host"}},"parameters":{{"opening":{{"centerDistanceAlongHost":2,"width":1,"height":1}},"sillHeight":1}}}}"#
    )
}

/// The codes and messages of the diagnostics whose code is in `codes`.
fn found(
    fixture: &ProjectFixture,
    scheme: Option<IdScheme>,
    codes: &[&str],
) -> Vec<(String, String)> {
    let mut snapshot = load_project(fixture.path()).expect("fixture should load");
    if let Some(scheme) = scheme {
        snapshot = snapshot.with_id_scheme(scheme);
    }
    validate_project(&snapshot)
        .diagnostics()
        .iter()
        .filter_map(|diagnostic| {
            let code = diagnostic.code()?;
            codes
                .contains(&code)
                .then(|| (code.to_string(), diagnostic.message().to_string()))
        })
        .collect()
}

fn branch() -> Option<IdScheme> {
    Some(IdScheme::branch("DV", IdRandom::seeded(1)).unwrap())
}

#[test]
fn an_id_with_an_underscore_is_an_id_form_error_naming_it() {
    let fixture = ProjectFixture::new();
    fixture.write("objects/wall_015/object.json", wall("wall_015", ""));

    let errors = found(&fixture, None, &["idForm"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall_015"), "{}", errors[0].1);
}

#[test]
fn a_lower_case_branch_code_is_an_id_form_error() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall~dv-7f3k9q/object.json",
        wall("wall~dv-7f3k9q", ""),
    );

    let errors = found(&fixture, branch(), &["idForm"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall~dv-7f3k9q"), "{}", errors[0].1);
}

#[test]
fn a_valid_branch_id_in_a_branch_and_a_main_id_with_branch_id_on_main_are_no_errors() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall~DV-7f3k9q/object.json",
        wall("wall~DV-7f3k9q", ""),
    );
    let codes = [
        "idForm",
        "branchIdField",
        "branchIdOnMain",
        "idPrefixMismatch",
    ];
    assert!(found(&fixture, branch(), &codes).is_empty());

    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-002/object.json",
        wall("wall-002", r#","branchId":"wall~DV-7f3k9q""#),
    );
    assert!(found(&fixture, Some(IdScheme::Main), &codes).is_empty());
}

#[test]
fn a_branch_id_field_that_is_a_main_id_is_a_branch_id_field_error() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-002/object.json",
        wall("wall-002", r#","branchId":"wall-003""#),
    );

    let errors = found(&fixture, None, &["branchIdField"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall-003"), "{}", errors[0].1);
}

#[test]
fn a_branch_id_field_on_a_record_with_a_branch_id_is_a_branch_id_field_error() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall~DV-7f3k9q/object.json",
        wall("wall~DV-7f3k9q", r#","branchId":"wall~DV-aaaaaa""#),
    );

    let errors = found(&fixture, branch(), &["branchIdField"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall~DV-7f3k9q"), "{}", errors[0].1);
}

#[test]
fn an_id_equal_to_the_branch_id_of_another_record_is_a_duplicate() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-002/object.json",
        wall("wall-002", r#","branchId":"wall~DV-7f3k9q""#),
    );
    fixture.write(
        "objects/wall~DV-7f3k9q/object.json",
        wall("wall~DV-7f3k9q", ""),
    );

    let errors = found(&fixture, branch(), &["duplicateId"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall~DV-7f3k9q"), "{}", errors[0].1);
}

#[test]
fn a_branch_id_on_main_is_an_error_only_when_the_scheme_is_main() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall~DV-7f3k9q/object.json",
        wall("wall~DV-7f3k9q", ""),
    );

    let errors = found(&fixture, Some(IdScheme::Main), &["branchIdOnMain"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall~DV-7f3k9q"), "{}", errors[0].1);
    // A loaded state without a scheme (e.g. a merge result) is not checked.
    assert!(found(&fixture, None, &["branchIdOnMain"]).is_empty());
}

#[test]
fn a_window_with_a_wall_branch_id_is_an_id_prefix_mismatch() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-001/wall~DV-7f3k9q.json",
        window("wall~DV-7f3k9q"),
    );

    let errors = found(&fixture, branch(), &["idPrefixMismatch"]);

    assert_eq!(errors.len(), 1);
    assert!(errors[0].1.contains("wall~DV-7f3k9q"), "{}", errors[0].1);
}

#[test]
fn a_folder_name_that_differs_from_the_branch_id_is_an_error() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall~DV-aaaaaa/object.json",
        wall("wall~DV-bbbbbb", ""),
    );

    let report = {
        let snapshot = load_project(fixture.path())
            .unwrap()
            .with_id_scheme(branch().unwrap());
        validate_project(&snapshot)
    };

    assert!(report.diagnostics().iter().any(|diagnostic| {
        diagnostic
            .message()
            .contains("wall~DV-bbbbbb must match its stable object folder")
    }));
}

/// #453 (ADR 0019 rule 8): the forms are checked at every Project Entity, not only at the 3D
/// Objects: the entries of `storeys.json` and of the CAD Attribute files, the Comment Threads
/// and the Notes. Older special IDs such as `storey-ground` stay valid.
#[test]
fn storeys_cad_entries_comments_and_notes_have_their_id_forms_checked() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "storeys.json",
        r#"{"recordSchemaVersion":1,"type":"storeyCollection","storeys":[
            {"id":"storey-ground","name":"Erdgeschoss","elevation":0.0},
            {"id":"storey~dv-7f3k9q","name":"Dach","elevation":3.0}]}"#,
    );
    fixture.write(
        "cad/layers.json",
        r#"{"recordSchemaVersion":1,"entries":[
            {"id":"layer-001","name":"Wand","visible":true},
            {"id":"layer-002","branchId":"layer-009","name":"Dach","visible":true}]}"#,
    );
    fixture.write(
        "comments/comment~DV-7f3k9q.json",
        r#"{"id":"comment~DV-7f3k9q","recordSchemaVersion":1,"type":"commentThread",
            "references":{"objectRefs":["wall-001"]},"resolved":false,"entries":{}}"#,
    );
    fixture.write(
        "notes/note~DV-02smkj.json",
        r#"{"id":"note~DV-02smkj","branchId":"note~DV-gw3c9t","recordSchemaVersion":1,
            "type":"note","title":"Ortstermin","text":"","author":"Clara",
            "created":"2026-11-19T10:20:00Z"}"#,
    );

    let mut errors = found(
        &fixture,
        Some(IdScheme::Main),
        &["idForm", "branchIdField", "branchIdOnMain"],
    );
    errors.sort();

    let codes: Vec<(&str, bool)> = errors
        .iter()
        .map(|(code, message)| (code.as_str(), message.contains("storey-ground")))
        .collect();
    assert_eq!(
        codes,
        [
            ("branchIdField", false),
            ("branchIdField", false),
            ("branchIdOnMain", false),
            ("branchIdOnMain", false),
            ("idForm", false),
        ],
        "{errors:?}"
    );
    let named = |id: &str| errors.iter().any(|(_, message)| message.contains(id));
    for id in [
        "storey~dv-7f3k9q",
        "layer-009",
        "comment~DV-7f3k9q",
        "note~DV-02smkj",
    ] {
        assert!(named(id), "{id}: {errors:?}");
    }
}
