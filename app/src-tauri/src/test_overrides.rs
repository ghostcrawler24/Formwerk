//! Replacements for the end-to-end test of the app (Seam D in ADR 0001): two environment
//! variables replace the answer of the folder dialog and the user-local data folder, so the
//! test needs no hand on the native dialog and leaves the user's „Zuletzt verwendet“
//! alone; a third gives the app a fake AI provider that plays a script, a fourth turns on
//! the patch prototype of the AI, a fifth replaces GitHub by a fake, a sixth makes the
//! fake refuse the first Push of „In main mergen“, and a seventh names the source of the
//! update information.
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
//! - `FORMWERK_E2E_GITHUB`: the path of a local bare repository; the app has a fake GitHub,
//!   signed in, with this repository and its issue „#wall-001 zu dünn“ instead of the real
//!   one (#416), see [`crate::fake_github`]. Without it, the app has the real GitHub.
//! - `FORMWERK_E2E_REJECT_MERGE_PUSH`: set (e.g. to `1`) together with `FORMWERK_E2E_GITHUB`,
//!   someone else pushes `main` of the fake's bare repository right before the first Push of
//!   „In main mergen“ in this run (#464, [`TestOverrides::merge_push_hook`]): a commit with the
//!   model as it is, „Fremder Commit auf main“. That Push is refused, the merge runs again on
//!   the new `main` and pushes; libgit2 runs no hooks of a local bare repository, so the
//!   refusal cannot come from the repository itself.
//! - `FORMWERK_E2E_UPDATE_SOURCE`: the address of a `latest.json`, e.g. on `127.0.0.1`; the
//!   app asks it for a new version instead of the address in the configuration (#529, see
//!   [`crate::updates`]). Without it, a debug build never asks.
//!
//! Only a debug build reads them. The app a user gets is a release build; it always asks
//! with the native dialog, keeps its data in the app data folder, has no fake provider, no
//! patch prototype and the real GitHub, and asks only the address of the configuration for a
//! new version, whatever the environment says.

use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// The variable with the folder the folder dialog answers with.
const PICKED_FOLDER_VARIABLE: &str = "FORMWERK_E2E_PICKED_FOLDER";
/// The variable with the folder for user-local data.
const USER_DATA_FOLDER_VARIABLE: &str = "FORMWERK_E2E_USER_DATA_FOLDER";
/// The variable with the script of the fake AI provider.
const AI_SCRIPT_VARIABLE: &str = "FORMWERK_E2E_AI_SCRIPT";
/// The variable that turns on the patch prototype of the AI.
const AI_PATCH_VARIABLE: &str = "FORMWERK_E2E_AI_PATCH";
/// The variable with the bare repository of the fake GitHub.
const GITHUB_VARIABLE: &str = "FORMWERK_E2E_GITHUB";
/// The variable that makes the fake GitHub refuse the first Push of „In main mergen“.
const REJECT_MERGE_PUSH_VARIABLE: &str = "FORMWERK_E2E_REJECT_MERGE_PUSH";
/// The variable with the address of the update information.
const UPDATE_SOURCE_VARIABLE: &str = "FORMWERK_E2E_UPDATE_SOURCE";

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
/// the script of the fake AI provider, whether the patch prototype is on and the repository
/// of the fake GitHub; nothing by default.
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
    /// The local bare repository of the fake GitHub the app then has (#416); `None`: the
    /// real GitHub.
    pub github_repository: Option<PathBuf>,
    /// Whether someone else pushes `main` of [`Self::github_repository`] right before the
    /// first Push of „In main mergen“ (#464), see [`Self::merge_push_hook`].
    pub reject_merge_push: bool,
    /// The address of the update information a debug build asks for a new version (#529);
    /// `None`: it never asks, see [`crate::updates::UpdateSource`].
    pub update_source: Option<String>,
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
            github_repository: folder(GITHUB_VARIABLE),
            reject_merge_push: variable(REJECT_MERGE_PUSH_VARIABLE)
                .is_some_and(|value| !value.is_empty()),
            update_source: variable(UPDATE_SOURCE_VARIABLE)
                .filter(|value| !value.is_empty())
                .map(|value| value.to_string_lossy().into_owned()),
        }
    }

    /// What the app calls between the merge commit of „In main mergen“ and its Push
    /// (`Orchestrator::set_before_merge_push`): with [`Self::reject_merge_push`] and the bare
    /// repository of the fake GitHub, the first call puts a commit of someone else on its
    /// `main`, with the model as it is, so that the first Push is refused (#464); later calls
    /// do nothing. `None` without both.
    pub fn merge_push_hook(&self) -> Option<Arc<dyn Fn() + Send + Sync>> {
        let repository = self
            .github_repository
            .clone()
            .filter(|_| self.reject_merge_push)?;
        let pushed = AtomicBool::new(false);
        Some(Arc::new(move || {
            if !pushed.swap(true, Ordering::SeqCst)
                && let Err(error) = push_of_someone_else(&repository)
            {
                eprintln!("{REJECT_MERGE_PUSH_VARIABLE}: no commit on main: {error}");
            }
        }))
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
        if let Some(repository) = &self.github_repository {
            eprintln!(
                "{GITHUB_VARIABLE}: a fake GitHub with the repository {}",
                repository.display()
            );
        }
        if self.reject_merge_push {
            eprintln!(
                "{REJECT_MERGE_PUSH_VARIABLE}: the first Push of „In main mergen“ is refused"
            );
        }
        if let Some(address) = &self.update_source {
            eprintln!("{UPDATE_SOURCE_VARIABLE}: asks {address} for a new version");
        }
    }
}

/// A commit of someone else on `main` of the bare repository at `repository`, with the tree of
/// its last commit: `main` moved on, and the model stays.
fn push_of_someone_else(repository: &Path) -> Result<(), git2::Error> {
    let bare = git2::Repository::open_bare(repository)?;
    let main = bare.find_reference("refs/heads/main")?.peel_to_commit()?;
    let signature = git2::Signature::now("Jemand anderes", "jemand@example.invalid")?;
    bare.commit(
        Some("refs/heads/main"),
        &signature,
        &signature,
        "Fremder Commit auf main",
        &main.tree()?,
        &[&main],
    )?;
    Ok(())
}
