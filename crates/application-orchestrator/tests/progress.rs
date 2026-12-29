//! The progress of a long action (#502), at Seam B (ADR 0001): opening a project, every switch
//! of Model Branch and every merge (#503) tell the listener how many components are done, once
//! from 0 up to all of them, and what is not such an action tells it nothing.

use std::path::Path;
use std::sync::{Arc, Mutex};

use application_orchestrator::{
    BackendProgress, MergeIntoMain, Orchestrator, ProgressAction, PullOutcome, SwitchChoice,
    WallChain, clone_project, connect_remote, merge_into_main_finish, merge_into_main_start,
    pull_remote, push_remote, update_branch,
};
use git2::{Repository, RepositoryInitOptions};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    orchestrator, orchestrator_with, set_test_author, wall_from,
};

/// What the listener was told, with how many walls the engine had built by then.
type Reports = Arc<Mutex<Vec<(BackendProgress, usize)>>>;

/// A project folder with `count` walls that do not touch.
fn project_with_walls(count: usize) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let walls: Vec<_> = (0..count)
        .map(|index| wall_from([0.0, index as f64 * 2.0], [4.0, index as f64 * 2.0]))
        .collect();
    if !walls.is_empty() {
        assert_accepted(
            &orchestrator
                .create_walls(&walls, WallChain::Unchained)
                .unwrap(),
        );
    }
    folder
}

/// An orchestrator whose progress goes to the reports.
fn listening(user_data: &UserDataFolder) -> (Orchestrator, Reports) {
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), user_data);
    let reports = Reports::default();
    let told = reports.clone();
    orchestrator.set_progress_listener(move |progress| {
        let built = engine.built_walls().len();
        told.lock().unwrap().push((progress, built));
    });
    (orchestrator, reports)
}

fn taken(reports: &Reports) -> Vec<(BackendProgress, usize)> {
    std::mem::take(&mut reports.lock().unwrap())
}

fn open(orchestrator: &mut Orchestrator, folder: &Path) {
    orchestrator.open_project(folder).unwrap();
}

#[test]
fn opening_reports_each_component_once_the_engine_built_it() {
    hide_machine_git_configuration();
    let folder = project_with_walls(3);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);

    open(&mut orchestrator, folder.path());

    let expected: Vec<_> = (0..=3)
        .map(|done| {
            let progress = BackendProgress {
                action: ProgressAction::OpenProject,
                done,
                total: 3,
            };
            (progress, done as usize)
        })
        .collect();
    assert_eq!(taken(&reports), expected);
}

#[test]
fn a_large_project_reports_about_a_hundred_times_and_rises_to_its_total() {
    hide_machine_git_configuration();
    let folder = project_with_walls(350);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);

    open(&mut orchestrator, folder.path());

    let reports: Vec<_> = taken(&reports).into_iter().map(|(told, _)| told).collect();
    assert_eq!(reports.len(), 101);
    assert!(reports.iter().all(|progress| progress.total == 350));
    assert!(reports.windows(2).all(|pair| pair[0].done < pair[1].done));
    assert_eq!(reports.first().unwrap().done, 0);
    assert_eq!(reports.last().unwrap().done, 350);
}

/// Everything comes from the mesh cache then, and still the action ends at its total.
#[test]
fn opening_the_open_project_again_reports_up_to_the_total_as_well() {
    hide_machine_git_configuration();
    let folder = project_with_walls(2);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    taken(&reports);

    open(&mut orchestrator, folder.path());

    let done: Vec<_> = taken(&reports).iter().map(|(told, _)| told.done).collect();
    assert_eq!(done, [0, 1, 2]);
}

#[test]
fn a_cloned_project_reports_as_opening() {
    hide_machine_git_configuration();
    let folder = project_with_walls(2);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    taken(&reports);
    let target = ProjectFixture::empty_folder("Klon");

    let address = folder.path().to_string_lossy().into_owned();
    clone_project(&Mutex::new(orchestrator), &address, target.path()).unwrap();

    let told: Vec<_> = taken(&reports).iter().map(|(told, _)| *told).collect();
    assert_eq!(
        told.first().map(|told| (told.done, told.total)),
        Some((0, 2))
    );
    assert_eq!(
        told.last().map(|told| (told.done, told.total)),
        Some((2, 2))
    );
    assert!(
        told.iter()
            .all(|told| told.action == ProgressAction::OpenProject)
    );
}

#[test]
fn a_project_without_components_and_a_change_report_nothing() {
    hide_machine_git_configuration();
    let folder = project_with_walls(0);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);

    open(&mut orchestrator, folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.undo().unwrap();

    assert_eq!(taken(&reports), []);
}

/// Every way that makes another Model Branch the current one, or loads the current one anew:
/// its action, and once from 0 up to all components.
#[test]
fn every_switch_of_branch_reports_its_action_once_up_to_the_total() {
    hide_machine_git_configuration();
    let folder = project_with_walls(2);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    let first = orchestrator
        .model_commit("Zwei Wände", "")
        .unwrap()
        .commit_id;
    taken(&reports);

    orchestrator.create_branch("variante", None).unwrap();
    assert_one_rise(&reports, ProgressAction::CreateBranch, 2);

    draw_wall(&mut orchestrator, 9.0);
    orchestrator.model_commit("Dritte Wand", "").unwrap();
    assert_eq!(taken(&reports), []);
    orchestrator.switch_branch("main", None).unwrap();
    assert_one_rise(&reports, ProgressAction::SwitchBranch, 2);
    orchestrator.switch_branch("variante", None).unwrap();
    assert_one_rise(&reports, ProgressAction::SwitchBranch, 3);

    // It switches to the commit and then makes the first commit of the branch.
    let state = orchestrator
        .create_branch_at("frueher", Some("FR"), &first, None)
        .unwrap();
    assert_eq!(state.all_storeys_scene.meshes.len(), 2);
    assert_one_rise(&reports, ProgressAction::CreateBranch, 2);
}

/// Nothing is loaded then, so nothing is reported.
#[test]
fn a_switch_that_does_not_take_place_reports_nothing() {
    hide_machine_git_configuration();
    let folder = project_with_walls(1);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    orchestrator.model_commit("Eine Wand", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    draw_wall(&mut orchestrator, 9.0);
    taken(&reports);

    orchestrator.switch_branch("variante", None).unwrap();
    orchestrator.switch_branch("main", None).unwrap_err();
    orchestrator.switch_branch("fehlt", None).unwrap_err();
    orchestrator.delete_branch("variante").unwrap_err();

    assert_eq!(taken(&reports), []);
}

#[test]
fn migrating_the_current_branch_reports_up_to_the_total() {
    hide_machine_git_configuration();
    let folder = project_with_walls(2);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    draw_wall(&mut orchestrator, 9.0);
    orchestrator.close_project();
    // Made and made current by Git alone, as before the ID system: without a Branch Code. The
    // Working Changes come along, so opening asks.
    {
        let repository = Repository::open(folder.path()).unwrap();
        let head = repository.head().unwrap().peel_to_commit().unwrap();
        repository.branch("variante", &head, false).unwrap();
        repository.set_head("refs/heads/variante").unwrap();
    }
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    taken(&reports);

    orchestrator
        .migrate_current_branch(Some(SwitchChoice::Discard))
        .unwrap();

    assert_one_rise(&reports, ProgressAction::MigrateBranch, 2);
}

/// The start only compares the states, so it has no components to count.
#[test]
fn a_merge_reports_its_finish_up_to_the_total_and_its_answers_nothing() {
    hide_machine_git_configuration();
    let folder = project_with_walls(1);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    branch_with_another_wall(&mut orchestrator);
    taken(&reports);

    orchestrator.merge_start("variante").unwrap();
    take_everything(&mut orchestrator);
    assert_eq!(taken(&reports), []);
    orchestrator.merge_finish().unwrap();

    assert_one_rise(&reports, ProgressAction::FinishMerge, 2);
}

#[test]
fn taking_over_from_a_branch_reports_up_to_the_total() {
    hide_machine_git_configuration();
    let folder = project_with_walls(1);
    let user_data = UserDataFolder::new();
    let (mut orchestrator, reports) = listening(&user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    let wall = branch_with_another_wall(&mut orchestrator);
    taken(&reports);

    assert_accepted(
        &orchestrator
            .take_over_from_branch("variante", &[wall])
            .unwrap(),
    );

    assert_one_rise(&reports, ProgressAction::TakeOver, 2);
}

/// What waits for the network first tells when it has the commits and computes, with 0 of 0:
/// until then the user goes on drawing (ADR 0008).
#[test]
fn a_pull_and_updating_a_branch_tell_when_they_compute_and_a_fast_forward_rises_to_its_total() {
    let user_data = UserDataFolder::new();
    let folder = project_with_walls(1);
    let (a, reports, remote) = connected(&user_data, &folder);
    let (_b_folder, b) = second_computer(&user_data, &remote);

    pull_remote(&a, None).unwrap();
    assert_eq!(taken(&reports), [], "nothing new, so nothing to compute");

    push_a_wall(&b, 20.0);
    let pulled = pull_remote(&a, None).unwrap();
    assert!(
        matches!(pulled, PullOutcome::FastForwarded { .. }),
        "{pulled:?}"
    );
    assert_computing(&reports, ProgressAction::Pull);
    assert_one_rise(&reports, ProgressAction::Pull, 2);

    a.lock().unwrap().create_branch("variante", None).unwrap();
    push_a_wall(&b, 23.0);
    taken(&reports);
    update_branch(&a).unwrap();
    assert_computing(&reports, ProgressAction::UpdateBranch);
    assert_eq!(taken(&reports), []);
    a.lock().unwrap().merge_abort();

    a.lock().unwrap().switch_branch("main", None).unwrap();
    draw_wall(&mut a.lock().unwrap(), 9.0);
    a.lock().unwrap().model_commit("Eigene Wand", "").unwrap();
    taken(&reports);
    let pulled = pull_remote(&a, None).unwrap();
    assert!(matches!(pulled, PullOutcome::Merging { .. }), "{pulled:?}");
    assert_computing(&reports, ProgressAction::Pull);
    assert_eq!(taken(&reports), []);
}

/// The finish loads the project up to three times when the first Push is refused (the merge
/// commit, `main` back, `main` brought up, the merge commit again); the bar rises once.
#[test]
fn merging_into_main_reports_once_also_when_the_push_is_refused() {
    let user_data = UserDataFolder::new();
    let folder = project_with_walls(1);
    let (a, reports, remote) = connected(&user_data, &folder);
    let (_b_folder, b) = second_computer(&user_data, &remote);
    branch_with_another_wall(&mut a.lock().unwrap());
    push_a_wall(&b, 20.0);
    taken(&reports);

    merge_into_main_start(&a, "variante").unwrap();
    assert_computing(&reports, ProgressAction::StartMerge);
    assert_one_rise(&reports, ProgressAction::StartMerge, 2);

    take_everything(&mut a.lock().unwrap());
    let pushes = Arc::new(Mutex::new(0));
    a.lock().unwrap().set_before_merge_push(Arc::new({
        let pushes = pushes.clone();
        move || {
            let mut pushes = pushes.lock().unwrap();
            *pushes += 1;
            if *pushes == 1 {
                push_a_wall(&b, 23.0);
            }
        }
    }));
    let finished = merge_into_main_finish(&a).unwrap();

    assert!(
        matches!(finished, MergeIntoMain::Finished { .. }),
        "{finished:?}"
    );
    assert_eq!(*pushes.lock().unwrap(), 2);
    assert_one_rise(&reports, ProgressAction::FinishMerge, 3);
}

/// Asserts that since the last look exactly one action ran, and rose from 0 to `total`.
fn assert_one_rise(reports: &Reports, action: ProgressAction, total: u32) {
    let told: Vec<_> = taken(reports).into_iter().map(|(told, _)| told).collect();
    let expected: Vec<_> = (0..=total)
        .map(|done| BackendProgress {
            action,
            done,
            total,
        })
        .collect();
    assert_eq!(told, expected);
}

/// Asserts that the next report, which it takes, says that `action` computes now.
fn assert_computing(reports: &Reports, action: ProgressAction) {
    let mut reports = reports.lock().unwrap();
    assert!(!reports.is_empty(), "nothing reported");
    let (told, _) = reports.remove(0);
    let computing = BackendProgress {
        action,
        done: 0,
        total: 0,
    };
    assert_eq!(told, computing);
}

fn draw_wall(orchestrator: &mut Orchestrator, y: f64) -> String {
    let result = orchestrator
        .create_wall(&wall_from([0.0, y], [4.0, y]))
        .unwrap();
    assert_accepted(&result);
    result.entries[0].entity_id.clone()
}

/// Commits what is on `main`, makes the branch `variante` with another wall in its commit and
/// goes back to `main`; the ID of that wall.
fn branch_with_another_wall(orchestrator: &mut Orchestrator) -> String {
    if !orchestrator.working_changes().unwrap().entries.is_empty() {
        orchestrator.model_commit("Anfang", "").unwrap();
    }
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    let wall = draw_wall(orchestrator, 9.0);
    orchestrator.model_commit("Anbau", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    wall
}

/// Both steps of the merge answered: every entry kept and taken.
fn take_everything(orchestrator: &mut Orchestrator) {
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
}

/// The project in `folder` committed on `main` and connected with a new Remote, which comes
/// last; nothing reported yet.
fn connected(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> (Mutex<Orchestrator>, Reports, ProjectFixture) {
    hide_machine_git_configuration();
    let (mut orchestrator, reports) = listening(user_data);
    open(&mut orchestrator, folder.path());
    set_test_author(folder.path());
    orchestrator.model_commit("Anfang", "").unwrap();
    let remote = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    let orchestrator = Mutex::new(orchestrator);
    connect_remote(&orchestrator, &remote.path().to_string_lossy()).unwrap();
    taken(&reports);
    (orchestrator, reports, remote)
}

/// A second computer: clones `remote` into a new folder and opens it.
fn second_computer(
    user_data: &UserDataFolder,
    remote: &ProjectFixture,
) -> (ProjectFixture, Mutex<Orchestrator>) {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&remote.path().to_string_lossy(), folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = orchestrator(user_data);
    orchestrator.open_project(folder.path()).unwrap();
    (folder, Mutex::new(orchestrator))
}

/// Another computer draws a wall on `main` and pushes it.
fn push_a_wall(computer: &Mutex<Orchestrator>, y: f64) {
    draw_wall(&mut computer.lock().unwrap(), y);
    computer
        .lock()
        .unwrap()
        .model_commit("Wand von Max", "")
        .unwrap();
    push_remote(computer).unwrap();
}
