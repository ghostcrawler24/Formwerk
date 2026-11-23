//! Cloning a project from a Remote and its branches (#407), at Seam B (ADR 0001): with
//! temporary project folders, the real Project Kernel and real libgit2. The Remote is a local
//! bare repository, reached by its path as one on GitHub by its address; the first computer
//! pushes to it, the second clones from it. Like `remote.rs`, this test program hides the
//! machine's Git configuration and sets the author in each repository.

use std::fs;
use std::sync::Mutex;

use application_orchestrator::{
    Orchestrator, OrchestratorError, clone_project, connect_remote, fetch_remote, push_remote,
};
use git2::{Repository, RepositoryInitOptions, Signature};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

#[test]
fn cloning_opens_the_project_on_the_standard_branch_and_makes_it_the_most_recent_one() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let remote = bare_repository();
    let (first, _first_folder) = project_on_the_remote(&user_data, &remote);
    let commit = head(&first);
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    let second = Mutex::new(support::orchestrator(&user_data));

    let state = clone_project(&second, &address(&remote), folder.path()).unwrap();

    assert_eq!(state.name, "Musterhaus");
    let second = second.lock().unwrap();
    assert_eq!(second.recent_projects()[0].folder, folder.path());
    let branches = second.branches().unwrap();
    assert_eq!(branches.len(), 1);
    assert_eq!(branches[0].name, "main");
    assert!(branches[0].current);
    assert_eq!(branches[0].commit_id.as_deref(), Some(commit.as_str()));
    let upstream = branches[0].upstream.as_ref().expect("main has an Upstream");
    assert_eq!(
        (upstream.name.as_str(), upstream.ahead, upstream.behind),
        ("origin/main", 0, 0)
    );
    assert_eq!(
        second.remote().unwrap().map(|remote| remote.address),
        Some(address(&remote))
    );
    assert!(
        second.working_changes().unwrap().entries.is_empty(),
        "a clone has no Working Changes"
    );
}

#[test]
fn a_repository_without_a_formwerk_project_is_refused_and_leaves_nothing_behind() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let remote = bare_repository();
    commit_a_readme(&remote);
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    let orchestrator = Mutex::new(support::orchestrator(&user_data));

    let refused = clone_project(&orchestrator, &address(&remote), folder.path()).unwrap_err();

    assert!(
        matches!(refused, OrchestratorError::NotAFormwerkProject { .. }),
        "{refused:?}"
    );
    assert!(refused.to_string().contains("kein Formwerk-Projekt"));
    let orchestrator = orchestrator.lock().unwrap();
    assert_eq!(orchestrator.recent_projects(), []);
    assert!(orchestrator.project_state().is_err(), "no project is open");
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_folder_that_is_not_empty_is_refused_and_stays_as_it_is() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let remote = bare_repository();
    let (_first, _first_folder) = project_on_the_remote(&user_data, &remote);
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    fs::write(folder.path().join("Notiz.txt"), "bleibt").unwrap();
    let orchestrator = Mutex::new(support::orchestrator(&user_data));

    let refused = clone_project(&orchestrator, &address(&remote), folder.path()).unwrap_err();

    assert!(
        matches!(refused, OrchestratorError::FolderNotEmpty { .. }),
        "{refused:?}"
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("Notiz.txt")).unwrap(),
        "bleibt"
    );
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    let recent = orchestrator.lock().unwrap().recent_projects();
    assert!(recent.iter().all(|project| project.folder != folder.path()));
}

#[test]
fn a_remote_out_of_reach_is_no_connection_and_no_project_is_opened() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let gone = ProjectFixture::empty_folder("weg.git");
    let gone_address = address(&gone);
    drop(gone);
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    let orchestrator = Mutex::new(support::orchestrator(&user_data));

    let refused = clone_project(&orchestrator, &gone_address, folder.path()).unwrap_err();

    assert_eq!(refused.to_string(), "Keine Verbindung zu GitHub");
    assert_eq!(orchestrator.lock().unwrap().recent_projects(), []);
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}

#[test]
fn a_branch_only_on_the_remote_is_listed_marked_and_switching_makes_it_local_with_its_upstream() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let remote = bare_repository();
    let (first, _first_folder) = project_on_the_remote(&user_data, &remote);
    let main_commit = head(&first);
    first
        .lock()
        .unwrap()
        .create_branch("variante", None)
        .unwrap();
    add_wall(&first, [0.0, 4.0], [4.0, 4.0]);
    first.lock().unwrap().model_commit("Variante", "").unwrap();
    let variant_commit = head(&first);
    push_remote(&first).unwrap();
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    let second = Mutex::new(support::orchestrator(&user_data));
    clone_project(&second, &address(&remote), folder.path()).unwrap();
    let listed = second.lock().unwrap().branches().unwrap();
    let names = listed
        .iter()
        .map(|branch| (branch.name.as_str(), branch.current, branch.remote_only))
        .collect::<Vec<_>>();
    assert_eq!(names, [("main", true, false), ("variante", false, true)]);
    assert_eq!(
        listed[1].commit_id.as_deref(),
        Some(variant_commit.as_str())
    );
    assert_eq!(listed[1].upstream, None);

    let state = second
        .lock()
        .unwrap()
        .switch_branch("variante", None)
        .unwrap();

    assert_eq!(state.name, "Musterhaus");
    let second = second.lock().unwrap();
    let listed = second.branches().unwrap();
    let variante = listed
        .iter()
        .find(|branch| branch.name == "variante")
        .unwrap();
    assert!(variante.current && !variante.remote_only);
    assert_eq!(variante.commit_id.as_deref(), Some(variant_commit.as_str()));
    assert_eq!(
        variante
            .upstream
            .as_ref()
            .map(|upstream| upstream.name.as_str()),
        Some("origin/variante")
    );
    let main = listed.iter().find(|branch| branch.name == "main").unwrap();
    assert_eq!(main.commit_id.as_deref(), Some(main_commit.as_str()));
    assert!(second.working_changes().unwrap().entries.is_empty());
}

#[test]
fn fetch_lists_a_branch_the_first_computer_pushed_afterwards() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let remote = bare_repository();
    let (first, _first_folder) = project_on_the_remote(&user_data, &remote);
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    let second = Mutex::new(support::orchestrator(&user_data));
    clone_project(&second, &address(&remote), folder.path()).unwrap();
    first.lock().unwrap().create_branch("neu", None).unwrap();
    push_remote(&first).unwrap();

    let branches = fetch_remote(&second).unwrap();

    let only_remote = branches
        .iter()
        .filter(|branch| branch.remote_only)
        .map(|branch| branch.name.as_str())
        .collect::<Vec<_>>();
    assert_eq!(only_remote, ["neu"]);
}

/// A new project in a folder of its own (which the caller keeps) with the wall wall-001 in
/// its first Model Commit on `main`, connected with `remote`, which gets it by that.
fn project_on_the_remote(
    user_data: &UserDataFolder,
    remote: &ProjectFixture,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    let orchestrator = Mutex::new(orchestrator);
    connect_remote(&orchestrator, &address(remote)).unwrap();
    (orchestrator, folder)
}

fn add_wall(orchestrator: &Mutex<Orchestrator>, start: [f64; 2], end: [f64; 2]) {
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .create_wall(&wall_from(start, end))
            .unwrap(),
    );
}

/// ID of the last commit of the current branch.
fn head(orchestrator: &Mutex<Orchestrator>) -> String {
    orchestrator
        .lock()
        .unwrap()
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.current)
        .and_then(|branch| branch.commit_id)
        .expect("a current branch with a commit")
}

/// A new empty bare repository, as GitHub makes one: its `HEAD` names `main`.
fn bare_repository() -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    folder
}

/// The address of the repository in `folder` as a Remote: its path.
fn address(folder: &ProjectFixture) -> String {
    folder.path().to_string_lossy().into_owned()
}

/// A first commit on `main` of the bare repository `remote` with one file, no Formwerk
/// project.
fn commit_a_readme(remote: &ProjectFixture) {
    let repository = Repository::open_bare(remote.path()).unwrap();
    let blob = repository.blob(b"Nur ein Text").unwrap();
    let mut builder = repository.treebuilder(None).unwrap();
    builder.insert("README.md", blob, 0o100644).unwrap();
    let tree = repository.find_tree(builder.write().unwrap()).unwrap();
    let author = Signature::now("Max", "max@example.com").unwrap();
    repository
        .commit(
            Some("refs/heads/main"),
            &author,
            &author,
            "Text",
            &tree,
            &[],
        )
        .unwrap();
}
