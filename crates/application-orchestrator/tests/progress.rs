//! The progress of a long action (#502), at Seam B (ADR 0001): opening a project tells the
//! listener how many of its components are done, from 0 up to all of them, and what is not such
//! an action tells it nothing.

use std::path::Path;
use std::sync::{Arc, Mutex};

use application_orchestrator::{
    BackendProgress, Orchestrator, ProgressAction, WallChain, clone_project,
};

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
