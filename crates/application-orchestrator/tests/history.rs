//! The history of the open project (#362), at Seam B (ADR 0001): commits of two branches with
//! the title, description and warnings from their messages, pages, and a branch started at an
//! older commit. With a temporary project folder, the real Project Kernel and real libgit2.

use application_orchestrator::{HistoryCommit, Orchestrator};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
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
    orchestrator.create_branch("variante").unwrap();
    draw_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    orchestrator.model_commit("Zweite Wand", "").unwrap();

    let history = orchestrator.history(0, 10).unwrap();

    assert_eq!(history.len(), 2);
    let second = &history[0];
    assert_eq!(second.title, "Zweite Wand");
    assert_eq!(second.description, "");
    assert_eq!(second.branches, ["variante"]);
    assert_eq!(second.parents, [history[1].id.clone()]);
    assert_eq!(second.author, support::AUTHOR_NAME);
    let first = &history[1];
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

#[test]
fn a_branch_at_an_older_commit_is_created_without_switching() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    draw_wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    let first = orchestrator.history(0, 10).unwrap()[1].id.clone();

    let branches = orchestrator.create_branch_at("frueher", &first).unwrap();

    assert_eq!(
        branches
            .iter()
            .map(|branch| (branch.name.as_str(), branch.current))
            .collect::<Vec<_>>(),
        [("frueher", false), ("main", true)]
    );
    assert_eq!(branches[0].commit_id.as_deref(), Some(first.as_str()));
    assert_eq!(
        orchestrator.history(0, 10).unwrap()[1].branches,
        ["frueher"]
    );
}

fn draw_wall(orchestrator: &mut Orchestrator, from: [f64; 2], to: [f64; 2]) {
    assert_accepted(&orchestrator.create_wall(&wall_from(from, to)).unwrap());
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
