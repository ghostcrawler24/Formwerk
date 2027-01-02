//! [`RecordFiles`] (#500), at Seam A: whether the project folder still holds the records of a
//! state in memory, without loading it, also when a file changed just before or after a look.

use std::fs::{self, File};
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use project_kernel::{ProjectSnapshot, RecordFiles, load_project};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str = "objects/wall-001/object.json";

/// The project loaded from `fixture`, whose files all changed `age` ago.
fn loaded(fixture: &ProjectFixture, age: Duration) -> ProjectSnapshot {
    for (path, _) in fixture.files() {
        set_changed(fixture, &path, SystemTime::now() - age);
    }
    load_project(fixture.path()).unwrap()
}

fn set_changed(fixture: &ProjectFixture, path: &str, time: SystemTime) {
    let file = File::options()
        .write(true)
        .open(fixture.path().join(path))
        .unwrap();
    file.set_modified(time).unwrap();
}

fn changed(fixture: &ProjectFixture, path: &str) -> SystemTime {
    let metadata = fs::metadata(fixture.path().join(path)).unwrap();
    metadata.modified().unwrap()
}

/// Writes the wall 2.7 m high instead of 2.8 m, a text of the same size; gives its text before.
fn lower_wall(fixture: &ProjectFixture) -> String {
    let before = fs::read_to_string(fixture.path().join(WALL)).unwrap();
    let after = before.replace("2.8", "2.7");
    assert_ne!(after, before);
    assert_eq!(after.len(), before.len());
    fixture.write(WALL, after);
    before
}

const LONG_AGO: Duration = Duration::from_secs(3600);

/// After this time without a change a file that was read need not be read again.
const SETTLING: Duration = Duration::from_millis(3200);

#[test]
fn a_changed_a_new_and_a_deleted_file_are_noticed_and_the_text_of_before_is_the_state_again() {
    let fixture = ProjectFixture::new();
    let snapshot = loaded(&fixture, LONG_AGO);
    let mut files = RecordFiles::default();
    assert!(files.hold(&snapshot));
    assert!(files.hold(&snapshot), "nor after the first look");

    let before = lower_wall(&fixture);
    assert!(!files.hold(&snapshot), "a changed file of the same size");
    fixture.write(WALL, &before);
    assert!(files.hold(&snapshot), "written with the same text");

    fixture.write("notes/note-001.json", "{}");
    assert!(!files.hold(&snapshot), "a new file");
    fs::remove_file(fixture.path().join("notes/note-001.json")).unwrap();
    assert!(files.hold(&snapshot));

    fs::rename(
        fixture.path().join(WALL),
        fixture.path().join("objects/wall-001/other.json"),
    )
    .unwrap();
    assert!(!files.hold(&snapshot), "a file under another name");
    fs::remove_file(fixture.path().join("objects/wall-001/other.json")).unwrap();
    assert!(!files.hold(&snapshot), "a deleted file");
}

/// The time of a file system is coarse: two writes shortly after each other may leave the same
/// one. So a file changed just before a look is read again at the next one.
#[test]
fn a_second_change_with_the_same_size_and_time_is_noticed() {
    let fixture = ProjectFixture::new();
    let snapshot = loaded(&fixture, Duration::ZERO);
    let mut files = RecordFiles::default();
    assert!(files.hold(&snapshot));
    let time = changed(&fixture, WALL);

    lower_wall(&fixture);
    set_changed(&fixture, WALL, time);

    assert!(!files.hold(&snapshot));
}

/// What is remembered of a file says nothing of a state: the same files are looked at for
/// another state.
#[test]
fn a_state_the_folder_no_longer_holds_is_told_from_the_one_it_holds() {
    let fixture = ProjectFixture::new();
    let before = loaded(&fixture, LONG_AGO);
    lower_wall(&fixture);
    let after = loaded(&fixture, LONG_AGO);
    let mut files = RecordFiles::default();

    for _ in 0..2 {
        assert!(files.hold(&after));
        assert!(!files.hold(&before));
    }
}

/// Files that are no Project Records do not count, as for loading.
#[test]
fn other_files_and_the_skipped_folders_change_nothing() {
    let fixture = ProjectFixture::new();
    let snapshot = loaded(&fixture, LONG_AGO);
    let mut files = RecordFiles::default();
    assert!(files.hold(&snapshot));

    fixture.write("notizen.txt", "Fenster prüfen");
    fixture.write(".cache/derived.json", "{}");
    fixture.write("schema/wall.json", "{}");

    assert!(files.hold(&snapshot));
}

#[test]
fn after_forgetting_every_file_is_read() {
    let fixture = ProjectFixture::new();
    let snapshot = loaded(&fixture, LONG_AGO);
    sleep(SETTLING);
    let mut files = RecordFiles::default();
    assert!(files.hold(&snapshot));
    assert_eq!(files.load(&snapshot).unwrap().files_read(), 0);

    files.forget();

    let read = files.load(&snapshot).unwrap().files_read();
    assert_eq!(read, snapshot.record_count());
}

#[test]
fn a_folder_that_is_gone_or_a_file_that_cannot_be_read_as_text_does_not_hold_the_state() {
    let fixture = ProjectFixture::new();
    let snapshot = loaded(&fixture, LONG_AGO);
    let mut files = RecordFiles::default();
    fixture.write(WALL, [0xff, 0xfe]);
    assert!(!files.hold(&snapshot));

    fs::remove_dir_all(fixture.path()).unwrap();
    assert!(!files.hold(&snapshot));
    fs::create_dir(fixture.path()).unwrap();
}
