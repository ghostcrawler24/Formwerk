//! For the end-to-end test (Seam D in ADR 0001), two environment variables replace the
//! answer of the folder dialog and the user-local data folder, so the test needs no hand on
//! the native dialog and leaves the user's „Zuletzt verwendet“ alone; a third one gives the
//! app the scripted fake AI provider (#217), a fourth turns on the patch prototype of the AI
//! (#289), and a fifth replaces GitHub by a fake with a local bare repository (#416). Only a
//! debug build reads them; the app a user gets (a release build) always asks with the native
//! dialog, keeps its data in Tauri's app data folder, has no fake provider, no patch prototype
//! and the real GitHub, whatever the environment says.
//!
//! The variables are spelled out here, not taken from the crate, because the end-to-end
//! test in `app/e2e/` sets them by these names.

use std::ffi::OsString;
use std::path::PathBuf;

use formwerk_desktop::{Build, TestOverrides};

/// An environment with exactly `variables`, as [`TestOverrides::from_variables`] reads it.
fn environment(variables: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let variables = variables
        .iter()
        .map(|(name, value)| (name.to_string(), OsString::from(value)))
        .collect::<Vec<_>>();
    move |name| {
        variables
            .iter()
            .find(|(variable, _)| variable == name)
            .map(|(_, value)| value.clone())
    }
}

/// The variables, as the end-to-end test sets them.
fn end_to_end_environment() -> impl Fn(&str) -> Option<OsString> {
    environment(&[
        ("FORMWERK_E2E_PICKED_FOLDER", r"C:\e2e\E2E-Projekt"),
        ("FORMWERK_E2E_USER_DATA_FOLDER", r"C:\e2e\user-data"),
        ("FORMWERK_E2E_AI_SCRIPT", r"C:\e2e\ki-skript.json"),
        ("FORMWERK_E2E_AI_PATCH", "1"),
        ("FORMWERK_E2E_GITHUB", r"C:\e2e\remote\Haus.git"),
    ])
}

#[test]
fn in_a_debug_build_the_variables_replace_folder_dialog_and_user_data_folder_and_give_the_fake_ai_the_patch_prototype_and_the_fake_github()
 {
    let overrides = TestOverrides::from_variables(Build::Debug, end_to_end_environment());

    assert_eq!(
        overrides,
        TestOverrides {
            picked_folder: Some(PathBuf::from(r"C:\e2e\E2E-Projekt")),
            user_data_folder: Some(PathBuf::from(r"C:\e2e\user-data")),
            ai_script: Some(PathBuf::from(r"C:\e2e\ki-skript.json")),
            ai_patch: true,
            github_repository: Some(PathBuf::from(r"C:\e2e\remote\Haus.git")),
        }
    );
}

#[test]
fn a_release_build_ignores_the_variables() {
    let overrides = TestOverrides::from_variables(Build::Release, end_to_end_environment());

    assert_eq!(
        overrides,
        TestOverrides {
            picked_folder: None,
            user_data_folder: None,
            ai_script: None,
            ai_patch: false,
            github_repository: None,
        }
    );
}

#[test]
fn without_the_variables_the_dialog_asks_the_data_stays_in_the_app_data_folder_and_no_fake_ai_or_github()
 {
    let unset = TestOverrides::from_variables(Build::Debug, environment(&[]));
    let empty = TestOverrides::from_variables(
        Build::Debug,
        environment(&[
            ("FORMWERK_E2E_PICKED_FOLDER", ""),
            ("FORMWERK_E2E_USER_DATA_FOLDER", ""),
            ("FORMWERK_E2E_AI_SCRIPT", ""),
            ("FORMWERK_E2E_AI_PATCH", ""),
            ("FORMWERK_E2E_GITHUB", ""),
        ]),
    );

    assert_eq!(unset, TestOverrides::default());
    assert_eq!(empty, TestOverrides::default());
}

#[test]
fn only_a_build_with_debug_assertions_reads_the_variables() {
    // `cargo build` and `cargo test` have debug assertions, `cargo build --release` has
    // none; `cargo test --release` checks the release side of this.
    let expected = if cfg!(debug_assertions) {
        Build::Debug
    } else {
        Build::Release
    };

    assert_eq!(Build::CURRENT, expected);
}
