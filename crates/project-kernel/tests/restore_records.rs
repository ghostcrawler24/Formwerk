//! „Wiederherstellen“ (`RestoreRecords`): Rückgängig and Wiederholen restore the Project
//! Records that the kernel names for every accepted change, byte for byte, except
//! `id-counters.json`.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{
    ChangeStatus, NewWall, ProjectChange, ProjectKernelError, RecordRestoration, apply_change,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The object record of the minimal valid project's wall.
const WALL_001: &str = "objects/wall-001/object.json";
/// The object record of the wall [`create_wall`] adds to the minimal valid project.
const WALL_002: &str = "objects/wall-002/object.json";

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

/// `id-counters.json` after the kernel gave out `wall-002`.
const COUNTERS_AFTER_WALL_002: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "wall": 2
  }
}
"#;

#[test]
fn undo_of_a_new_wall_restores_the_folder_byte_for_byte_and_redo_brings_the_wall_back() {
    let fixture = ProjectFixture::new();
    let files_before = fixture.files();
    let created = apply_change(fixture.path(), &create_wall()).unwrap();
    assert_eq!(created.new_entity_ids(), ["wall-002"]);
    let files_after = fixture.files();
    let undo = created
        .undo()
        .expect("an accepted change can be undone")
        .clone();
    let redo = created
        .redo()
        .expect("an accepted change can be redone")
        .clone();

    let undone = apply_change(fixture.path(), &undo).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert!(!fixture.path().join("objects/wall-002").exists());
    let mut expected = files_before.clone();
    expected.push((
        "id-counters.json".to_string(),
        COUNTERS_AFTER_WALL_002.to_string(),
    ));
    expected.sort();
    assert_eq!(fixture.files(), expected, "only id-counters.json stays");

    let redone = apply_change(fixture.path(), &redo).unwrap();

    assert_eq!(redone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_after, "wall-002 is back as it was");
}

#[test]
fn after_undo_of_a_new_wall_the_next_wall_gets_the_following_number() {
    let fixture = ProjectFixture::new();
    let created = apply_change(fixture.path(), &create_wall()).unwrap();
    assert_eq!(created.new_entity_ids(), ["wall-002"]);
    apply_change(fixture.path(), created.undo().unwrap()).unwrap();

    let next = apply_change(fixture.path(), &create_wall()).unwrap();

    assert_eq!(next.new_entity_ids(), ["wall-003"]);
    assert!(!fixture.path().join("objects/wall-002").exists());
}

#[test]
fn a_record_changed_on_disk_makes_restoring_an_error_naming_it_and_nothing_is_written() {
    let fixture = ProjectFixture::new();
    let created = apply_change(fixture.path(), &create_wall()).unwrap();
    let undo = created.undo().unwrap().clone();
    let redo = created.redo().unwrap().clone();
    // Changed outside the kernel: wall-002 is moved by hand.
    let moved = fs::read_to_string(fixture.path().join(WALL_002))
        .unwrap()
        .replace("3.0", "3.5");
    fixture.write(WALL_002, &moved);
    let files_before = fixture.files();

    let error = apply_change(fixture.path(), &undo).unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::RestoreConflict { path } if path == Path::new(WALL_002)),
        "{error:?}"
    );
    assert!(error.to_string().contains(WALL_002), "{error}");
    assert_eq!(fixture.files(), files_before);

    // Wiederholen expects no wall-002, which is there.
    let error = apply_change(fixture.path(), &redo).unwrap_err();
    assert!(
        matches!(&error, ProjectKernelError::RestoreConflict { path } if path == Path::new(WALL_002)),
        "{error:?}"
    );
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn restoring_writes_none_of_its_records_if_one_of_them_is_missing_on_disk() {
    let fixture = ProjectFixture::new();
    let wall_001 = fs::read_to_string(fixture.path().join(WALL_001)).unwrap();
    let files_before = fixture.files();
    let restore = ProjectChange::RestoreRecords(vec![
        RecordRestoration {
            path: PathBuf::from(WALL_001),
            expected: Some(wall_001.clone()),
            target: Some(wall_001.replace("Reference Wall", "Renamed Wall")),
        },
        RecordRestoration {
            path: PathBuf::from(WALL_002),
            expected: Some(wall_001.replace("wall-001", "wall-002")),
            target: None,
        },
    ]);

    let error = apply_change(fixture.path(), &restore).unwrap_err();

    assert!(
        matches!(&error, ProjectKernelError::RestoreConflict { path } if path == Path::new(WALL_002)),
        "{error:?}"
    );
    assert_eq!(fixture.files(), files_before);
}

#[test]
fn restoring_id_counters_or_a_path_outside_the_project_folder_is_an_invalid_change() {
    let fixture = ProjectFixture::new();
    apply_change(fixture.path(), &create_wall()).unwrap();
    let counters = fs::read_to_string(fixture.path().join("id-counters.json")).unwrap();
    let outside = fixture.path().join("../outside.json");
    let outside_reason = format!(
        "{} is not a path inside the project folder",
        outside.display()
    );
    let files_before = fixture.files();

    for (path, expected, reason) in [
        (
            PathBuf::from("id-counters.json"),
            Some(counters.clone()),
            "id-counters.json is never restored, so no ID counter goes back",
        ),
        (
            PathBuf::from("../outside.json"),
            None,
            "../outside.json is not a path inside the project folder",
        ),
        (outside.clone(), None, outside_reason.as_str()),
    ] {
        let restore = ProjectChange::RestoreRecords(vec![
            RecordRestoration {
                path: PathBuf::from(WALL_002),
                expected: Some(fs::read_to_string(fixture.path().join(WALL_002)).unwrap()),
                target: None,
            },
            RecordRestoration {
                path: path.clone(),
                expected,
                target: Some(counters.replace("2", "1")),
            },
        ]);

        let error = apply_change(fixture.path(), &restore).unwrap_err();

        assert!(
            matches!(&error, ProjectKernelError::InvalidChange { reason: actual } if actual == reason),
            "{}: {error:?}",
            path.display()
        );
        assert_eq!(error.to_string(), format!("invalid change: {reason}"));
        assert_eq!(fixture.files(), files_before, "{}", path.display());
        assert!(!outside.exists());
    }
}
