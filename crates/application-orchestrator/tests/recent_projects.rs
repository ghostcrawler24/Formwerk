//! The list of recently used projects in the user-local folder, at Seam B (ADR 0001).

use std::fs;
use std::path::PathBuf;

use application_orchestrator::{Orchestrator, OrchestratorError};

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator};

#[test]
fn recently_used_projects_list_the_last_opened_first_and_every_folder_once() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let [haus, garage, atelier] = ["Haus", "Garage", "Atelier"].map(ProjectFixture::empty_folder);
    for folder in [&haus, &garage, &atelier] {
        orchestrator.create_project(folder.path()).unwrap();
    }

    orchestrator.open_project(haus.path()).unwrap();

    assert_eq!(
        entries(&orchestrator),
        [
            (haus.path().to_path_buf(), "Haus".to_string()),
            (atelier.path().to_path_buf(), "Atelier".to_string()),
            (garage.path().to_path_buf(), "Garage".to_string()),
        ]
    );
    for entry in orchestrator.recent_projects() {
        assert_is_utc_timestamp(&entry.last_opened);
    }
}

#[test]
fn recently_used_projects_keep_the_ten_last_opened() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let folders: Vec<ProjectFixture> = (1..=11)
        .map(|number| ProjectFixture::empty_folder(&format!("Projekt {number:02}")))
        .collect();
    for folder in &folders {
        orchestrator.create_project(folder.path()).unwrap();
    }

    assert_eq!(
        entries(&orchestrator)
            .into_iter()
            .map(|(_, name)| name)
            .collect::<Vec<_>>(),
        (2..=11)
            .rev()
            .map(|number| format!("Projekt {number:02}"))
            .collect::<Vec<_>>()
    );
}

#[test]
fn opening_a_recently_used_project_whose_folder_is_gone_reports_it_and_drops_the_entry() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let [haus, garage] = ["Haus", "Garage"].map(ProjectFixture::empty_folder);
    orchestrator.create_project(haus.path()).unwrap();
    orchestrator.create_project(garage.path()).unwrap();
    fs::remove_dir_all(haus.path()).unwrap();

    let error = orchestrator
        .open_project(haus.path())
        .expect_err("a deleted folder cannot be opened");

    assert_eq!(
        error,
        OrchestratorError::FolderMissing {
            folder: haus.path().to_path_buf()
        }
    );
    assert_eq!(
        error.to_string(),
        format!("Der Ordner „{}“ existiert nicht.", haus.path().display())
    );
    assert_eq!(
        entries(&orchestrator),
        [(garage.path().to_path_buf(), "Garage".to_string())]
    );
    assert_eq!(
        orchestrator.project_state().map(|state| state.name),
        Ok("Garage".to_string()),
        "the open project stays open"
    );
}

#[test]
fn an_unreadable_list_gives_no_recently_used_projects_and_is_replaced_on_the_next_opening() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let [haus, garage] = ["Haus", "Garage"].map(ProjectFixture::empty_folder);
    orchestrator.create_project(haus.path()).unwrap();
    for entry in fs::read_dir(user_data.path()).expect("the list lies in the user-local folder") {
        fs::write(entry.unwrap().path(), "{ \"recentProjects\": [ kaputt").unwrap();
    }

    assert_eq!(orchestrator.recent_projects(), []);

    orchestrator.create_project(garage.path()).unwrap();
    assert_eq!(
        entries(&orchestrator),
        [(garage.path().to_path_buf(), "Garage".to_string())]
    );
}

/// Folder and name of every recently used project, in list order.
fn entries(orchestrator: &Orchestrator) -> Vec<(PathBuf, String)> {
    orchestrator
        .recent_projects()
        .into_iter()
        .map(|entry| (entry.folder, entry.name))
        .collect()
}

/// `timestamp` is RFC 3339 in UTC with whole seconds, like `2026-10-18T09:30:00Z`, and
/// not before this code was written.
fn assert_is_utc_timestamp(timestamp: &str) {
    let digits_at = [0, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18];
    let bytes = timestamp.as_bytes();
    assert!(
        bytes.len() == 20
            && digits_at.iter().all(|&index| bytes[index].is_ascii_digit())
            && [
                (4, b'-'),
                (7, b'-'),
                (10, b'T'),
                (13, b':'),
                (16, b':'),
                (19, b'Z')
            ]
            .iter()
            .all(|&(index, separator)| bytes[index] == separator),
        "{timestamp} should look like 2026-10-18T09:30:00Z"
    );
    assert!(
        timestamp >= "2026-10-18T00:00:00Z",
        "{timestamp} should be now"
    );
}
