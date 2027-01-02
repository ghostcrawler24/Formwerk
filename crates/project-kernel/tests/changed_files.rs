//! Loading only the files that changed ([`RecordFiles::load`], #630), at Seam A: whatever is
//! done to the project folder by hand, the state is the one [`load_project`] gives, and it is
//! known which records changed and how many files were read.
//!
//! A file that was read need not be read again once it is a while without a change, so most of
//! these tests wait for that; otherwise every file would be read and nothing tested.

use std::fs::{self, File};
use std::path::PathBuf;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use project_kernel::{LoadedRecords, ProjectSnapshot, RecordFiles, load_project};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str = "objects/wall-001/object.json";
/// A new project has these records beside its walls and notes.
const OTHER_RECORDS: usize = 3;

/// Waits until the files that are there need not be read again once they were.
fn settle() {
    sleep(Duration::from_millis(3200));
}

/// The state of the folder after `before`, which must be the one a full load gives.
#[track_caller]
fn load(files: &mut RecordFiles, before: &ProjectSnapshot) -> LoadedRecords {
    let loaded = files.load(before).unwrap();
    assert_as_on_disk(loaded.snapshot());
    loaded
}

#[track_caller]
fn assert_as_on_disk(snapshot: &ProjectSnapshot) {
    let on_disk = load_project(snapshot.root()).unwrap();
    assert_eq!(texts(snapshot), texts(&on_disk));
    assert_eq!(snapshot.index(), on_disk.index());
    assert_eq!(
        format!("{:?}{:?}", snapshot.objects(), snapshot.notes()),
        format!("{:?}{:?}", on_disk.objects(), on_disk.notes())
    );
}

fn texts(snapshot: &ProjectSnapshot) -> Vec<(PathBuf, String)> {
    snapshot
        .records()
        .iter()
        .map(|record| {
            let path = record.relative_path().to_path_buf();
            (path, record.text().to_string())
        })
        .collect()
}

fn paths(loaded: &LoadedRecords) -> Vec<String> {
    loaded
        .changed()
        .iter()
        .map(|path| path.display().to_string())
        .collect()
}

/// The text of a wall whose height ends in `digit`: all have the same size.
fn wall_text(digit: u32) -> String {
    assert!(digit < 10);
    let wall = include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");
    let text = wall.replace("2.8", &format!("2.{digit}"));
    assert!(digit == 8 || text != wall);
    text
}

fn set_time(fixture: &ProjectFixture, path: &str, time: SystemTime) {
    let file = File::options()
        .write(true)
        .open(fixture.path().join(path))
        .unwrap();
    file.set_modified(time).unwrap();
}

fn rename(fixture: &ProjectFixture, from: &str, to: &str) {
    fs::rename(fixture.path().join(from), fixture.path().join(to)).unwrap();
}

/// The project in `fixture` once its files need not be read again, and what is known of them.
fn settled(fixture: &ProjectFixture) -> (RecordFiles, ProjectSnapshot) {
    settle();
    let mut files = RecordFiles::default();
    let all = files.load_all(fixture.path()).unwrap();
    assert_eq!(all.files_read(), all.snapshot().record_count());
    let snapshot = all.into_snapshot();
    let again = load(&mut files, &snapshot);
    assert_eq!((again.files_read(), paths(&again)), (0, Vec::new()));
    (files, snapshot)
}

#[test]
fn only_a_changed_a_new_and_a_renamed_file_are_read_and_the_changed_records_are_named() {
    let fixture = ProjectFixture::new();
    for name in ["wall-002", "wall-003"] {
        fixture.write(&format!("objects/{name}/object.json"), wall_text(8));
    }
    let (mut files, before) = settled(&fixture);

    // Of the same size.
    fixture.write(WALL, wall_text(7));
    let changed = load(&mut files, &before);
    assert_eq!(paths(&changed), [WALL]);
    assert_eq!(changed.files_read(), 1);

    settle();
    let before = load(&mut files, changed.snapshot()).into_snapshot();
    fixture.write("notes/note-001.json", "{}");
    let new = load(&mut files, &before);
    assert_eq!(paths(&new), ["notes/note-001.json"]);
    assert_eq!(new.files_read(), 1);

    settle();
    let before = load(&mut files, new.snapshot()).into_snapshot();
    fs::remove_file(fixture.path().join("notes/note-001.json")).unwrap();
    let gone = load(&mut files, &before);
    assert_eq!(paths(&gone), ["notes/note-001.json"]);
    assert_eq!(gone.files_read(), 0);

    rename(&fixture, "objects/wall-002", "objects/wall-004");
    let renamed = load(&mut files, gone.snapshot());
    assert_eq!(
        paths(&renamed),
        [
            "objects/wall-002/object.json",
            "objects/wall-004/object.json"
        ]
    );
    assert_eq!(renamed.files_read(), 1);

    // Written again as it was: read, but no change.
    fixture.write(WALL, wall_text(7));
    let same = load(&mut files, renamed.snapshot());
    assert_eq!(paths(&same), [""; 0]);
}

/// The time of a file system is coarse: a change right after a load may leave size and time as
/// the load saw them.
#[test]
fn a_change_right_after_a_load_is_noticed() {
    let fixture = ProjectFixture::new();
    let mut files = RecordFiles::default();
    let mut before = files.load_all(fixture.path()).unwrap().into_snapshot();
    for step in 0..200 {
        fixture.write(WALL, wall_text(step % 8));
        let loaded = files.load(&before).unwrap();
        assert_eq!(
            loaded.snapshot().record(WALL).unwrap().text(),
            wall_text(step % 8),
            "step {step}"
        );
        assert_eq!(paths(&loaded), [WALL], "step {step}");
        before = loaded.into_snapshot();
    }
    assert_as_on_disk(&before);
}

/// Copying and unpacking keep the time of the original, and some tools set it back.
#[test]
fn a_change_that_leaves_size_and_time_of_the_last_write_is_noticed() {
    let fixture = ProjectFixture::new();
    let time = SystemTime::now() - Duration::from_secs(3600);
    set_time(&fixture, WALL, time);
    let (mut files, before) = settled(&fixture);

    fixture.write(WALL, wall_text(7));
    set_time(&fixture, WALL, time);

    assert_eq!(paths(&load(&mut files, &before)), [WALL]);
}

/// Files unpacked together have the same time; walls often have the same size too.
#[test]
fn files_of_the_same_size_and_time_that_change_places_are_noticed() {
    let fixture = ProjectFixture::new();
    let time = SystemTime::now() - Duration::from_secs(3600);
    let walls = [WALL, "objects/wall-002/object.json"];
    let notes = ["notes/note-001.json", "notes/note-002.json"];
    for (digit, path) in (1..).zip(walls.into_iter().chain(notes)) {
        fixture.write(path, wall_text(digit));
        set_time(&fixture, path, time);
    }
    let (mut files, before) = settled(&fixture);

    // The folders of the walls, so nothing is done to the files themselves.
    for [first, second] in [["objects/wall-001", "objects/wall-002"], notes] {
        rename(&fixture, first, "changing-places");
        rename(&fixture, second, first);
        rename(&fixture, "changing-places", second);
    }

    let loaded = load(&mut files, &before);
    assert_eq!(paths(&loaded), [notes, walls].concat());
}

/// A folder keeps size and time of a file on Windows, but not those of a write that reached the
/// file through another name.
#[test]
fn a_change_through_a_hard_link_elsewhere_is_noticed() {
    let fixture = ProjectFixture::new();
    fixture.write("sicherung/wand.txt", "");
    let link = fixture.path().join("sicherung/wand.txt");
    fs::remove_file(&link).unwrap();
    fs::hard_link(fixture.path().join(WALL), &link).unwrap();
    let (mut files, before) = settled(&fixture);

    fs::write(&link, wall_text(7)).unwrap();

    assert_eq!(paths(&load(&mut files, &before)), [WALL]);
}

/// The stamp of a link stays when the file it leads to changes.
#[cfg(unix)]
#[test]
fn a_linked_file_is_always_read() {
    let fixture = ProjectFixture::new();
    fixture.write("vorlage.txt", wall_text(8));
    fs::remove_file(fixture.path().join(WALL)).unwrap();
    let target = fixture.path().join("vorlage.txt");
    std::os::unix::fs::symlink(&target, fixture.path().join(WALL)).unwrap();
    settle();
    let mut files = RecordFiles::default();
    let before = files.load_all(fixture.path()).unwrap().into_snapshot();

    fs::write(&target, wall_text(7)).unwrap();

    assert_eq!(paths(&load(&mut files, &before)), [WALL]);
}

/// What is known of the files of one folder says nothing of those of another, nor of a state
/// that has other records than the folder.
#[test]
fn another_folder_and_another_state_are_loaded_right() {
    let fixture = ProjectFixture::new();
    let copy = ProjectFixture::new();
    copy.write(WALL, wall_text(7));
    let (mut files, snapshot) = settled(&fixture);

    let other = load(&mut files, &ProjectSnapshot::empty(copy.path()));
    assert_eq!(other.files_read(), OTHER_RECORDS + 1);
    let back = load(&mut files, &snapshot);
    assert_eq!(back.files_read(), OTHER_RECORDS + 1);
    assert_eq!(paths(&back), [""; 0]);

    let changed = other.snapshot().as_loaded_from(fixture.path(), &[]);
    let loaded = load(&mut files, &changed);
    assert_eq!(
        (loaded.files_read(), paths(&loaded)),
        (1, vec![WALL.into()])
    );
}

#[test]
fn a_file_or_folder_that_cannot_be_read_gives_the_error_of_a_full_load() {
    let fixture = ProjectFixture::new();
    let mut files = RecordFiles::default();
    let before = files.load_all(fixture.path()).unwrap().into_snapshot();
    let error = |files: &mut RecordFiles| files.load(&before).unwrap_err().to_string();
    let full = || load_project(fixture.path()).unwrap_err().to_string();

    fixture.write(WALL, [0xff, 0xfe]);
    assert_eq!(error(&mut files), full());
    fixture.write(WALL, wall_text(7));
    assert_eq!(paths(&load(&mut files, &before)), [WALL]);

    fs::remove_dir_all(fixture.path()).unwrap();
    assert_eq!(error(&mut files), full());
    fs::create_dir(fixture.path()).unwrap();
}

/// A number below `end` of a fixed sequence.
fn next(state: &mut u32, end: u32) -> u32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 16) % end
}

/// Many edits by hand in a project large enough to be looked at by several threads, one after
/// the other and with pauses, in which files stop to be read again.
#[test]
fn after_any_sequence_of_edits_the_state_is_the_one_of_a_full_load() {
    let fixture = ProjectFixture::new();
    let wall = |number: u32| format!("objects/wall-{number:03}/object.json");
    for number in 1..=150 {
        fixture.write(&wall(number), wall_text(number % 10));
    }
    let (mut files, mut before) = settled(&fixture);
    let mut random = 1;
    for round in 0..4 {
        let mut read = 0;
        for _ in 0..40 {
            let [first, second] = [(); 2].map(|()| wall(1 + next(&mut random, 150)));
            let is_there = |path: &str| fixture.path().join(path).exists();
            match next(&mut random, 5) {
                0 if is_there(&first) => fs::remove_file(fixture.path().join(&first)).unwrap(),
                1 if is_there(&first) => rename(&fixture, &first, &second),
                2 if is_there(&first) && first != second => {
                    let [from, to] = [&first, &second].map(|path| fixture.path().join(path));
                    fs::copy(from, to).unwrap();
                }
                _ => fixture.write(&first, wall_text(next(&mut random, 10))),
            }
            let loaded = load(&mut files, &before);
            read += loaded.files_read();
            before = loaded.into_snapshot();
        }
        let all = 40 * before.record_count();
        assert!(read < all / 2, "round {round} read {read} of {all}");
        settle();
    }
}
