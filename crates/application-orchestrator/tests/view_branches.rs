//! The Model Branch each view stands on, kept in the user-local folder (#585), at Seam B
//! (ADR 0001).

use std::collections::BTreeMap;
use std::fs;

use application_orchestrator::Orchestrator;
use git2::{BranchType, Repository, StatusOptions};

mod support;
use support::{ProjectFixture, UserDataFolder, orchestrator, set_test_author};

#[test]
fn the_branch_of_a_view_survives_a_restart_and_leaves_the_project_as_it_is() {
    let user_data = UserDataFolder::new();
    let mut first = orchestrator(&user_data);
    let haus = project_with_branches(&mut first, "Haus", &["variante", "skizze"]);
    assert_eq!(first.view_branches(), BTreeMap::new());

    first.remember_view_branch("view-001", "variante");
    first.remember_view_branch("view-001", "skizze");
    first.remember_view_branch("view-001", "variante");
    first.remember_view_branch("3d", "variante");
    first.close_project();
    drop(first);

    let mut restarted = orchestrator(&user_data);
    restarted.open_project(haus.path()).unwrap();

    assert_eq!(
        restarted.view_branches(),
        choices(&[("3d", &["variante"]), ("view-001", &["variante", "skizze"])])
    );
    assert!(user_data.path().join("view-branches.json").is_file());
    assert_eq!(changed_files(&haus), Vec::<String>::new());

    restarted.forget_view_branch("view-001", "variante");
    restarted.forget_view_branch("3d", "variante");

    assert_eq!(
        restarted.view_branches(),
        choices(&[("view-001", &["skizze"])])
    );
}

#[test]
fn a_deleted_branch_drops_out_of_the_choices_without_a_word() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let haus = project_with_branches(&mut orchestrator, "Haus", &["variante", "skizze"]);
    orchestrator.remember_view_branch("view-001", "variante");
    orchestrator.remember_view_branch("view-001", "skizze");
    orchestrator.remember_view_branch("3d", "skizze");

    // Deleted in the app: gone, and a new branch of the same name is not taken for it.
    orchestrator.delete_branch("variante").unwrap();
    orchestrator.create_branch("variante", None).unwrap();

    assert_eq!(
        orchestrator.view_branches(),
        choices(&[("3d", &["skizze"]), ("view-001", &["skizze"])])
    );

    // Deleted beside the app, e.g. with Git on the command line.
    Repository::open(haus.path())
        .unwrap()
        .find_branch("skizze", BranchType::Local)
        .unwrap()
        .delete()
        .unwrap();

    assert_eq!(orchestrator.view_branches(), BTreeMap::new());
    let file = fs::read_to_string(user_data.path().join("view-branches.json")).unwrap();
    assert!(!file.contains("skizze"), "the entry is dropped: {file}");
}

#[test]
fn two_projects_with_the_same_view_id_keep_their_own_choices() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let haus = project_with_branches(&mut orchestrator, "Haus", &["variante"]);
    orchestrator.remember_view_branch("view-001", "variante");
    let garage = project_with_branches(&mut orchestrator, "Garage", &["skizze"]);
    assert_eq!(orchestrator.view_branches(), BTreeMap::new());
    orchestrator.remember_view_branch("view-001", "skizze");

    orchestrator.open_project(haus.path()).unwrap();
    assert_eq!(
        orchestrator.view_branches(),
        choices(&[("view-001", &["variante"])])
    );
    orchestrator.open_project(garage.path()).unwrap();
    assert_eq!(
        orchestrator.view_branches(),
        choices(&[("view-001", &["skizze"])])
    );
}

#[test]
fn an_unreadable_file_does_not_stop_the_opening_and_is_replaced_by_the_next_choice() {
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    let haus = project_with_branches(&mut orchestrator, "Haus", &["variante"]);
    orchestrator.close_project();
    fs::write(user_data.path().join("view-branches.json"), "{ kaputt").unwrap();

    orchestrator.open_project(haus.path()).unwrap();
    assert_eq!(orchestrator.view_branches(), BTreeMap::new());

    orchestrator.remember_view_branch("view-001", "variante");
    assert_eq!(
        orchestrator.view_branches(),
        choices(&[("view-001", &["variante"])])
    );
}

/// A new project in a folder `name` with one Model Commit and the branches `branches`, open on
/// `main`.
fn project_with_branches(
    orchestrator: &mut Orchestrator,
    name: &str,
    branches: &[&str],
) -> ProjectFixture {
    let project = ProjectFixture::empty_folder(name);
    orchestrator.create_project(project.path()).unwrap();
    set_test_author(project.path());
    orchestrator.model_commit("Projekt angelegt", "").unwrap();
    for branch in branches {
        orchestrator.create_branch(branch, None).unwrap();
        orchestrator.switch_branch("main", None).unwrap();
    }
    project
}

fn choices(entries: &[(&str, &[&str])]) -> BTreeMap<String, Vec<String>> {
    entries
        .iter()
        .map(|(view, branches)| {
            let branches = branches.iter().map(|branch| branch.to_string()).collect();
            (view.to_string(), branches)
        })
        .collect()
}

/// What `git status` names in the folder of `project`.
fn changed_files(project: &ProjectFixture) -> Vec<String> {
    let repository = Repository::open(project.path()).unwrap();
    let mut options = StatusOptions::new();
    options.include_untracked(true).recurse_untracked_dirs(true);
    repository
        .statuses(Some(&mut options))
        .unwrap()
        .iter()
        .map(|entry| entry.path().unwrap_or_default().to_string())
        .collect()
}
