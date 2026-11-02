//! Replacements for the end-to-end test of the app (Seam D in ADR 0001): two environment
//! variables replace the answer of the folder dialog and the user-local data folder, so the
//! test needs no hand on the native dialog and leaves the user's „Zuletzt verwendet“
//! alone; a third gives the app a fake AI provider that plays a script, and a fourth turns
//! on the patch prototype of the AI.
//!
//! - `FORMWERK_E2E_PICKED_FOLDER`: every folder dialog answers with this folder, without
//!   showing itself (applied in [`crate::folder_dialog`]).
//! - `FORMWERK_E2E_USER_DATA_FOLDER`: user-local data, such as the recently used projects,
//!   lives here instead of in Tauri's app data folder.
//! - `FORMWERK_E2E_AI_SCRIPT`: the app has the scripted fake AI provider („Fake (Skript)“)
//!   with the script in this file, see `ai_provider::ScriptedProvider` (#217). Without it,
//!   the app has no fake provider.
//! - `FORMWERK_E2E_AI_PATCH`: set (e.g. to `1`), the AI also gets the tool `propose_patch`
//!   of the patch prototype (#289), see `Orchestrator::set_ai_patch_prototype`.
//!
//! Only a debug build reads them. The app a user gets is a release build; it always asks
//! with the native dialog, keeps its data in the app data folder, has no fake provider and
//! no patch prototype, whatever the environment says.

use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

/// The variable with the folder the folder dialog answers with.
const PICKED_FOLDER_VARIABLE: &str = "FORMWERK_E2E_PICKED_FOLDER";
/// The variable with the folder for user-local data.
const USER_DATA_FOLDER_VARIABLE: &str = "FORMWERK_E2E_USER_DATA_FOLDER";
/// The variable with the script of the fake AI provider.
const AI_SCRIPT_VARIABLE: &str = "FORMWERK_E2E_AI_SCRIPT";
/// The variable that turns on the patch prototype of the AI.
const AI_PATCH_VARIABLE: &str = "FORMWERK_E2E_AI_PATCH";

/// The kind of build of a program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Build {
    /// With debug assertions: `cargo build`, `cargo run`, `cargo test`.
    Debug,
    /// Without: `cargo build --release`, the app users get.
    Release,
}

impl Build {
    /// The build of this program.
    pub const CURRENT: Build = if cfg!(debug_assertions) {
        Build::Debug
    } else {
        Build::Release
    };
}

/// What replaces the folder dialog and the user-local data folder in this run of the app,
/// the script of the fake AI provider and whether the patch prototype is on; nothing by
/// default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TestOverrides {
    /// The folder every folder dialog answers with, without asking; `None`: the native
    /// dialog asks the user.
    pub picked_folder: Option<PathBuf>,
    /// The folder for user-local data; `None`: Tauri's app data folder.
    pub user_data_folder: Option<PathBuf>,
    /// The script of the fake AI provider the app then has; `None`: no fake provider.
    pub ai_script: Option<PathBuf>,
    /// Whether the AI has the patch prototype `propose_patch` (#289).
    pub ai_patch: bool,
}

impl TestOverrides {
    /// The replacements of this program: from its environment in a debug build, none in a
    /// release build.
    pub fn of_this_build() -> Self {
        Self::from_variables(Build::CURRENT, |name| env::var_os(name))
    }

    /// The replacements the environment `variable` (the value of a variable by its name)
    /// asks for in a program of the kind `build`. A release build gets none, whatever the
    /// variables say. An empty variable counts as unset.
    pub fn from_variables(build: Build, variable: impl Fn(&str) -> Option<OsString>) -> Self {
        if build == Build::Release {
            return Self::default();
        }
        let folder = |name: &str| {
            variable(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Self {
            picked_folder: folder(PICKED_FOLDER_VARIABLE),
            user_data_folder: folder(USER_DATA_FOLDER_VARIABLE),
            ai_script: folder(AI_SCRIPT_VARIABLE),
            ai_patch: variable(AI_PATCH_VARIABLE).is_some_and(|value| !value.is_empty()),
        }
    }

    /// Tells on the console (debug builds have one) which replacements are on, so a run
    /// with them is no surprise.
    pub(crate) fn announce(&self) {
        if let Some(folder) = &self.picked_folder {
            eprintln!(
                "{PICKED_FOLDER_VARIABLE}: every folder dialog answers {} without asking",
                folder.display()
            );
        }
        if let Some(folder) = &self.user_data_folder {
            eprintln!(
                "{USER_DATA_FOLDER_VARIABLE}: user-local data lives in {}",
                folder.display()
            );
        }
        if let Some(script) = &self.ai_script {
            eprintln!(
                "{AI_SCRIPT_VARIABLE}: the fake AI provider plays {}",
                script.display()
            );
        }
        if self.ai_patch {
            eprintln!("{AI_PATCH_VARIABLE}: the AI has the patch prototype propose_patch");
        }
    }
}
