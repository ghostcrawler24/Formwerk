//! The Remote of the open project (#405), at Seam B (ADR 0001): connecting it with an empty
//! repository, Push and Fetch, with temporary project folders, the real Project Kernel and
//! real libgit2. The Remote is a local bare repository, reached by its path as one on GitHub
//! by its address; a second project folder cloned from it is the second computer. Push and
//! Fetch run as free functions over the orchestrator's mutex (ADR 0008). Like `branches.rs`,
//! this test program hides the machine's Git configuration and sets the author in each
//! repository.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    BranchUpstream, MergeAnswer, ModelBranch, MovedId, NewSavedView, Orchestrator,
    ParameterSetting, ProjectRemote, PullOutcome, SavedViewSetting, SwitchChoice, connect_remote,
    fetch_remote, pull_remote, push_remote,
};
use git2::{Repository, RepositoryInitOptions};
use project_kernel::{ProvenanceDecision, load_project};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from, walls_on,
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
            address: address(&remote),
            page: None,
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

#[test]
fn pull_without_own_commits_fast_forwards_and_loads_the_new_state_as_after_a_switch() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let theirs = commit_on_a_second_computer(&user_data, &remote);
    let storey = orchestrator
        .lock()
        .unwrap()
        .project_state()
        .unwrap()
        .storeys[0]
        .id
        .clone();
    assert!(
        !orchestrator
            .lock()
            .unwrap()
            .project_state()
            .unwrap()
            .undo_steps
            .is_empty()
    );

    let pulled = pull_remote(&orchestrator, None).unwrap();

    let PullOutcome::FastForwarded { project } = pulled else {
        panic!("no fast-forward: {pulled:?}");
    };
    assert_eq!(walls_on(&project, &storey), ["wall-001", "wall-002"]);
    assert_eq!(project.undo_steps, Vec::<String>::new());
    let orchestrator = orchestrator.lock().unwrap();
    assert_eq!(orchestrator.project_state().unwrap(), *project);
    assert_eq!(
        orchestrator.branches().unwrap(),
        [branch_with_upstream("main", &theirs, "origin/main", 0, 0)]
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    let history = orchestrator.history(0, 10).unwrap();
    assert_eq!(history.len(), 2, "no merge commit");
    assert_eq!(history[0].id, theirs);
    assert_eq!(history[0].branches, ["main"]);
}

/// Both computers changed the height of wall-001 (ADR 0016): Pull starts the merge per
/// component with `origin/main` as the incoming state; its finish makes the merge commit
/// „Pull von origin/main“ with its Provenance file, which Push sends next.
#[test]
fn pull_with_commits_on_both_sides_merges_the_upstream_into_the_branch_up_to_the_merge_commit() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let theirs = on_a_second_computer(&user_data, &remote, "Wand von Max höher", |max| {
        set_wall_height(max, 3.2);
    });
    set_wall_height(&orchestrator, 3.0);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Wand höher", "")
        .unwrap();
    let mine = head(&orchestrator);

    let pulled = pull_remote(&orchestrator, None).unwrap();

    let PullOutcome::Merging { merge, .. } = pulled else {
        panic!("no merge: {pulled:?}");
    };
    assert_eq!(
        (merge.source.as_str(), merge.target.as_str()),
        ("origin/main", "main")
    );
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator
        .merge_answer("chg:wall-001|parameters.height", MergeAnswer::Incoming)
        .unwrap();
    let state = orchestrator.merge_finish().unwrap();

    assert_eq!(state.scenes[0].walls[0].height, 3.2);
    let repository = Repository::open(folder.path()).unwrap();
    let merge_commit = repository.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(
        merge_commit.message(),
        Some("Pull von origin/main\n\n- wall-001 parameters.height: wie origin/main\n")
    );
    assert_eq!(
        merge_commit
            .parent_ids()
            .map(|id| id.to_string())
            .collect::<Vec<_>>(),
        [mine, theirs]
    );
    let provenance: Vec<_> = folder_contents(folder.path())
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    assert_eq!(provenance.len(), 1, "one Provenance file of the merge");
    let provenance: serde_json::Value = serde_json::from_slice(&provenance[0].1).unwrap();
    assert_eq!(provenance["source"], "origin/main");
    assert_eq!(
        orchestrator.branches().unwrap()[0].upstream,
        Some(upstream("origin/main", 2, 0)),
        "the own commit and the merge commit wait for Push"
    );
}

/// Scenario *Zwei Rechner direkt auf main* (#463, ADR 0019 rule 4): both draw a wall on `main`
/// and get `wall-002`; Max pushes first. On the Pull the own, not pushed wall moves up to
/// `wall-003` with its folder, Max's wall keeps `wall-002`, and the Pull says so.
#[test]
fn on_a_pull_on_main_the_own_new_wall_moves_up_and_the_wall_of_the_other_computer_keeps_its_id() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    commit_on_a_second_computer(&user_data, &remote);
    add_wall(&orchestrator, [0.0, 3.0], [4.0, 3.0]);
    orchestrator
        .lock()
        .unwrap()
        .model_commit("Meine Wand", "")
        .unwrap();
    assert!(folder.path().join("objects/wall-002").exists());

    let pulled = pull_remote(&orchestrator, None).unwrap();

    let PullOutcome::Merging { merge, moved } = pulled else {
        panic!("no merge: {pulled:?}");
    };
    assert_eq!(
        moved,
        [MovedId {
            from: "wall-002".to_string(),
            to: "wall-003".to_string()
        }]
    );
    let new_entries = |entries: &[application_orchestrator::MergeEntry]| -> Vec<String> {
        entries
            .iter()
            .map(|entry| entry.entity_id.clone())
            .collect()
    };
    assert_eq!(new_entries(&merge.step1), ["wall-003"]);
    assert_eq!(new_entries(&merge.step2), ["wall-002"]);
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let state = orchestrator.merge_finish().unwrap();

    assert_eq!(
        walls_on(&state, "storey-ground"),
        ["wall-001", "wall-002", "wall-003"]
    );
    let start = |id: &str| -> serde_json::Value {
        let text = std::fs::read_to_string(folder.path().join(format!("objects/{id}/object.json")))
            .unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["placement"]["axis"][0].clone()
    };
    assert_eq!(
        start("wall-002"),
        serde_json::json!([10.0, 0.0, 0.0]),
        "Max's wall"
    );
    assert_eq!(
        start("wall-003"),
        serde_json::json!([0.0, 3.0, 0.0]),
        "my wall"
    );
    let merge_commit = Repository::open(folder.path())
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .message()
        .map(str::to_string);
    assert_eq!(
        merge_commit.as_deref(),
        Some("Pull von origin/main\n\n- wall-002 heißt jetzt wall-003\n")
    );
    let provenance: Vec<_> = folder_contents(folder.path())
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    let provenance: serde_json::Value = serde_json::from_slice(&provenance[0].1).unwrap();
    assert_eq!(
        provenance["moved"],
        serde_json::json!([{ "from": "wall-002", "to": "wall-003" }])
    );
}

/// Both computers make a Saved View on `main` (#579): the own one moves up on the Pull and stays
/// open with what is unsaved of it, and a view on a branch goes with its View. The Saved View of the
/// other computer, which has the old ID now, gets nothing of it.
#[test]
fn on_a_pull_on_main_an_open_saved_view_that_moves_up_keeps_what_is_unsaved_of_it() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    on_a_second_computer(&user_data, &remote, "Saved View von Max", |max| {
        add_saved_view(max, "Von Max");
    });
    add_saved_view(&orchestrator, "Meine");
    let scale = SavedViewSetting::Scale { value: 10.0 };
    {
        let mut orchestrator = orchestrator.lock().unwrap();
        orchestrator.model_commit("Meine Saved View", "").unwrap();
        orchestrator.open_saved_view("saved-view-001").unwrap();
        orchestrator
            .change_saved_view("saved-view-001", &[scale])
            .unwrap();
        orchestrator.remember_view_branch("saved-view-001", "main");
    }

    pull_remote(&orchestrator, None).unwrap();
    let mut orchestrator = orchestrator.lock().unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    let state = orchestrator.merge_finish().unwrap();

    let moved = MovedId {
        from: "saved-view-001".to_string(),
        to: "saved-view-002".to_string(),
    };
    assert_eq!(state.moved_ids, [moved]);
    let open: Vec<_> = state.view_scenes.iter().map(|s| &s.view_id).collect();
    assert_eq!(open, ["saved-view-002"]);
    let views: Vec<_> = state
        .saved_views
        .iter()
        .map(|view| (view.name.as_str(), view.shown.scale, view.unsaved))
        .collect();
    assert_eq!(views, [("Von Max", 50.0, false), ("Meine", 10.0, true)]);
    assert_eq!(
        orchestrator.view_branches().into_keys().collect::<Vec<_>>(),
        ["saved-view-002"]
    );
    let next = orchestrator
        .create_wall(&wall_from([0.0, 5.0], [4.0, 5.0]))
        .unwrap();
    assert_eq!(next.state.moved_ids, [], "it holds for the merge only");
}

/// An open AI Change Set lapses on a fast-forward as on a switch of branch.
#[test]
fn an_open_ai_change_set_lapses_on_a_fast_forward_with_branch_gewechselt() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    commit_on_a_second_computer(&user_data, &remote);
    let orchestrator = with_an_open_ai_change_set(orchestrator);

    let pulled = pull_remote(&orchestrator, None).unwrap();

    assert!(
        matches!(pulled, PullOutcome::FastForwarded { .. }),
        "{pulled:?}"
    );
    assert!(orchestrator.lock().unwrap().ai_open_set().is_none());
    let project = load_project(folder.path()).unwrap();
    let [log] = project.provenance_logs() else {
        panic!("one Provenance Log: {:?}", project.provenance_logs());
    };
    let entry = &log.entries()[0].result.entries[0];
    assert_eq!(entry.decision, ProvenanceDecision::Rejected);
    assert_eq!(
        entry.message.as_deref(),
        Some("verfallen: Branch gewechselt")
    );
}

/// Working Changes block a Pull as they block a merge; with „Verwerfen“ it goes on.
#[test]
fn working_changes_block_a_pull_until_they_are_discarded() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let mine = head(&orchestrator);
    let theirs = commit_on_a_second_computer(&user_data, &remote);
    add_wall(&orchestrator, [0.0, 4.0], [4.0, 4.0]);

    let refused = pull_remote(&orchestrator, None).unwrap_err();

    assert_eq!(
        refused.to_string(),
        "Ein Pull braucht einen Stand ohne Working Changes: Erst committen oder verwerfen."
    );
    assert_eq!(head(&orchestrator), mine);
    assert_eq!(
        orchestrator
            .lock()
            .unwrap()
            .working_changes()
            .unwrap()
            .entries
            .len(),
        1
    );

    let pulled = pull_remote(&orchestrator, Some(SwitchChoice::Discard)).unwrap();

    assert!(
        matches!(pulled, PullOutcome::FastForwarded { .. }),
        "{pulled:?}"
    );
    assert_eq!(head(&orchestrator), theirs);
    assert!(
        orchestrator
            .lock()
            .unwrap()
            .working_changes()
            .unwrap()
            .entries
            .is_empty()
    );
}

/// #402: alone, the files Formwerk writes itself block no Pull either.
#[test]
fn files_formwerk_writes_itself_alone_block_no_pull() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let theirs = commit_on_a_second_computer(&user_data, &remote);
    std::fs::write(
        folder.path().join("AGENTS.md"),
        "<!-- Erzeugt von Formwerk, nicht von Hand ändern. -->\n",
    )
    .unwrap();

    let pulled = pull_remote(&orchestrator, None).unwrap();

    assert!(
        matches!(pulled, PullOutcome::FastForwarded { .. }),
        "{pulled:?}"
    );
    assert_eq!(head(&orchestrator), theirs);
}

#[test]
fn pull_without_new_commits_has_nothing_to_do() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    let commit = head(&orchestrator);
    let state = orchestrator.lock().unwrap().project_state().unwrap();

    let pulled = pull_remote(&orchestrator, None).unwrap();

    assert_eq!(
        pulled,
        PullOutcome::UpToDate {
            branches: vec![branch_with_upstream("main", &commit, "origin/main", 0, 0)]
        }
    );
    assert_eq!(orchestrator.lock().unwrap().project_state().unwrap(), state);
}

#[test]
fn a_branch_without_upstream_or_a_project_without_remote_has_nothing_to_pull_from() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));

    assert_eq!(
        pull_remote(&orchestrator, None).unwrap_err().to_string(),
        "Das Projekt ist mit keinem Remote verbunden."
    );

    connect_remote(&orchestrator, &address(&remote)).unwrap();
    orchestrator
        .lock()
        .unwrap()
        .create_branch("variante", None)
        .unwrap();

    assert_eq!(
        pull_remote(&orchestrator, None).unwrap_err().to_string(),
        "Den Branch „variante“ gibt es auf GitHub noch nicht: Erst Push, dann Pull."
    );
}

/// A second computer: clones `remote` into a new folder, opens it, adds a wall, makes a Model
/// Commit and pushes it. Returns the ID of that commit.
fn commit_on_a_second_computer(user_data: &UserDataFolder, remote: &ProjectFixture) -> String {
    on_a_second_computer(user_data, remote, "Wand von Max", |max| {
        add_wall(max, [10.0, 0.0], [14.0, 0.0]);
    })
}

/// A second computer: clones `remote` into a new folder, opens it, makes `change`, a Model
/// Commit `title` and pushes it. Returns the ID of that commit.
fn on_a_second_computer(
    user_data: &UserDataFolder,
    remote: &ProjectFixture,
    title: &str,
    change: impl FnOnce(&Mutex<Orchestrator>),
) -> String {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&address(remote), folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.open_project(folder.path()).unwrap();
    let orchestrator = Mutex::new(orchestrator);
    change(&orchestrator);
    orchestrator
        .lock()
        .unwrap()
        .model_commit(title, "")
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

fn add_saved_view(orchestrator: &Mutex<Orchestrator>, name: &str) {
    let created = orchestrator
        .lock()
        .unwrap()
        .create_saved_view(&NewSavedView {
            view_id: "view-001".to_string(),
            name: name.to_string(),
            scale: 50.0,
            region: None,
            combinations: Vec::new(),
            override_rules: Vec::new(),
            own_of: None,
            display_style: Default::default(),
        })
        .unwrap();
    assert_accepted(&created);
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

/// The orchestrator with an open AI Change Set of a fake AI that proposes a wall from (0, 6)
/// to (4, 6) on the first Storey.
fn with_an_open_ai_change_set(orchestrator: Mutex<Orchestrator>) -> Mutex<Orchestrator> {
    let storey = orchestrator
        .lock()
        .unwrap()
        .project_state()
        .unwrap()
        .storeys[0]
        .id
        .clone();
    let propose_wall = format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "createWall", "baseStorey": "{storey}",
            "start": [0, 6], "end": [4, 6],
            "parameters": [
                {{ "key": "height", "value": 2.8 }},
                {{ "key": "thickness", "value": 0.24 }}
            ]
        }} }} }}"#
    );
    orchestrator.lock().unwrap().add_ai_provider(
        "fake",
        "Fake",
        Arc::new(
            ScriptedProvider::from_json(&format!(
                r#"[ {{ "toolCalls": [{propose_wall}] }}, {{ "text": "Fertig." }} ]"#
            ))
            .unwrap(),
        ),
    );
    let end = run_ai_order(
        &orchestrator,
        &AiOrder {
            max_rounds: None,
            text: "Lege eine Wand an".to_string(),
            mode: AiMode::Approval,
            provider: None,
            model: Some("modell-x".to_string()),
        },
        &AiCancel::new(),
    );
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    assert!(orchestrator.lock().unwrap().ai_open_set().is_some());
    orchestrator
}

fn set_wall_height(orchestrator: &Mutex<Orchestrator>, height: f64) {
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", height)],
            )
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
        branch_code: None,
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
