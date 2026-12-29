//! The commands that only forward to the orchestrator come from the macro in
//! `src/commands.rs`, one line each. Called as Tauri calls them, with the orchestrator as
//! state of the app, they lock it, run its operation and hand back its result, an error as
//! the `ErrorMessage` of the UI. Everything beyond that is tested at the orchestrator's
//! seam (ADR 0001, Seam B).

use std::fs;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use application_orchestrator::{ErrorMessage, Orchestrator};
use formwerk_desktop::commands;
use geometry_occt::OpenCascadeEngine;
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

#[test]
fn the_app_reports_the_version_of_its_crate() {
    assert_eq!(commands::app_version(), env!("CARGO_PKG_VERSION"));
}

/// Without a version of its own, Tauri gives the app and its installer the one of the crate.
#[test]
fn the_tauri_config_names_no_version_of_its_own() {
    for config in [
        include_str!("../tauri.conf.json"),
        include_str!("../tauri.macos.conf.json"),
        include_str!("../tauri.windows.conf.json"),
    ] {
        assert!(!config.contains("\"version\""), "{config}");
    }
}

/// What the installers promise (#527, #528): Windows without administrator rights and with
/// everything a fresh computer lacks, macOS from version 11 on.
#[test]
fn the_installers_are_configured_as_promised() {
    let windows: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.windows.conf.json")).unwrap();
    let macos: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.macos.conf.json")).unwrap();

    let setup = &windows["bundle"]["windows"];
    assert_eq!(windows["bundle"]["targets"], serde_json::json!(["nsis"]));
    assert_eq!(setup["nsis"]["installMode"], "currentUser");
    assert_eq!(setup["bundleVCRuntime"], true);
    assert_eq!(setup["webviewInstallMode"]["type"], "embedBootstrapper");
    assert_eq!(macos["bundle"]["macOS"]["minimumSystemVersion"], "11.0");
}
