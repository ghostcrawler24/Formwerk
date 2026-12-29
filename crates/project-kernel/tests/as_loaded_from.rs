//! A state made in memory as if loaded from another folder (`ProjectSnapshot::as_loaded_from`),
//! at Seam A: what the state of a commit is made of without writing it to a folder.

use std::path::{Path, PathBuf};

use project_kernel::{IdScheme, ProjectSnapshot, is_project_record, load_project};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str = "objects/wall-001/object.json";

/// `made` is what loading its folder gives.
#[track_caller]
fn assert_loaded(made: &ProjectSnapshot, folder: &Path) {
    let loaded = load_project(folder).unwrap();
    assert_eq!(made.root(), folder);
    assert!(made.has_records_of(&loaded));
    assert_eq!(made.index(), loaded.index());
    assert_eq!(made.objects(), loaded.objects());
    assert!(!made.is_explicitly_main());
}

#[test]
fn the_same_records_in_another_folder_are_the_state_loaded_from_there() {
    let here = ProjectFixture::new();
    let there = ProjectFixture::new();
    let open = load_project(here.path())
        .unwrap()
        .with_id_scheme(IdScheme::Main);

    assert_loaded(&open.as_loaded_from(there.path(), &[]), there.path());
}

#[test]
fn changed_new_and_missing_records_are_those_of_the_other_folder() {
    let here = ProjectFixture::new();
    let there = ProjectFixture::new();
    let wall = std::fs::read_to_string(there.path().join(WALL)).unwrap();
    let lower = wall.replace("2.8", "2.7");
    let new = wall.replace("wall-001", "wall-007");
    there.write(WALL, &lower);
    there.write("objects/wall-007/object.json", &new);
    here.write("objects/wall-008/object.json", "{}");
    let open = load_project(here.path())
        .unwrap()
        .with_id_scheme(IdScheme::Main);

    let made = open.as_loaded_from(
        there.path(),
        &[
            (PathBuf::from(WALL), Some(lower)),
            (PathBuf::from("objects/wall-007/object.json"), Some(new)),
            (PathBuf::from("objects/wall-008/object.json"), None),
        ],
    );

    assert_loaded(&made, there.path());
}

/// By path alone it is the choice loading a folder makes.
#[test]
fn a_file_is_a_project_record_where_loading_reads_it() {
    let paths = [
        "project.json",
        "provenance/ai/2026.jsonl",
        "objects/schema/object.json",
        ".gitignore",
        "notizen.txt",
        "schema/object.json",
        ".cache/derived/wall-001.json",
        "objects/.cache/wall-001.json",
        "objects/.git/wall-001.json",
    ];
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    for path in paths {
        fixture.write(path, "{}");
    }
    let loaded = load_project(fixture.path()).unwrap();

    for path in paths {
        let read = loaded.record(path).is_some();
        assert_eq!(is_project_record(path), read, "{path}");
    }
    assert_eq!(loaded.record_count(), 3);
}
