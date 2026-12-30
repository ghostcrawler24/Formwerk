//! „Löschen“ (`DeleteObjects`) at Seam A (ADR 0001): the kernel deletes the named 3D
//! Objects with everything that sits in them through `references.hostRef`, at any depth,
//! and the folder `objects/<id>/` once it is empty.

use std::fs;
use std::path::Path;

use project_kernel::{
    ChangeOutcome, ChangeStatus, ChangedRecord, NewWall, ProjectChange, ProjectKernelError,
    ValidationReport, ValidationSeverity, ValidationStatus, apply_change, validate_project_path,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The records of `fixtures/valid-wall-hosted-opening`: the wall and its two openings.
const WALL: &str = "objects/wall-001/object.json";
const WINDOW: &str = "objects/wall-001/window-001.json";
const DOOR: &str = "objects/wall-001/door-001.json";

/// „Löschen“ of the 3D Objects `ids`.
fn delete(ids: &[&str]) -> ProjectChange {
    ProjectChange::DeleteObjects(ids.iter().map(|id| id.to_string()).collect())
}

/// A copy of the fixture project `fixtures/<name>` in a temporary folder.
fn fixture_project(name: &str) -> ProjectFixture {
    fn copy(source: &Path, relative: &Path, project: &ProjectFixture) {
        for entry in fs::read_dir(source).expect("fixture folder should be readable") {
            let path = entry.expect("fixture entry should be readable").path();
            let relative = relative.join(path.file_name().expect("entry has a name"));
            if path.is_dir() {
                copy(&path, &relative, project);
            } else {
                project.write(
                    &project_kernel::format_project_record_path(&relative),
                    fs::read(&path).expect("fixture file should be readable"),
                );
            }
        }
    }

    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    let project = ProjectFixture::empty_folder(name);
    copy(&source, Path::new(""), &project);
    project
}

/// The text of the fixture record `fixtures/<name>/<path>`.
fn fixture_record(name: &str, path: &str) -> String {
    fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures")
            .join(name)
            .join(path),
    )
    .expect("fixture record should be readable")
}

/// Path, text before and text after of each object record an outcome names.
fn changed_object_records(outcome: &ChangeOutcome) -> Vec<(&Path, Option<&str>, Option<&str>)> {
    outcome
        .changed_records()
        .iter()
        .filter(|record| record.path().starts_with("objects"))
        .map(|record| (record.path(), record.before(), record.after()))
        .collect()
}

#[test]
fn deleting_a_wall_deletes_its_window_and_door_and_its_folder() {
    let fixture = fixture_project("valid-wall-hosted-opening");
    let name = "valid-wall-hosted-opening";

    let outcome = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.report().status(), ValidationStatus::Valid);
    assert!(outcome.new_entity_ids().is_empty());
    let (door, wall, window) = (
        fixture_record(name, DOOR),
        fixture_record(name, WALL),
        fixture_record(name, WINDOW),
    );
    assert_eq!(
        changed_object_records(&outcome),
        [
            (Path::new(DOOR), Some(door.as_str()), None),
            (Path::new(WALL), Some(wall.as_str()), None),
            (Path::new(WINDOW), Some(window.as_str()), None),
        ]
    );
    assert!(!fixture.path().join("objects/wall-001").exists());
    assert_eq!(object_files(&fixture), Vec::<String>::new());
}

/// The paths of the files below `objects/`.
fn object_files(fixture: &ProjectFixture) -> Vec<String> {
    fixture
        .files()
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| path.starts_with("objects/"))
        .collect()
}

#[test]
fn deleting_a_block_deletes_every_level_in_it_retires_each_id_and_undo_brings_all_back() {
    // A window in the wall, a freeform in the window and a freeform in that, all flat in the
    // folder of the wall (ADR 0022).
    let fixture = fixture_project("valid-wall-nested-subblocks");
    let files_before = fixture.files();
    let before = validate_project_path(fixture.path()).unwrap();
    assert_eq!(diagnostic_tuples(&before), []);

    let outcome = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.report().status(), ValidationStatus::Valid);
    assert_eq!(
        changed_object_records(&outcome)
            .into_iter()
            .map(|(path, _, after)| (path, after))
            .collect::<Vec<_>>(),
        [
            (Path::new("objects/wall-001/freeform-001.json"), None),
            (Path::new("objects/wall-001/freeform-002.json"), None),
            (Path::new(WALL), None),
            (Path::new(WINDOW), None),
        ]
    );
    assert!(!fixture.path().join("objects/wall-001").exists());
    assert_eq!(
        fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
        r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "freeform": 2,
    "wall": 1,
    "window": 1
  }
}
"#
    );

    let undo = outcome.undo().expect("an accepted change can be undone");
    let undone = apply_change(fixture.path(), undo).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(without_id_counters(fixture.files()), files_before);
}

#[test]
fn deleting_a_subblock_in_the_middle_deletes_what_sits_in_it_and_keeps_its_hosts() {
    let fixture = fixture_project("valid-wall-nested-subblocks");

    let outcome = apply_change(fixture.path(), &delete(&["freeform-001"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(object_files(&fixture), [WALL, WINDOW]);
}

#[test]
fn deleting_one_of_a_circle_of_hosts_deletes_the_circle_and_ends() {
    let fixture = fixture_project("invalid-host-cycle");

    let outcome = apply_change(fixture.path(), &delete(&["freeform-002"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        object_files(&fixture),
        ["objects/wall-001/freeform-004.json", WALL]
    );
}

/// „Wand anlegen“ of a 4 m wall on the ground Storey, with the start values of the wall tool.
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

#[test]
fn undo_brings_back_all_three_records_byte_for_byte_with_their_folder_and_no_new_wall_gets_the_deleted_id()
 {
    // The fixture has no id-counters.json, like a project from M1.
    let fixture = fixture_project("valid-wall-hosted-opening");
    let files_before = fixture.files();
    let deleted = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();
    let files_after = fixture.files();
    let undo = deleted.undo().expect("an accepted change can be undone");
    let redo = deleted.redo().expect("an accepted change can be redone");

    let undone = apply_change(fixture.path(), undo).unwrap();

    assert_eq!(undone.status(), ChangeStatus::Accepted);
    assert_eq!(
        without_id_counters(fixture.files()),
        files_before,
        "the wall, its window and its door are back in objects/wall-001/"
    );

    let redone = apply_change(fixture.path(), redo).unwrap();
    assert_eq!(redone.status(), ChangeStatus::Accepted);
    assert_eq!(fixture.files(), files_after);

    let created = apply_change(fixture.path(), &create_wall()).unwrap();
    assert_eq!(created.status(), ChangeStatus::Accepted);
    assert_eq!(created.new_entity_ids(), ["wall-002"]);
}

/// `files` without `id-counters.json`, which Rückgängig never touches.
fn without_id_counters(files: Vec<(String, String)>) -> Vec<(String, String)> {
    files
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect()
}

/// The object record of the minimal valid project's wall, as `wall-NNN` for `number`.
fn minimal_wall(number: u32) -> String {
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json")
        .replace("wall-001", &format!("wall-{number:03}"))
}

#[test]
fn deleting_the_wall_with_the_highest_number_raises_a_counter_below_it_and_leaves_one_above_it() {
    // Without id-counters.json, as in a project from M1.
    let fixture = ProjectFixture::new();
    fixture.write("objects/wall-002/object.json", minimal_wall(2));

    let deleted = apply_change(fixture.path(), &delete(&["wall-002"])).unwrap();

    assert_eq!(deleted.status(), ChangeStatus::Accepted);
    assert_eq!(
        fs::read_to_string(fixture.path().join("id-counters.json")).unwrap(),
        r#"{
  "recordSchemaVersion": 1,
  "type": "idCounters",
  "counters": {
    "wall": 2
  }
}
"#
    );
    let created = apply_change(fixture.path(), &create_wall()).unwrap();
    assert_eq!(created.new_entity_ids(), ["wall-003"]);

    // The counter is at 3 now, above wall-001: deleting it leaves id-counters.json alone.
    let deleted = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();
    assert_eq!(deleted.status(), ChangeStatus::Accepted);
    assert_eq!(
        deleted
            .changed_records()
            .iter()
            .map(ChangedRecord::path)
            .collect::<Vec<_>>(),
        [Path::new("objects/wall-001/object.json")]
    );
}

#[test]
fn a_dimension_on_the_deleted_wall_stays_and_is_warned_as_orphaned() {
    let fixture = fixture_project("valid-view-documentation");
    let views = |fixture: &ProjectFixture| {
        fixture
            .files()
            .into_iter()
            .filter(|(path, _)| path.starts_with("views/"))
            .collect::<Vec<_>>()
    };
    let views_before = views(&fixture);

    let outcome = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.report().status(), ValidationStatus::Valid);
    assert_eq!(
        diagnostic_tuples(outcome.report()),
        [
            (
                ValidationSeverity::Warning,
                Some(Path::new(
                    "views/view-ground-plan/annotations/annotation-wall-dimension.json"
                )),
                Some("annotation-wall-dimension"),
                "annotation annotation-wall-dimension is orphaned: related 3D Object wall-001 is missing",
            ),
            (
                ValidationSeverity::Warning,
                Some(Path::new(
                    "views/view-ground-plan/overrides/override-wall-graphics.json"
                )),
                Some("override-wall-graphics"),
                "view override override-wall-graphics is orphaned: related 3D Object wall-001 is missing",
            ),
        ]
    );
    assert_eq!(views(&fixture), views_before);
    assert!(!fixture.path().join("objects/wall-001").exists());
}

#[test]
fn a_folder_with_another_file_in_it_stays_with_that_file() {
    let fixture = ProjectFixture::new();
    fixture.write("objects/wall-001/notes.txt", "Bestand, nicht abreißen\n");

    let outcome = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(object_files(&fixture), ["objects/wall-001/notes.txt"]);
    assert_eq!(
        fs::read_to_string(fixture.path().join("objects/wall-001/notes.txt")).unwrap(),
        "Bestand, nicht abreißen\n"
    );
}

#[test]
fn deleting_in_a_project_with_a_validation_error_is_allowed_since_only_a_new_error_blocks() {
    // Since #352 a project with an error can be mended by deleting (see `ChangeDescription`).
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/wall-002/object.json",
        minimal_wall(2).replace("\"height\": 2.8,", ""),
    );

    let outcome = apply_change(fixture.path(), &delete(&["wall-001"])).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        diagnostic_tuples(outcome.report()),
        [(
            ValidationSeverity::Error,
            Some(Path::new("objects/wall-002/object.json")),
            Some("wall-002"),
            "wall wall-002 must declare parameters.height",
        )]
    );
    assert!(outcome.undo().is_some());
}

#[test]
fn an_unknown_id_an_empty_list_and_an_id_that_is_no_3d_object_are_invalid_and_nothing_is_written() {
    let cases: [(&[&str], &str); 5] = [
        (
            &["wall-009"],
            "invalid change: cannot delete wall-009: no Project Entity has this ID",
        ),
        (
            &["wall-001", "wall-009"],
            "invalid change: cannot delete wall-009: no Project Entity has this ID",
        ),
        (&[], "invalid change: nothing to delete: no ID given"),
        (
            &["storey-ground"],
            "invalid change: cannot delete storey-ground (Storey): only 3D Objects can be deleted",
        ),
        (
            &["annotation-wall-dimension"],
            "invalid change: cannot delete annotation-wall-dimension (Annotation Object): \
             only 3D Objects can be deleted",
        ),
    ];

    for (ids, message) in cases {
        let fixture = fixture_project("valid-view-documentation");
        let before = fixture.files();

        let error = apply_change(fixture.path(), &delete(ids)).unwrap_err();

        assert!(
            matches!(error, ProjectKernelError::InvalidChange { .. }),
            "{ids:?}: {error:?}"
        );
        assert_eq!(error.to_string(), message, "{ids:?}");
        assert_eq!(fixture.files(), before, "{ids:?}");
    }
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
