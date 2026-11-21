//! The Remote of the open project (#405), at Seam B (ADR 0001): connecting it with an empty
//! repository, Push and Fetch, with temporary project folders, the real Project Kernel and
//! real libgit2. The Remote is a local bare repository, reached by its path as one on GitHub
//! by its address; a second project folder cloned from it is the second computer. Push and
//! Fetch run as free functions over the orchestrator's mutex (ADR 0008). Like `branches.rs`,
//! this test program hides the machine's Git configuration and sets the author in each
//! repository.

use std::path::Path;
use std::sync::Mutex;

use application_orchestrator::{
    BranchUpstream, ModelBranch, Orchestrator, ProjectRemote, connect_remote, fetch_remote,
    push_remote,
};
use git2::{Repository, RepositoryInitOptions};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

#[test]
fn connecting_with_an_empty_repository_sets_origin_and_pushes_the_current_branch() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    let commit = head(&orchestrator);

    let branches = connect_remote(&orchestrator, &address(&remote)).unwrap();

    assert_eq!(
        branches,
        [branch_with_upstream("main", &commit, "origin/main", 0, 0)]
    );
    assert_eq!(
        orchestrator.lock().unwrap().remote().unwrap(),
        Some(ProjectRemote {
            address: address(&remote)
        })
    );
    assert_eq!(remote_commit(&remote, "main"), Some(commit));
}

#[test]
fn a_repository_that_is_not_empty_is_refused_and_the_project_stays_without_a_remote() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let remote = bare_repository();
    let other_folder = ProjectFixture::empty_folder("Anderes Haus");
    let other = Mutex::new(committed_project_with_a_wall(&user_data, &other_folder));
    connect_remote(&other, &address(&remote)).unwrap();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));

    let refused = connect_remote(&orchestrator, &address(&remote)).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Das Repository ist nicht leer. Wähle ein leeres oder lege ein neues an."
    );
    assert_eq!(orchestrator.lock().unwrap().remote().unwrap(), None);
    assert_eq!(
        orchestrator.lock().unwrap().branches().unwrap()[0].upstream,
        None
    );
}

#[test]
fn push_after_a_new_model_commit_brings_it_to_the_remote_without_the_working_changes() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    add_wall(&orchestrator, [0.0, 4.0], [4.0, 4.0]);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Zweite Wand", "")
        .unwrap();
    let commit = head(&orchestrator);
    add_wall(&orchestrator, [0.0, 8.0], [4.0, 8.0]);
    assert_eq!(
        orchestrator.lock().unwrap().branches().unwrap()[0].upstream,
        Some(upstream("origin/main", 1, 0))
    );

    let branches = push_remote(&orchestrator).unwrap();

    assert_eq!(
        branches,
        [branch_with_upstream("main", &commit, "origin/main", 0, 0)]
    );
    assert_eq!(remote_commit(&remote, "main"), Some(commit.clone()));
    assert_eq!(remote_walls(&remote, &commit), ["wall-001", "wall-002"]);
    let changes = orchestrator.lock().unwrap().working_changes().unwrap();
    assert_eq!(changes.entries.len(), 1, "{changes:?}");
}

#[test]
fn push_is_refused_while_the_remote_has_newer_commits_and_overwrites_nothing() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let theirs = commit_on_a_second_computer(&user_data, &remote);
    add_wall(&orchestrator, [0.0, 4.0], [4.0, 4.0]);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Meine Wand", "")
        .unwrap();

    let refused = push_remote(&orchestrator).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Auf GitHub gibt es neuere Commits. Erst Pull, dann Push."
    );
    assert_eq!(remote_commit(&remote, "main"), Some(theirs));
}

#[test]
fn fetch_shows_the_new_commit_as_behind_and_in_the_history_and_changes_nothing_else() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let commit = head(&orchestrator);
    let theirs = commit_on_a_second_computer(&user_data, &remote);
    add_wall(&orchestrator, [0.0, 4.0], [4.0, 4.0]);
    let state = orchestrator.lock().unwrap().project_state().unwrap();

    let branches = fetch_remote(&orchestrator).unwrap();

    assert_eq!(
        branches,
        [branch_with_upstream("main", &commit, "origin/main", 0, 1)]
    );
    let orchestrator = orchestrator.lock().unwrap();
    let history = orchestrator.history(0, 10).unwrap();
    assert_eq!(history[0].id, theirs);
    assert_eq!(history[0].remote_branches, ["origin/main"]);
    assert!(history[0].branches.is_empty());
    assert_eq!(history[1].id, commit);
    assert_eq!(history[1].branches, ["main"]);
    assert!(history[1].remote_branches.is_empty());
    assert_eq!(orchestrator.project_state().unwrap(), state);
    assert_eq!(
        orchestrator.working_changes().unwrap().entries.len(),
        1,
        "the new wall stays a Working Change"
    );
}

#[test]
fn a_remote_out_of_reach_is_no_connection_and_the_project_goes_on() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    let gone = ProjectFixture::empty_folder("weg.git");
    let gone_address = address(&gone);
    drop(gone);

    let refused = connect_remote(&orchestrator, &gone_address).unwrap_err();
    assert_eq!(refused.to_string(), "Keine Verbindung zu GitHub");
    assert_eq!(orchestrator.lock().unwrap().remote().unwrap(), None);

    connect_remote(&orchestrator, &address(&remote)).unwrap();
    drop(remote);
    assert_eq!(
        fetch_remote(&orchestrator).unwrap_err().to_string(),
        "Keine Verbindung zu GitHub"
    );
    assert_eq!(
        push_remote(&orchestrator).unwrap_err().to_string(),
        "Keine Verbindung zu GitHub"
    );
    add_wall(&orchestrator, [0.0, 4.0], [4.0, 4.0]);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Ohne Netz", "")
        .unwrap();
}

#[test]
fn without_a_remote_there_is_nothing_to_push_to_or_fetch_from() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));

    assert_eq!(
        push_remote(&orchestrator).unwrap_err().to_string(),
        "Das Projekt ist mit keinem Remote verbunden."
    );
    assert_eq!(
        fetch_remote(&orchestrator).unwrap_err().to_string(),
        "Das Projekt ist mit keinem Remote verbunden."
    );
}

#[test]
fn connecting_before_the_first_model_commit_sets_origin_and_pushes_nothing() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let mut project = support::orchestrator(&user_data);
    project.create_project(folder.path()).unwrap();
    let orchestrator = Mutex::new(project);

    let branches = connect_remote(&orchestrator, &address(&remote)).unwrap();

    assert_eq!(branches[0].upstream, None);
    assert!(orchestrator.lock().unwrap().remote().unwrap().is_some());
    assert_eq!(remote_commit(&remote, "main"), None);
}

/// A second computer: clones `remote` into a new folder, opens it, adds a wall, makes a Model
/// Commit and pushes it. Returns the ID of that commit.
fn commit_on_a_second_computer(user_data: &UserDataFolder, remote: &ProjectFixture) -> String {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&address(remote), folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.open_project(folder.path()).unwrap();
    let orchestrator = Mutex::new(orchestrator);
    add_wall(&orchestrator, [10.0, 0.0], [14.0, 0.0]);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Wand von Max", "")
        .unwrap();
    push_remote(&orchestrator).unwrap();
    head(&orchestrator)
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0) in its first Model
/// Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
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

fn upstream(name: &str, ahead: u32, behind: u32) -> BranchUpstream {
    BranchUpstream {
        name: name.to_string(),
        ahead,
        behind,
    }
}

fn branch_with_upstream(
    name: &str,
    commit_id: &str,
    upstream_name: &str,
    ahead: u32,
    behind: u32,
) -> ModelBranch {
    ModelBranch {
        name: name.to_string(),
        commit_id: Some(commit_id.to_string()),
        current: true,
        upstream: Some(upstream(upstream_name, ahead, behind)),
        remote_only: false,
    }
}

/// A new empty bare repository, as GitHub makes one: its `HEAD` names `main`, so a clone
/// checks out `main` once it has commits.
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

/// The last commit of the branch `name` in the bare repository `remote`.
fn remote_commit(remote: &ProjectFixture, name: &str) -> Option<String> {
    Repository::open_bare(remote.path())
        .unwrap()
        .find_reference(&format!("refs/heads/{name}"))
        .ok()
        .and_then(|reference| reference.target())
        .map(|oid| oid.to_string())
}

/// The walls of the commit `commit_id` in the bare repository `remote`, by the names of
/// their folders under `objects/`.
fn remote_walls(remote: &ProjectFixture, commit_id: &str) -> Vec<String> {
    let repository = Repository::open_bare(remote.path()).unwrap();
    let tree = repository
        .find_commit(git2::Oid::from_str(commit_id).unwrap())
        .unwrap()
        .tree()
        .unwrap();
    let objects = tree
        .get_path(Path::new("objects"))
        .unwrap()
        .to_object(&repository)
        .unwrap()
        .peel_to_tree()
        .unwrap();
    objects
        .iter()
        .filter_map(|entry| entry.name().map(str::to_string))
        .filter(|name| name.starts_with("wall-"))
        .collect()
}
