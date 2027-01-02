//! Formwerk desktop app on Tauri 2: a window with the React UI from `app/` and the Rust
//! side of `BackendClient`.
//!
//! The app is the only place that picks implementations of the traits (ADR 0003): at
//! start it creates [`OpenCascadeEngine`] and [`GitVersionControl`] and hands both to the
//! [`Orchestrator`], together with Tauri's app data folder for user-local data (for the
//! bundle identifier `de.formwerk.desktop`, on Windows `%APPDATA%\de.formwerk.desktop`).
//! The commands in [`commands`] are thin adapters on the orchestrator without knowledge of
//! projects, most of them one line of a macro that also lists every command
//! ([`commands::all`]); the folder dialog is the native one of Tauri's dialog plugin
//! ([`folder_dialog`]). The work on the orchestrator runs on the [`BackendThread`], one
//! command after another and never on the main thread ([`answer`]); how far a long one has come
//! goes to the UI as an event ([`progress_event`]). tauri-specta generates the TypeScript
//! bindings of `BackendClient` from the commands, see [`typescript_bindings`].
//!
//! The orders to the AI run on threads of their own ([`ai_commands`]) and report their end
//! as an event; the app adds the AI providers to the orchestrator (Claude through
//! `ai-claude`, OpenAI and local servers through `ai-openai`, the only places with network
//! besides `ai-http`, ADR 0008) and keeps their API
//! keys in the keychain of the operating system ([`keyring_store`]).
//!
//! The check for a new version ([`updates`]) asks the newest release on GitHub through Tauri's
//! updater plugin, the only network in this crate itself.
//!
//! GitHub (#409) comes
//! through `remote-github` with the Client-ID of Formwerk's OAuth App from the build; its
//! token lies in the same keychain, its commands are in [`github_commands`].
//!
//! For the end-to-end test, a debug build lets environment variables replace the folder
//! dialog and the user-local data folder, give the app a scripted fake AI provider and
//! replace GitHub by a fake ([`TestOverrides`], [`fake_github`]). `FORMWERK_PROFILE=1` turns
//! on the profile log, in every build ([`profile_log`]).

use std::mem;
use std::sync::Arc;

use ai_claude::ClaudeProvider;
use ai_http::HttpPageFetcher;
use ai_openai::OpenAiProvider;
use ai_provider::ScriptedProvider;
use application_orchestrator::{BackendThread, Orchestrator};
use geometry_occt::OpenCascadeEngine;
use remote_github::GithubHost;
use specta_typescript::Typescript;
use tauri::{AppHandle, Manager, RunEvent};
use tauri_specta::collect_events;
use version_control_git::GitVersionControl;

mod ai_commands;
pub mod answer;
pub mod commands;
mod fake_github;
mod folder_dialog;
mod github_commands;
mod keyring_store;
mod off_the_lock;
mod profile_log;
mod progress_event;
mod remote_commands;
mod test_overrides;
pub mod updates;

use keyring_store::KeyringStore;

pub use off_the_lock::OffTheLock;
pub use test_overrides::{Build, TestOverrides};

/// Starts the app and returns when its window is closed.
pub fn run() {
    let specta = specta_builder();
    let overrides = TestOverrides::of_this_build();
    overrides.announce();
    let mut app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        // Only used from Rust (`updates`), so the UI gets no permission for it.
        .plugin(tauri_plugin_updater::Builder::new().build());
    if profile_log::enabled() {
        app = app.plugin(profile_log::webview_plugin());
    }
    app.invoke_handler(commands::with_meshes(specta.invoke_handler()))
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
            // The floor plans shown first, the rest while the user already works (#667).
            orchestrator.set_later_drawing(true);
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
            // GitHub (#409), only with the Client-ID and the Client Secret of Formwerk's OAuth
            // App from the build (#419); without either the sign-in says it is not set up, Push
            // and Fetch go without a token. The end-to-end test has a fake instead (#416).
            if let Some(repository) = &overrides.github_repository {
                fake_github::sign_in(&mut orchestrator, repository)?;
                // The demo of #464 lets someone else push `main` before the first merge Push.
                if let Some(hook) = overrides.merge_push_hook() {
                    orchestrator.set_before_merge_push(hook);
                }
            } else {
                match remote_github::BUILD_CLIENT_ID
                    .zip(remote_github::BUILD_CLIENT_SECRET)
                    .map(|(client_id, client_secret)| GithubHost::new(client_id, client_secret))
                {
                    Some(Ok(github)) => orchestrator.set_remote_host(Arc::new(github)),
                    Some(Err(error)) => eprintln!("Formwerk: GitHub is not available: {error}"),
                    None => eprintln!(
                        "Formwerk: this build has no Client-ID or Client Secret for GitHub"
                    ),
                }
            }
            // The links attached to an order (#230).
            match HttpPageFetcher::new() {
                Ok(fetcher) => orchestrator.set_page_fetcher(Arc::new(fetcher)),
                Err(error) => eprintln!("Formwerk: links cannot be loaded: {error}"),
            }
            progress_event::send_events(&mut orchestrator, app.handle());
            app.manage(BackendThread::start(orchestrator));
            app.manage(ai_commands::AiOrders::default());
            app.manage(OffTheLock::default());
            specta.mount_events(app);
            // For the folder dialog.
            app.manage(overrides);
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Formwerk could not start")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                finish_backend(app);
            }
        });
}

/// Lets the backend finish before the process ends, which happens right after this: the window
/// is closed already, but every command the UI sent still runs to its end, so no change is
/// written by half (#501). The orchestrator stays locked for good, so no step of a command
/// beside the queue, such as a merge commit after a Fetch, begins any more; the network is not
/// waited for.
fn finish_backend(app: &AppHandle) {
    // Missing if the app could not be set up.
    if let Some(backend) = app.try_state::<BackendThread>() {
        mem::forget(backend.finish());
    }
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

/// Every command and event of `BackendClient` but `meshes` ([`commands::with_meshes`]), for the
/// app and for the bindings.
fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .events(collect_events![
            ai_commands::AiOrderEnded,
            progress_event::BackendProgress
        ])
        .commands(commands::all())
}
