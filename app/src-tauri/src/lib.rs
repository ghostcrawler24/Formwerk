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
//! The orders to the AI run on threads of their own ([`ai_commands`]) and report their end
//! as an event; the app adds the AI providers to the orchestrator (Claude through
//! `ai-claude`, OpenAI and local servers through `ai-openai`, the only places with network
//! besides `ai-http`, ADR 0008) and keeps their API
//! keys in the keychain of the operating system ([`keyring_store`]).
//!
//! For the end-to-end test, a debug build lets environment variables replace the folder
//! dialog and the user-local data folder and give the app a scripted fake AI provider
//! ([`TestOverrides`]).

use std::sync::{Arc, Mutex};

use ai_claude::ClaudeProvider;
use ai_http::HttpPageFetcher;
use ai_openai::OpenAiProvider;
use ai_provider::ScriptedProvider;
use application_orchestrator::Orchestrator;
use geometry_occt::OpenCascadeEngine;
use specta_typescript::Typescript;
use tauri::Manager;
use tauri_specta::{collect_commands, collect_events};
use version_control_git::GitVersionControl;

mod ai_commands;
mod approval_commands;
mod commands;
mod component_commands;
mod folder_dialog;
mod keyring_store;
mod test_overrides;
mod usage_commands;

use keyring_store::KeyringStore;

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
            let mut orchestrator = Orchestrator::new(
                Box::new(OpenCascadeEngine),
                Box::new(GitVersionControl),
                user_data_folder,
            );
            // The fake first: an order without a provider goes to the first.
            if let Some(script) = &overrides.ai_script {
                let fake = ScriptedProvider::from_file(script)?;
                orchestrator.add_ai_provider("fake", "Fake (Skript)", Arc::new(fake));
            }
            match ClaudeProvider::new() {
                Ok(claude) => orchestrator.add_ai_provider("claude", "Claude", Arc::new(claude)),
                // Without TLS the app still works, only without Claude.
                Err(error) => eprintln!("Formwerk: Claude is not available: {error}"),
            }
            // OpenAI, and a server of the user's that speaks the same (Ollama, LM Studio).
            match (OpenAiProvider::new(), OpenAiProvider::new_local()) {
                (Ok(openai), Ok(local)) => {
                    orchestrator.add_ai_provider("openai", "OpenAI", Arc::new(openai));
                    orchestrator.add_ai_provider(
                        "openai-compatible",
                        "OpenAI-kompatibel (experimentell)",
                        Arc::new(local),
                    );
                }
                (Err(error), _) | (_, Err(error)) => {
                    eprintln!("Formwerk: OpenAI is not available: {error}");
                }
            }
            orchestrator.set_secret_store(Arc::new(KeyringStore));
            // The links attached to an order (#230).
            match HttpPageFetcher::new() {
                Ok(fetcher) => orchestrator.set_page_fetcher(Arc::new(fetcher)),
                Err(error) => eprintln!("Formwerk: links cannot be loaded: {error}"),
            }
            app.manage(Mutex::new(orchestrator));
            app.manage(ai_commands::AiOrders::default());
            specta.mount_events(app);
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

/// Every command and event of `BackendClient`, for the app and for the bindings.
fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .events(collect_events![ai_commands::AiOrderEnded])
        .commands(collect_commands![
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
            component_commands::change_ai_access,
            ai_commands::send_ai_order,
            ai_commands::cancel_ai_order,
            ai_commands::ai_accounts,
            ai_commands::set_ai_key,
            ai_commands::remove_ai_key,
            ai_commands::check_ai_key,
            approval_commands::ai_open_set,
            approval_commands::decide_ai_entries,
            ai_commands::ai_providers,
            ai_commands::set_default_model,
            ai_commands::ai_chat,
            ai_commands::save_ai_chat,
            ai_commands::set_ai_server,
            approval_commands::answer_ai_lock,
            usage_commands::ai_usage,
            usage_commands::ai_prices,
            usage_commands::set_ai_price,
            usage_commands::reset_ai_prices,
        ])
}
