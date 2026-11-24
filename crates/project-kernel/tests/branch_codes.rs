//! `branch-codes.json`, the Project Record of the Branch Codes (#455): a new project has it
//! with an empty `codes`, a code of the wrong form is a Validation Error, and the same code
//! for two branches only a Warning (ADR 0014), because the random part keeps their Branch
//! IDs apart anyway.

use project_kernel::{
    ValidationReport, ValidationSeverity, ValidationStatus, create_project, load_project,
    validate_project, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `branch-codes.json` of a new project.
const NEW_BRANCH_CODES_RECORD: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "branchCodes",
  "codes": {}
}
"#;

fn project_with_branch_codes(text: &str) -> ValidationReport {
    let fixture = ProjectFixture::new();
    fixture.write("branch-codes.json", text);
    validate_project_path(fixture.path()).unwrap()
}

fn messages(report: &ValidationReport, severity: ValidationSeverity) -> Vec<String> {
    report
        .diagnostics_of(severity)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_new_project_has_branch_codes_with_an_empty_codes_object() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");

    create_project(fixture.path()).unwrap();

    assert_eq!(
        fixture
            .files()
            .into_iter()
            .find(|(path, _)| path == "branch-codes.json"),
        Some((
            "branch-codes.json".to_string(),
            NEW_BRANCH_CODES_RECORD.to_string()
        ))
    );
    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
}

#[test]
fn branch_codes_of_the_right_form_are_valid_and_the_record_is_optional() {
    let report = project_with_branch_codes(
        r#"{
  "recordSchemaVersion": 1,
  "type": "branchCodes",
  "codes": { "dachvariante": "DV", "keller": "K", "umbau-2": "UM2", "x": "A1B2" }
}
"#,
    );

    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
    let without = validate_project_path(ProjectFixture::new().path()).unwrap();
    assert!(without.diagnostics().is_empty());
}

#[test]
fn a_code_of_the_wrong_form_is_a_validation_error() {
    for code in ["dv", "1A", "ABCDE", "", "D-V", "DÄ"] {
        let report = project_with_branch_codes(&format!(
            r#"{{"recordSchemaVersion": 1, "type": "branchCodes", "codes": {{"dachvariante": "{code}"}}}}"#
        ));

        assert_eq!(report.status(), ValidationStatus::Invalid, "{code:?}");
        assert_eq!(
            messages(&report, ValidationSeverity::Error),
            [format!(
                "branch-codes.json code {code:?} of branch dachvariante must be 1 to 4 characters of A-Z and 0-9, starting with a letter"
            )],
            "{code:?}"
        );
    }
}

#[test]
fn a_code_that_is_no_string_and_a_record_of_the_wrong_kind_are_validation_errors() {
    let not_a_string = project_with_branch_codes(
        r#"{"recordSchemaVersion": 1, "type": "branchCodes", "codes": {"a": 7}}"#,
    );
    let wrong_type = project_with_branch_codes(
        r#"{"recordSchemaVersion": 1, "type": "idCounters", "codes": {}}"#,
    );
    let no_codes =
        project_with_branch_codes(r#"{"recordSchemaVersion": 1, "type": "branchCodes"}"#);

    assert_eq!(
        messages(&not_a_string, ValidationSeverity::Error),
        ["branch-codes.json code of branch a must be a string"]
    );
    assert_eq!(
        messages(&wrong_type, ValidationSeverity::Error),
        ["branch-codes.json must identify the record as branchCodes"]
    );
    assert_eq!(
        messages(&no_codes, ValidationSeverity::Error),
        ["branch-codes.json must contain a codes object"]
    );
}

#[test]
fn the_same_code_for_two_branches_is_only_a_warning() {
    let report = project_with_branch_codes(
        r#"{
  "recordSchemaVersion": 1,
  "type": "branchCodes",
  "codes": { "dachvariante": "DV", "dach-variante": "DV", "keller": "K" }
}
"#,
    );

    assert_eq!(report.status(), ValidationStatus::Valid);
    assert_eq!(
        messages(&report, ValidationSeverity::Error),
        Vec::<String>::new()
    );
    assert_eq!(
        messages(&report, ValidationSeverity::Warning),
        ["branch-codes.json: Branch Code DV is used by the branches dach-variante, dachvariante"]
    );
}
