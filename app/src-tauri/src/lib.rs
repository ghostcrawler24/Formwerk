//! Formwerk desktop app on Tauri 2: a window with the React UI from `app/` and the Rust
//! side of `BackendClient`.
//!
//! The app is the only place that picks implementations of the traits (ADR 0003): at
//! start it creates [`OpenCascadeEngine`] and [`GitVersionControl`] and hands both to the
//! [`Orchestrator`], together with Tauri's app data folder for user-local data (for the
//! bundle identifier `de.formwerk.desktop`, on Windows `%APPDATA%\de.formwerk.desktop`).
//! The commands in [`commands`] are thin adapters on the orchestrator without knowledge of
//! projects; the folder dialog is the native one of Tauri's dialog plugin
//! ([`folder_dialog`]). tauri-specta generates the TypeScript bindings of `BackendClient`
//! from the commands, see [`typescript_bindings`].
//!
//! For the end-to-end test, a debug build lets environment variables replace the folder
//! dialog and the user-local data folder ([`TestOverrides`]).

use std::sync::Mutex;

use application_orchestrator::Orchestrator;
use geometry_occt::OpenCascadeEngine;
use specta_typescript::Typescript;
use tauri::Manager;
use tauri_specta::collect_commands;
use version_control_git::GitVersionControl;

mod commands;
mod component_commands;
mod folder_dialog;
mod test_overrides;

pub use test_overrides::{Build, TestOverrides};

/// Starts the app and returns when its window is closed.
pub fn run() {
    let specta = specta_builder();
    let overrides = TestOverrides::of_this_build();
    overrides.announce();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(specta.invoke_handler())
        .setup(move |app| {
            let user_data_folder = match &overrides.user_data_folder {
                Some(folder) => folder.clone(),
                None => app.path().app_data_dir()?,
            };
            let orchestrator = Orchestrator::new(
                Box::new(OpenCascadeEngine),
                Box::new(GitVersionControl),
                user_data_folder,
            );
            app.manage(Mutex::new(orchestrator));
            // For the folder dialog.
            app.manage(overrides);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Formwerk could not start");
}

/// The TypeScript bindings of `BackendClient`: the types and commands the UI calls through
/// Tauri, as checked in at `app/src/backend/bindings.ts`.
pub fn typescript_bindings() -> Result<String, specta_typescript::ExportError> {
    specta_builder().export_str(Typescript::default().header(BINDINGS_HEADER))
}

/// Header of the generated bindings. tauri-specta's helpers at the end of the file import
/// and declare things that not every set of commands uses, which the strict compiler
/// options of the UI would reject.
const BINDINGS_HEADER: &str = "// @ts-nocheck
// Generated from the commands of the desktop app (app/src-tauri) by tauri-specta;
// app/src-tauri/tests/bindings.rs fails when this file is out of date.";

/// Every command of `BackendClient`, for the app and for the bindings.
fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new().commands(collect_commands![
        commands::recent_projects,
        commands::pick_folder,
        commands::create_project,
        commands::open_project,
        commands::close_project,
        commands::project_state,
        commands::create_wall,
        commands::move_objects,
        commands::move_corner,
        commands::split_wall,
        commands::parameter_list,
        commands::object_parameters,
        commands::change_object_parameters,
        commands::project_settings,
        commands::change_project_settings,
        commands::tool_presets,
        commands::save_tool_presets,
        commands::cad_attributes,
        commands::change_cad_attributes,
        commands::undo,
        commands::redo,
        commands::delete_objects,
        commands::join_corners,
        commands::model_commit,
        commands::change_storeys,
        commands::switch_reference_sides,
        commands::offset_wall,
        commands::move_to_storeys,
        commands::spray_tool_presets,
        commands::select_by_criteria,
        commands::transform_objects,
        commands::create_walls,
        commands::trim_wall,
        commands::split_objects,
        commands::curve_wall,
        commands::adjust_walls,
        commands::multiply_objects,
        commands::choose_plan_pen_set,
        commands::has_saved_tool_presets,
        component_commands::component_list,
    ])
}
