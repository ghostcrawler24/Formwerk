//! The commands that only forward to the orchestrator come from the macro in
//! `src/commands.rs`, one line each. Called as Tauri calls them, with the orchestrator as
//! state of the app, they lock it, run its operation and hand back its result, an error as
//! the `ErrorMessage` of the UI. Everything beyond that is tested at the orchestrator's
//! seam (ADR 0001, Seam B).

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use application_orchestrator::{ErrorMessage, Orchestrator};
use formwerk_desktop::commands;
use geometry_occt::OpenCascadeEngine;
use serde_json::Value;
use tauri::Manager;
use tauri::test::{MockRuntime, mock_app};
use version_control_git::GitVersionControl;

/// A temporary folder with an empty project folder and a user-local data folder, removed on
/// drop.
struct Folders {
    temporary: PathBuf,
}

impl Folders {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let temporary = std::env::temp_dir().join(format!(
            "formwerk-desktop-commands-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(temporary.join("Haus")).expect("the project folder should be created");
        Self { temporary }
    }

    fn project(&self) -> PathBuf {
        self.temporary.join("Haus")
    }

    fn user_data(&self) -> PathBuf {
        self.temporary.join("user-data")
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.temporary);
    }
}

/// An app with the orchestrator as its state, as `run` manages it.
fn app_with_orchestrator(folders: &Folders) -> tauri::App<MockRuntime> {
    let app = mock_app();
    app.manage(Mutex::new(Orchestrator::new(
        Box::new(OpenCascadeEngine),
        Box::new(GitVersionControl),
        folders.user_data(),
    )));
    app
}

#[test]
fn a_command_from_the_macro_hands_back_the_error_of_the_orchestrator_as_error_message() {
    let folders = Folders::new();
    let app = app_with_orchestrator(&folders);

    let state = commands::project_state(app.state());

    assert_eq!(
        state.map(|state| state.name),
        Err(ErrorMessage {
            message: "Es ist kein Projekt geöffnet.".to_string()
        })
    );
}

#[test]
fn commands_from_the_macro_run_the_operations_of_the_orchestrator_one_after_another() {
    let folders = Folders::new();
    let app = app_with_orchestrator(&folders);

    let created = commands::create_project(app.state(), folders.project())
        .expect("the empty folder should become a project");
    let recent = commands::recent_projects(app.state());
    commands::close_project(app.state());
    let after_closing = commands::project_state(app.state());

    assert_eq!(created.name, "Haus");
    assert_eq!(
        recent
            .iter()
            .map(|project| &project.name)
            .collect::<Vec<_>>(),
        ["Haus"]
    );
    assert!(after_closing.is_err());
}

/// Runs [`a_few_commands`] in a process of its own with `FORMWERK_PROFILE` as `profile` and
/// gives the entries of the profile lines on its stderr.
fn profile_of_a_few_commands(profile: Option<&str>) -> Vec<Value> {
    let mut process = Command::new(std::env::current_exe().expect("this test program has a path"));
    process.args(["--exact", "a_few_commands", "--nocapture"]);
    match profile {
        Some(value) => process.env("FORMWERK_PROFILE", value),
        None => process.env_remove("FORMWERK_PROFILE"),
    };
    let output = process.output().expect("this test program should start");
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{output:?}"
    );
    String::from_utf8(output.stderr)
        .expect("the log is UTF-8")
        .lines()
        .filter_map(|line| line.strip_prefix("formwerk-profile "))
        .map(|json| serde_json::from_str(json).expect("a profile line holds JSON"))
        .collect()
}

/// The commands whose profile the tests below read, from the macro and written by hand.
#[test]
fn a_few_commands() {
    let folders = Folders::new();
    let app = app_with_orchestrator(&folders);

    assert_eq!(commands::recent_projects(app.state()), []);
    assert!(commands::project_state(app.state()).is_err());
    assert!(commands::create_project(app.state(), folders.project()).is_ok());
    assert!(commands::change_cad_attributes(app.state(), Vec::new(), None).is_ok());
    commands::close_project(app.state());
}

#[test]
fn with_the_profile_each_command_writes_a_line_with_the_size_of_its_answer() {
    let entries = profile_of_a_few_commands(Some("1"));

    assert_eq!(
        entries
            .iter()
            .map(|entry| entry["action"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "recent_projects",
            "project_state",
            "create_project",
            "change_cad_attributes",
            "close_project"
        ]
    );
    let bytes = |index: usize| entries[index]["answerBytes"].as_u64().unwrap();
    assert_eq!(bytes(0), "[]".len() as u64);
    assert_eq!(
        bytes(1),
        r#"{"message":"Es ist kein Projekt geöffnet."}"#.len() as u64
    );
    assert!(bytes(2) > 500, "a project state is longer: {}", bytes(2));
    assert_eq!(bytes(4), "null".len() as u64);
    let stages = entries[2]["stages"].as_array().unwrap();
    assert_eq!(stages[6]["stage"], "json");
    assert_eq!(stages[6]["count"], 1);
    assert_eq!(stages[4]["count"], 1, "one project state: {stages:?}");
}

#[test]
fn without_the_profile_no_command_writes_a_line() {
    assert_eq!(profile_of_a_few_commands(None), Vec::<Value>::new());
    assert_eq!(profile_of_a_few_commands(Some("0")), Vec::<Value>::new());
}
