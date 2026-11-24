//! The history of the open project (#362), at Seam B (ADR 0001): commits of two branches with
//! the title, description and warnings from their messages, pages, and a branch started at an
//! older commit. With a temporary project folder, the real Project Kernel and real libgit2.

use application_orchestrator::{HistoryCommit, Orchestrator, ProjectState, SwitchChoice};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from, walls_on,
};

#[test]
fn before_the_first_model_commit_the_history_is_empty() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();

    assert_eq!(orchestrator.history(0, 10).unwrap(), []);
}

#[test]
fn two_commits_on_two_branches_show_title_description_warnings_and_branch_names() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    orchestrator
        .model_commit("Erste Wand", "Außenwand Süd.")
        .unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    draw_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    orchestrator.model_commit("Zweite Wand", "").unwrap();

    let history = orchestrator.history(0, 10).unwrap();

    // Beside the two Model Commits the commit of the Branch Code of `variante` (#455).
    assert_eq!(history.len(), 3);
    let second = &history[0];
    assert_eq!(second.title, "Zweite Wand");
    assert_eq!(second.description, "");
    assert_eq!(second.branches, ["variante"]);
    assert_eq!(second.parents, [history[1].id.clone()]);
    assert_eq!(second.author, support::AUTHOR_NAME);
    assert_eq!(history[1].title, "Branch variante angelegt (Kürzel VA)");
    let first = &history[2];
    assert_eq!(first.title, "Erste Wand");
    assert_eq!(first.description, "Außenwand Süd.");
    assert_eq!(first.branches, ["main"]);
    assert!(first.parents.is_empty());
    assert!(first.warnings.is_empty());
}

#[test]
fn warnings_of_a_model_commit_come_back_from_the_message() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    for (path, text) in [
        (
            "views/view-ground-plan/view.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/view.json"
            ),
        ),
        (
            "views/view-ground-plan/annotations/annotation-orphaned-door-note.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/annotations/annotation-orphaned-door-note.json"
            ),
        ),
    ] {
        fixture.write(path, text);
    }
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());
    orchestrator
        .model_commit("Stand mit Warnung", "Die Notiz folgt später.")
        .unwrap();

    let history = orchestrator.history(0, 10).unwrap();

    assert_eq!(history[0].title, "Stand mit Warnung");
    assert_eq!(history[0].description, "Die Notiz folgt später.");
    assert_eq!(
        history[0].warnings,
        [
            "annotation-orphaned-door-note: annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing"
        ]
    );
}

#[test]
fn history_comes_in_pages() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    for number in 1..=3 {
        draw_wall(
            &mut orchestrator,
            [0.0, number as f64],
            [4.0, number as f64],
        );
        orchestrator
            .model_commit(&format!("Wand {number}"), "")
            .unwrap();
    }

    let titles = |page: Vec<HistoryCommit>| {
        page.into_iter()
            .map(|commit| commit.title)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        titles(orchestrator.history(0, 2).unwrap()),
        ["Wand 3", "Wand 2"]
    );
    assert_eq!(titles(orchestrator.history(2, 2).unwrap()), ["Wand 1"]);
}

/// „Branch hier anlegen“ creates the branch at the older commit and makes it the current one,
/// like „Neuer Branch“ (#360): the project loads from that commit.
#[test]
fn a_branch_at_an_older_commit_is_created_and_becomes_the_current_one() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, first) = two_commits(&user_data, &folder);

    let state = orchestrator
        .create_branch_at("frueher", None, &first, None)
        .unwrap();

    assert_eq!(walls(&state), ["wall-001"]);
    assert_eq!(state.undo_steps, Vec::<String>::new());
    let branches = orchestrator.branches().unwrap();
    assert_eq!(
        branches
            .iter()
            .map(|branch| (branch.name.as_str(), branch.current))
            .collect::<Vec<_>>(),
        [("frueher", true), ("main", false)]
    );
    assert_ne!(branches[0].commit_id.as_deref(), Some(first.as_str()));
    // Its first commit is the one of its Branch Code (#455), on top of `first`.
    let history = orchestrator.history(0, 10).unwrap();
    let entry = history
        .iter()
        .find(|commit| commit.branches == ["frueher"])
        .unwrap();
    assert_eq!(entry.parents, [first]);
}

/// Working Changes follow the rules of „Wechseln“ (#361): without a choice nothing is
/// created; with „Verwerfen“ the branch is created and becomes the current one.
#[test]
fn working_changes_block_a_branch_at_an_older_commit_until_they_are_discarded() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, first) = two_commits(&user_data, &folder);
    draw_wall(&mut orchestrator, [0.0, 6.0], [4.0, 6.0]);

    let error = orchestrator
        .create_branch_at("frueher", None, &first, None)
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "Der Branch „frueher“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
    );
    assert_eq!(
        orchestrator
            .branches()
            .unwrap()
            .iter()
            .map(|branch| branch.name.as_str())
            .collect::<Vec<_>>(),
        ["main"]
    );

    let state = orchestrator
        .create_branch_at("frueher", None, &first, Some(SwitchChoice::Discard))
        .unwrap();

    assert_eq!(walls(&state), ["wall-001"]);
    assert!(orchestrator.branches().unwrap()[0].current);
}

/// A project with the walls wall-001 and wall-002, each in a Model Commit on `main`; the ID of
/// the first commit.
fn two_commits(user_data: &UserDataFolder, folder: &ProjectFixture) -> (Orchestrator, String) {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    draw_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    let first = orchestrator.history(0, 10).unwrap()[1].id.clone();
    (orchestrator, first)
}

/// The IDs of the walls on the first Storey of `state`.
fn walls(state: &ProjectState) -> Vec<String> {
    walls_on(state, &state.storeys[0].id)
}

fn draw_wall(orchestrator: &mut Orchestrator, from: [f64; 2], to: [f64; 2]) {
    assert_accepted(&orchestrator.create_wall(&wall_from(from, to)).unwrap());
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
