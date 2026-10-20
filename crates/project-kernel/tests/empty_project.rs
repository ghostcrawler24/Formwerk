use std::path::Path;

use project_kernel::{
    CadAttributeKind, EntityKind, ValidationReport, ValidationSeverity, ValidationStatus,
    load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn diagnostic_tuples(
    report: &ValidationReport,
) -> Vec<(ValidationSeverity, Option<&Path>, Option<&str>, &str)> {
    report
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.severity(),
                diagnostic.path(),
                diagnostic.project_entity_id(),
                diagnostic.message(),
            )
        })
        .collect()
}

#[test]
fn project_of_only_project_storeys_and_layer_records_is_valid() {
    let fixture = ProjectFixture::empty_project();
    let snapshot = load_project(fixture.path()).expect("empty project should load");
    assert_eq!(snapshot.record_count(), 3);
    assert!(snapshot.objects().is_empty());

    let report = validate_project(&snapshot);
    assert_eq!(diagnostic_tuples(&report), []);
    assert_eq!(report.status(), ValidationStatus::Valid);
}

#[test]
fn malformed_json_under_git_directory_is_neither_diagnosed_nor_indexed() {
    // Every project is a Git repository, so its folder contains .git/.
    let fixture = ProjectFixture::empty_project();
    let git_record = ".git/info/broken.json";
    fixture.write(git_record, "{\"id\":\"git-sentinel\",\n  broken\n");

    let snapshot = load_project(fixture.path()).expect("project in a Git repository should load");
    assert!(snapshot.record(git_record).is_none());
    assert_eq!(snapshot.record_count(), 3);
    assert_eq!(
        snapshot
            .index()
            .entities()
            .map(|entry| (entry.id(), entry.kind()))
            .collect::<Vec<_>>(),
        [
            (
                "layer-001",
                EntityKind::CadAttribute(CadAttributeKind::Layer)
            ),
            ("project-minimal", EntityKind::Project),
            ("storey-ground", EntityKind::Storey),
        ]
    );

    let report = validate_project(&snapshot);
    assert_eq!(diagnostic_tuples(&report), []);
    assert_eq!(report.status(), ValidationStatus::Valid);
}

#[test]
fn former_cad_agent_project_type_is_a_validation_error_naming_formwerk_project() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "project.json",
        r#"{"id":"project-minimal","recordSchemaVersion":1,"type":"cadAgentProject","name":"Old Project"}"#,
    );

    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert_eq!(
        diagnostic_tuples(&report),
        [(
            ValidationSeverity::Error,
            Some(Path::new("project.json")),
            Some("project-minimal"),
            "project.json must identify the project record as formwerkProject",
        )]
    );
    assert_eq!(report.status(), ValidationStatus::Invalid);
}
