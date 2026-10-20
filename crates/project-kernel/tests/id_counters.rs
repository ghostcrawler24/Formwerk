//! `id-counters.json`: the kernel never gives out an ID twice, not even after the 3D Object
//! with the highest number was deleted.

use std::fs;
use std::path::Path;

use project_kernel::{
    ChangeStatus, NewWall, ProjectChange, ProjectKernelError, ValidationReport, ValidationSeverity,
    apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `objects/wall-001/object.json` of the minimal valid project.
const WALL_001: &str =
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

/// "Wand anlegen" of a 4 m wall on the ground storey, with the start values of the wall tool.
fn create_wall() -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 3.0],
        end: [4.0, 3.0],
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    })
}

/// The minimal valid project with the walls `wall-001` up to `wall-<last>`.
fn project_with_walls(last: u32) -> ProjectFixture {
    let fixture = ProjectFixture::new();
    for number in 2..=last {
        let id = format!("wall-{number:03}");
        fixture.write(
            &format!("objects/{id}/object.json"),
            WALL_001.replace("wall-001", &id),
        );
    }
    fixture
}

#[test]
fn a_new_wall_does_not_get_the_id_of_the_deleted_wall_with_the_highest_number() {
    let fixture = project_with_walls(3);
    fixture.write(
        "id-counters.json",
        r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "wall": 3
  }
}
"#,
    );
    fs::remove_dir_all(fixture.path().join("objects/wall-003"))
        .expect("the folder of wall-003 should be removed by hand");

    let outcome = apply_change(fixture.path(), &create_wall()).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["wall-004"]);
    assert!(
        fixture
            .path()
            .join("objects/wall-004/object.json")
            .is_file()
    );
    assert!(!fixture.path().join("objects/wall-003").exists());
}

#[test]
fn without_id_counters_the_kernel_counts_from_the_highest_id_and_creates_the_record_byte_for_byte()
{
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-007/object.json",
        WALL_001.replace("wall-001", "wall-007"),
    );

    let outcome = apply_change(fixture.path(), &create_wall()).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["wall-008"]);
    assert_eq!(
        fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
        r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "wall": 8
  }
}
"#
    );
    let report = validate_project_path(fixture.path()).unwrap();
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
}

#[test]
fn rewriting_id_counters_keeps_unknown_fields_and_the_field_order_and_sorts_the_counters() {
    let fixture = ProjectFixture::new();
    // Formatted by hand: four spaces, an unknown field, `recordSchemaVersion` last.
    let before = r#"{
    "type": "idCounters",
    "note": "von Hand ergänzt",
    "counters": {
        "door": 2,
        "window": 1
    },
    "recordSchemaVersion": 1
}
"#;
    fixture.write("id-counters.json", before);

    let outcome = apply_change(fixture.path(), &create_wall()).unwrap();

    let after = r#"{
  "type": "idCounters",
  "note": "von Hand ergänzt",
  "counters": {
    "door": 2,
    "wall": 2,
    "window": 1
  },
  "recordSchemaVersion": 1
}
"#;
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["wall-002"]);
    assert_eq!(
        fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
        after
    );
    let counters = outcome
        .changed_records()
        .iter()
        .find(|record| record.path() == Path::new("id-counters.json"))
        .expect("the outcome names id-counters.json");
    assert_eq!(
        (counters.before(), counters.after()),
        (Some(before), Some(after))
    );
}

#[test]
fn if_id_counters_cannot_be_written_the_new_wall_is_gone_as_well_and_the_error_names_the_path() {
    let fixture = ProjectFixture::new();
    // A folder where `id-counters.json` belongs: the wall can be written, the counter not.
    fs::create_dir(fixture.path().join("id-counters.json")).unwrap();
    let before = fixture.files();

    let error = apply_change(fixture.path(), &create_wall())
        .expect_err("id-counters.json cannot be written over a folder");

    let counters = fixture.path().join("id-counters.json");
    assert!(
        matches!(&error, ProjectKernelError::WritePath { path, .. } if *path == counters),
        "{error:?}"
    );
    assert!(
        error.to_string().contains(&counters.display().to_string()),
        "{error}"
    );
    assert_eq!(fixture.files(), before);
    assert!(!fixture.path().join("objects/wall-002").exists());
}

/// `id-counters.json` with the fields `fields` between the braces.
fn id_counters(fields: &str) -> String {
    format!("{{\n{fields}\n}}\n")
}

#[test]
fn each_rule_for_id_counters_reports_its_own_validation_error_and_blocks_a_change() {
    let cases = [
        (
            "recordSchemaVersion 2",
            r#"  "recordSchemaVersion": 2, "type": "idCounters", "counters": { "wall": 1 }"#,
            "id-counters.json recordSchemaVersion must be integer 1",
        ),
        (
            "recordSchemaVersion missing",
            r#"  "type": "idCounters", "counters": { "wall": 1 }"#,
            "id-counters.json recordSchemaVersion must be integer 1",
        ),
        (
            "another type",
            r#"  "recordSchemaVersion": 1, "type": "counters", "counters": { "wall": 1 }"#,
            "id-counters.json must identify the record as idCounters",
        ),
        (
            "counters missing",
            r#"  "recordSchemaVersion": 1, "type": "idCounters""#,
            "id-counters.json must contain a counters object",
        ),
        (
            "counters as an array",
            r#"  "recordSchemaVersion": 1, "type": "idCounters", "counters": [1]"#,
            "id-counters.json must contain a counters object",
        ),
        (
            "a negative counter",
            r#"  "recordSchemaVersion": 1, "type": "idCounters", "counters": { "wall": -1 }"#,
            "id-counters.json counter wall must be an integer of at least 0",
        ),
        (
            "a counter with a fraction",
            r#"  "recordSchemaVersion": 1, "type": "idCounters", "counters": { "wall": 1.5 }"#,
            "id-counters.json counter wall must be an integer of at least 0",
        ),
        (
            "a counter as a string",
            r#"  "recordSchemaVersion": 1, "type": "idCounters", "counters": { "door": "3" }"#,
            "id-counters.json counter door must be an integer of at least 0",
        ),
    ];

    for (case, fields, message) in cases {
        let fixture = ProjectFixture::new();
        fixture.write("id-counters.json", id_counters(fields));
        let expected = [(
            ValidationSeverity::Error,
            Some(Path::new("id-counters.json")),
            None,
            message,
        )];

        let report = validate_project_path(fixture.path()).unwrap();
        assert_eq!(diagnostic_tuples(&report), expected, "{case}");

        let before = fixture.files();
        let outcome = apply_change(fixture.path(), &create_wall()).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{case}");
        assert_eq!(diagnostic_tuples(outcome.report()), expected, "{case}");
        assert_eq!(fixture.files(), before, "{case}");
    }
}

#[test]
fn a_counter_below_an_existing_number_is_no_error_and_the_next_id_follows_the_highest_number() {
    let fixture = project_with_walls(5);
    fixture.write(
        "id-counters.json",
        id_counters(
            r#"  "recordSchemaVersion": 1, "type": "idCounters", "counters": { "wall": 2 }"#,
        ),
    );

    let report = validate_project_path(fixture.path()).unwrap();
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );

    let outcome = apply_change(fixture.path(), &create_wall()).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["wall-006"]);
}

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
