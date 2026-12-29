//! For the end-to-end test (Seam D in ADR 0001), two environment variables replace the
//! answer of the folder dialog and the user-local data folder, so the test needs no hand on
//! the native dialog and leaves the user's „Zuletzt verwendet“ alone; a third one gives the
//! app the scripted fake AI provider (#217), a fourth turns on the patch prototype of the AI
//! (#289), a fifth replaces GitHub by a fake with a local bare repository (#416), and a sixth
//! makes the fake refuse the first Push of „In main mergen“ (#464), and a seventh names the
//! source of the update information (#529). Only a
//! debug build reads them; the app a user gets (a release build) always asks with the native
//! dialog, keeps its data in Tauri's app data folder, has no fake provider, no patch prototype
//! and the real GitHub, whatever the environment says.
//!
//! The variables are spelled out here, not taken from the crate, because the end-to-end
//! test in `app/e2e/` sets them by these names.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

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
        ("FORMWERK_E2E_REJECT_MERGE_PUSH", "1"),
        (
            "FORMWERK_E2E_UPDATE_SOURCE",
            "http://127.0.0.1:8080/latest.json",
        ),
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
            reject_merge_push: true,
            update_source: Some("http://127.0.0.1:8080/latest.json".to_string()),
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
            reject_merge_push: false,
            update_source: None,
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
            ("FORMWERK_E2E_REJECT_MERGE_PUSH", ""),
            ("FORMWERK_E2E_UPDATE_SOURCE", ""),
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

/// With `FORMWERK_E2E_REJECT_MERGE_PUSH`, the hook before the Push of „In main mergen“ puts a
/// commit of someone else on `main` of the fake GitHub's bare repository, once: the first
/// Push is refused, the second goes through (#464, for the demo `demo-m9-3`).
#[test]
fn the_switch_puts_a_commit_of_someone_else_on_main_before_the_first_merge_push_only() {
    let folder = std::env::temp_dir().join(format!("formwerk-reject-push-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let repository = folder.join("Haus.git");
    let bare = git2::Repository::init_bare(&repository).unwrap();
    let signature = git2::Signature::now("Erika", "erika@example.invalid").unwrap();
    let tree = bare.treebuilder(None).unwrap().write().unwrap();
    let first = bare
        .commit(
            Some("refs/heads/main"),
            &signature,
            &signature,
            "Erste Wand",
            &bare.find_tree(tree).unwrap(),
            &[],
        )
        .unwrap();
    let overrides = TestOverrides::from_variables(
        Build::Debug,
        environment(&[
            ("FORMWERK_E2E_GITHUB", &repository.to_string_lossy()),
            ("FORMWERK_E2E_REJECT_MERGE_PUSH", "1"),
        ]),
    );

    let hook = overrides.merge_push_hook().expect("a hook");
    hook();
    let foreign = main_of(&repository);
    hook();

    assert_eq!(main_of(&repository), foreign, "only before the first Push");
    let commit = bare.find_commit(foreign).unwrap();
    assert_eq!(commit.parent_ids().collect::<Vec<_>>(), [first]);
    assert_eq!(commit.tree_id(), tree, "the model stays");
    drop(commit);
    assert!(
        TestOverrides::from_variables(Build::Debug, environment(&[]))
            .merge_push_hook()
            .is_none()
    );
    drop(bare);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The last commit of `main` in the bare repository at `repository`.
fn main_of(repository: &Path) -> git2::Oid {
    git2::Repository::open_bare(repository)
        .unwrap()
        .find_reference("refs/heads/main")
        .unwrap()
        .target()
        .unwrap()
}
