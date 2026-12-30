use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, ChangedRecord, NewWall, ProjectChange, ValidationReport,
    ValidationSeverity, ValidationStatus, apply_change, create_project, load_project,
    validate_project_path,
};
use serde_json::json;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// "Wand anlegen" with the start values of the wall tool: thickness 0.24 m, height 2.80 m.
fn create_wall(base_storey: &str, start: [f64; 2], end: [f64; 2]) -> ProjectChange {
    ProjectChange::CreateWall(NewWall {
        base_storey: base_storey.to_string(),
        start,
        end,
        parameters: vec![
            project_kernel::ParameterSetting::number("height", 2.8),
            project_kernel::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    })
}

/// `objects/wall-001/object.json` of a 4 m wall along x on the ground storey of a new project.
const NEW_WALL_RECORD: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24,
    "cutContourPen": 1,
    "referenceSide": "center"
  }
}
"#;

/// `id-counters.json` after the first wall of a project.
const FIRST_ID_COUNTERS_RECORD: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "wall": 1
  }
}
"#;

/// Path, text before and text after of each record an outcome names.
fn changed_records(outcome: &ChangeOutcome) -> Vec<(&Path, Option<&str>, Option<&str>)> {
    outcome
        .changed_records()
        .iter()
        .map(|record| (record.path(), record.before(), record.after()))
        .collect()
}

/// Paths of the records an outcome names.
fn changed_paths(outcome: &ChangeOutcome) -> Vec<&Path> {
    outcome
        .changed_records()
        .iter()
        .map(ChangedRecord::path)
        .collect()
}

#[test]
fn creating_the_first_wall_writes_its_object_record_and_id_counters_byte_for_byte_and_names_both() {
    // A project without walls and without id-counters.json, with the Layer „Wand“.
    let fixture = ProjectFixture::empty_project();
    let project_records = fixture.files();

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [0.0, 0.0], [4.0, 0.0]),
    )
    .expect("the project should be readable and writable");

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert!(
        outcome.report().diagnostics().is_empty(),
        "{:?}",
        outcome.report().diagnostics()
    );
    assert_eq!(
        changed_records(&outcome),
        [
            (
                Path::new("objects/wall-001/object.json"),
                None,
                Some(NEW_WALL_RECORD)
            ),
            (
                Path::new("id-counters.json"),
                None,
                Some(FIRST_ID_COUNTERS_RECORD)
            ),
        ]
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-001"]);

    let mut expected_files = project_records;
    expected_files.extend([
        (
            "objects/wall-001/object.json".to_string(),
            NEW_WALL_RECORD.to_string(),
        ),
        (
            "id-counters.json".to_string(),
            FIRST_ID_COUNTERS_RECORD.to_string(),
        ),
    ]);
    expected_files.sort();
    assert_eq!(fixture.files(), expected_files);

    let report = validate_project_path(fixture.path()).unwrap();
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
    assert_eq!(report.status(), ValidationStatus::Valid);
}

#[test]
fn a_wall_made_without_values_gets_the_first_wall_material_pen_1_and_the_first_solid_line_type() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "cad/building-materials.json",
        include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json"),
    );
    fixture.write(
        "cad/hatch-patterns.json",
        include_str!("../../../fixtures/valid-thickness-rules/cad/hatch-patterns.json"),
    );
    fixture.write(
        "cad/pen-sets.json",
        include_str!("../../../fixtures/valid-thickness-rules/cad/pen-sets.json"),
    );
    fixture.write(
        "cad/surfaces.json",
        include_str!("../../../fixtures/valid-thickness-rules/cad/surfaces.json"),
    );
    fixture.write(
        "cad/line-types.json",
        r#"{ "recordSchemaVersion": 1, "entries": [
  { "id": "linetype-solid", "name": "Durchgezogen", "kind": "solid", "scale": "paper" } ] }
"#,
    );

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [0.0, 0.0], [4.0, 0.0]),
    )
    .expect("the project should be readable and writable");
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );

    let record: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap(),
    )
    .unwrap();
    let parameters = &record["parameters"];
    assert_eq!(parameters["materialRef"], json!("material-concrete"));
    assert_eq!(parameters["cutContourPen"], json!(1));
    assert_eq!(parameters["cutContourLineTypeRef"], json!("linetype-solid"));
}

/// Paths of all files in the project folder but the CAD Attributes under `cad/`.
fn file_paths(fixture: &ProjectFixture) -> Vec<String> {
    fixture
        .files()
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| !path.starts_with("cad/"))
        .collect()
}

#[test]
fn a_new_wall_gets_the_number_after_the_highest_existing_wall_without_filling_gaps() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).expect("project should be created in an empty folder");

    let first = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [0.0, 0.0], [4.0, 0.0]),
    )
    .unwrap();
    let second = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [4.0, 0.0], [4.0, 3.0]),
    )
    .unwrap();

    assert_eq!(first.new_entity_ids(), ["wall-001"]);
    assert_eq!(second.status(), ChangeStatus::Accepted);
    assert_eq!(second.new_entity_ids(), ["wall-002"]);
    assert_eq!(
        changed_paths(&second),
        [
            Path::new("objects/wall-002/object.json"),
            Path::new("id-counters.json")
        ]
    );
    assert_eq!(
        file_paths(&fixture),
        [
            "branch-codes.json",
            "id-counters.json",
            "objects/wall-001/object.json",
            "objects/wall-002/object.json",
            "project.json",
            "storeys.json",
            "views/view-001/view.json",
        ]
    );
    let report = validate_project_path(fixture.path()).unwrap();
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );

    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-007/object.json",
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
            .replace("wall-001", "wall-007"),
    );

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [0.0, 2.0], [4.0, 2.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["wall-008"]);
    assert_eq!(
        file_paths(&fixture),
        [
            "id-counters.json",
            "objects/wall-001/object.json",
            "objects/wall-007/object.json",
            "objects/wall-008/object.json",
            "project.json",
            "storeys.json",
        ]
    );
    let report = validate_project_path(fixture.path()).unwrap();
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
}

#[test]
fn both_axis_points_of_a_new_wall_lie_at_the_elevation_of_its_base_storey() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "storeys.json",
        r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    { "id": "storey-ground", "name": "Erdgeschoss", "elevation": 0.0 },
    { "id": "storey-upper", "name": "Obergeschoss", "elevation": 2.95 }
  ]
}
"#,
    );

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-upper", [1.0, 2.0], [5.5, 2.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let snapshot = load_project(fixture.path()).unwrap();
    let wall = snapshot
        .record("objects/wall-001/object.json")
        .and_then(|record| record.json())
        .expect("the new wall is a JSON Project Record");
    assert_eq!(wall["references"], json!({ "baseStorey": "storey-upper" }));
    assert_eq!(
        wall["placement"]["axis"],
        json!([[1.0, 2.0, 2.95], [5.5, 2.0, 2.95]])
    );
    assert!(
        outcome.report().diagnostics().is_empty(),
        "{:?}",
        outcome.report().diagnostics()
    );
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

#[test]
fn a_change_whose_project_state_has_a_validation_error_is_blocked_and_changes_no_file() {
    let wall_without_height =
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
            .replace("\"height\": 2.8,", "");
    let cases = [
        (
            "wall without length",
            None,
            create_wall("storey-ground", [2.0, 1.0], [2.0, 1.0]),
            "objects/wall-001/object.json",
            "wall-001",
            "wall wall-001 placement.axis must have a length greater than zero in plan",
        ),
        (
            "wall on an unknown storey",
            None,
            create_wall("storey-upper", [0.0, 0.0], [4.0, 0.0]),
            "objects/wall-001/object.json",
            "wall-001",
            "baseStorey references missing Storey storey-upper",
        ),
        (
            "valid wall in a project that is already invalid",
            Some(wall_without_height.as_str()),
            create_wall("storey-ground", [0.0, 0.0], [4.0, 0.0]),
            "objects/wall-001/object.json",
            "wall-001",
            "wall wall-001 must declare parameters.height",
        ),
    ];

    for (case, existing_wall, change, path, entity_id, message) in cases {
        let fixture = ProjectFixture::empty_project();
        if let Some(existing_wall) = existing_wall {
            fixture.write("objects/wall-001/object.json", existing_wall);
        }
        let before = fixture.files();

        let outcome = apply_change(fixture.path(), &change).unwrap();

        assert_eq!(outcome.status(), ChangeStatus::Blocked, "{case}");
        assert_eq!(
            outcome.report().status(),
            ValidationStatus::Invalid,
            "{case}"
        );
        assert_eq!(
            diagnostic_tuples(outcome.report()),
            [(
                ValidationSeverity::Error,
                Some(Path::new(path)),
                Some(entity_id),
                message
            )],
            "{case}"
        );
        assert!(outcome.changed_records().is_empty(), "{case}");
        assert!(outcome.new_entity_ids().is_empty(), "{case}");
        assert_eq!(fixture.files(), before, "{case}");
    }
}

#[test]
fn a_wall_in_a_project_with_a_validation_warning_is_written_and_the_report_keeps_the_warning() {
    let fixture = ProjectFixture::new();
    for relative_path in [
        "views/view-ground-plan/view.json",
        "views/view-ground-plan/annotations/annotation-orphaned-door-note.json",
    ] {
        let text = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/orphaned-documentation-warning")
                .join(relative_path),
        )
        .expect("fixture record should be readable");
        fixture.write(relative_path, text);
    }

    let outcome = apply_change(
        fixture.path(),
        &create_wall("storey-ground", [0.0, 0.0], [0.0, 3.0]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.report().status(), ValidationStatus::Valid);
    assert_eq!(
        diagnostic_tuples(outcome.report()),
        [(
            ValidationSeverity::Warning,
            Some(Path::new(
                "views/view-ground-plan/annotations/annotation-orphaned-door-note.json"
            )),
            Some("annotation-orphaned-door-note"),
            "annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing",
        )]
    );
    assert_eq!(outcome.new_entity_ids(), ["wall-002"]);
    assert_eq!(
        changed_paths(&outcome),
        [
            Path::new("objects/wall-002/object.json"),
            Path::new("id-counters.json")
        ]
    );
    assert!(
        load_project(fixture.path())
            .unwrap()
            .record("objects/wall-002/object.json")
            .is_some()
    );
}
