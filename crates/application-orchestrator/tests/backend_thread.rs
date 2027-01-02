//! The backend thread (#501) at Seam B (ADR 0001): jobs on the orchestrator run on one
//! thread, one after another in the order they were sent, and are answered in that order,
//! whatever one of them takes or if it panics; work beside the queue starts in its turn and
//! holds up nothing; the app can wait for what was sent before it ends.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, ThreadId};
use std::time::Duration;

use application_orchestrator::{BackendThread, ChangeStatus, JobAborted, Orchestrator};

mod support;
use support::{UserDataFolder, fixture_project, orchestrator};

/// Longer than any job of these tests takes, so a queue that hangs fails instead of waiting.
const LIMIT: Duration = Duration::from_secs(60);

/// Long enough for a thread that need not wait to get there.
const MOMENT: Duration = Duration::from_millis(200);

/// Sends a job that holds the backend thread until the sender it gives is used or dropped.
fn hold(backend: &BackendThread) -> Sender<()> {
    let (release, held) = channel::<()>();
    let (started, running) = channel();
    backend.run(
        move |_| {
            started.send(()).unwrap();
            let _ = held.recv_timeout(LIMIT);
        },
        |_| {},
    );
    running.recv_timeout(LIMIT).expect("the job should start");
    release
}

/// Sends `work` and gives where its answer arrives.
fn send<T: Send + 'static>(
    backend: &BackendThread,
    work: impl FnOnce(&mut Orchestrator) -> T + Send + 'static,
) -> Receiver<Result<T, JobAborted>> {
    let (answer, answered) = channel();
    backend.run(work, move |result| {
        let _ = answer.send(result);
    });
    answered
}

#[test]
fn a_move_and_rueckgaengig_sent_right_after_it_run_and_are_answered_in_this_order() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator(&user_data);
    let opened = orchestrator.open_project(project.path()).unwrap();
    let backend = BackendThread::start(orchestrator);
    let (answer, answers) = channel();
    let moved_answer = answer.clone();
    let (release, held) = channel::<()>();

    // The move takes long: it waits until Rückgängig is sent.
    backend.run(
        move |orchestrator| {
            let _ = held.recv_timeout(LIMIT);
            orchestrator.move_objects(&["wall-003".to_string()], [1.5, 0.0])
        },
        move |moved| moved_answer.send(("move", moved)).unwrap(),
    );
    backend.run(
        |orchestrator| orchestrator.undo(),
        move |undone| answer.send(("undo", undone)).unwrap(),
    );
    assert!(answers.try_recv().is_err(), "the sender waits for no job");
    release.send(()).unwrap();

    let (first, moved) = answers.recv_timeout(LIMIT).unwrap();
    let (second, undone) = answers.recv_timeout(LIMIT).unwrap();
    assert_eq!((first, second), ("move", "undo"));
    let moved = moved.unwrap().unwrap();
    assert_eq!(moved.status, ChangeStatus::Accepted);
    assert_eq!(moved.state.undo.as_deref(), Some("Verschieben"));
    let undone = undone.unwrap().unwrap();
    assert_eq!(
        undone.status,
        ChangeStatus::Accepted,
        "{:?}",
        undone.message
    );
    assert_eq!(undone.state.redo.as_deref(), Some("Verschieben"));
    assert_eq!(undone.state.scenes, opened.scenes);
}

#[test]
fn many_jobs_run_on_one_other_thread_in_the_order_they_were_sent() {
    let user_data = UserDataFolder::new();
    let backend = BackendThread::start(orchestrator(&user_data));
    let ran = Arc::new(Mutex::new(Vec::<(usize, ThreadId)>::new()));
    let (answer, answers) = channel();

    let release = hold(&backend);
    for number in 0..200 {
        let (ran, answer) = (ran.clone(), answer.clone());
        backend.run(
            move |_| ran.lock().unwrap().push((number, thread::current().id())),
            move |_| answer.send(number).unwrap(),
        );
    }
    drop((release, answer));

    let answered: Vec<usize> = answers.iter().collect();
    let expected: Vec<usize> = (0..200).collect();
    assert_eq!(answered, expected, "the answers");
    let ran = ran.lock().unwrap();
    let numbers: Vec<usize> = ran.iter().map(|(number, _)| *number).collect();
    assert_eq!(numbers, expected, "the jobs");
    assert_ne!(ran[0].1, thread::current().id());
    assert!(ran.iter().all(|(_, thread)| *thread == ran[0].1));
}

#[test]
fn a_job_that_panics_is_answered_as_aborted_and_the_next_ones_run() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-two-storeys");
    let backend = BackendThread::start(orchestrator(&user_data));

    let folder = project.path().to_path_buf();
    let opened = send(&backend, move |orchestrator| {
        orchestrator.open_project(&folder).map(|state| state.name)
    });
    let failed = send(&backend, |_| -> () { panic!("a job of this test panics") });
    let next = send(&backend, |orchestrator| {
        orchestrator.project_state().map(|state| state.name)
    });

    let opened = opened.recv_timeout(LIMIT).unwrap().unwrap().unwrap();
    assert_eq!(failed.recv_timeout(LIMIT), Ok(Err(JobAborted)));
    assert_eq!(next.recv_timeout(LIMIT).unwrap(), Ok(Ok(opened)));
}

#[test]
fn an_answer_that_panics_does_not_stop_the_queue() {
    let user_data = UserDataFolder::new();
    let backend = BackendThread::start(orchestrator(&user_data));

    backend.run(|_| (), |_| panic!("an answer of this test panics"));
    let next = send(&backend, |_| 1);

    assert_eq!(next.recv_timeout(LIMIT), Ok(Ok(1)));
}

#[test]
fn work_beside_the_queue_starts_after_the_jobs_sent_before_it_and_holds_up_none_after_it() {
    let user_data = UserDataFolder::new();
    let backend = BackendThread::start(orchestrator(&user_data));
    let (event, events) = channel();
    let (network, answered_by_network) = channel::<()>();

    let release = hold(&backend);
    let before = event.clone();
    backend.run(move |_| before.send("before").unwrap(), |_| {});
    let (started, ended) = (event.clone(), event.clone());
    backend.run_beside(
        move |orchestrator| {
            // A step of its own on the orchestrator, then the network without it.
            let projects = lock(orchestrator).recent_projects();
            started.send("beside starts").unwrap();
            let _ = answered_by_network.recv_timeout(LIMIT);
            projects.len()
        },
        move |projects| {
            assert_eq!(projects, Ok(0));
            ended.send("beside ends").unwrap();
        },
    );
    assert!(
        events.recv_timeout(MOMENT).is_err(),
        "it waits for its turn in the queue"
    );
    drop(release);
    assert_eq!(events.recv_timeout(LIMIT), Ok("before"));
    assert_eq!(events.recv_timeout(LIMIT), Ok("beside starts"));

    backend.run(move |_| event.send("after").unwrap(), |_| {});

    assert_eq!(events.recv_timeout(LIMIT), Ok("after"));
    network.send(()).unwrap();
    assert_eq!(events.recv_timeout(LIMIT), Ok("beside ends"));
}

#[test]
fn work_beside_the_queue_that_panics_with_the_orchestrator_is_aborted_and_the_queue_goes_on() {
    let user_data = UserDataFolder::new();
    let backend = BackendThread::start(orchestrator(&user_data));
    let (answer, answered) = channel();

    backend.run_beside(
        |orchestrator| -> () {
            let _orchestrator = lock(orchestrator);
            panic!("work beside the queue of this test panics");
        },
        move |result| answer.send(result).unwrap(),
    );

    assert_eq!(answered.recv_timeout(LIMIT), Ok(Err(JobAborted)));
    let next = send(&backend, |orchestrator| {
        orchestrator.recent_projects().len()
    });
    assert_eq!(next.recv_timeout(LIMIT), Ok(Ok(0)));
}

#[test]
fn the_mesh_store_answers_at_once_while_a_job_holds_the_orchestrator() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-two-storeys");
    let backend = BackendThread::start(orchestrator(&user_data));
    let folder = project.path().to_path_buf();
    let opened = send(&backend, move |orchestrator| {
        orchestrator.open_project(&folder)
    });
    let state = opened.recv_timeout(LIMIT).unwrap().unwrap().unwrap();
    let keys: Vec<String> = state
        .all_storeys_scene
        .meshes
        .into_iter()
        .map(|mesh| mesh.mesh_key)
        .collect();

    let release = hold(&backend);
    let (answer, answered) = channel();
    let store = backend.mesh_store().clone();
    let asked = keys.clone();
    thread::spawn(move || answer.send(store.meshes(&asked)));
    let found = answered.recv_timeout(LIMIT / 2);
    drop(release);

    let found = found.expect("the store does not wait for the job");
    assert!(found.missing.is_empty());
    let given: Vec<String> = found.meshes.into_iter().map(|(key, _)| key).collect();
    assert_eq!(given.len(), 3);
    assert_eq!(given, keys);
}

#[test]
fn finishing_waits_for_every_job_sent_before_and_takes_no_other() {
    let user_data = UserDataFolder::new();
    let project = fixture_project("valid-two-storeys");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(project.path()).unwrap();
    let backend = BackendThread::start(orchestrator);

    let release = hold(&backend);
    let moved = send(&backend, |orchestrator| {
        orchestrator.move_objects(&["wall-003".to_string()], [1.5, 0.0])
    });
    let releasing = thread::spawn(move || {
        thread::sleep(MOMENT);
        drop(release);
    });
    let orchestrator = backend.finish();

    // Answered already, not only on its way.
    let moved = moved.try_recv().expect("the move is done").unwrap();
    assert_eq!(moved.unwrap().status, ChangeStatus::Accepted);
    releasing.join().unwrap();
    let late = send(&backend, |_| ());
    assert_eq!(late.try_recv(), Ok(Err(JobAborted)));
    let (answer, late_beside) = channel();
    backend.run_beside(|_| (), move |result| answer.send(result).unwrap());
    assert_eq!(late_beside.try_recv(), Ok(Err(JobAborted)));
    drop(orchestrator);
}

#[test]
fn finishing_waits_for_a_step_beside_the_queue_and_lets_no_other_begin() {
    let user_data = UserDataFolder::new();
    let backend = BackendThread::start(orchestrator(&user_data));
    let (event, events) = channel();
    let (started, running) = channel();
    backend.run_beside(
        move |orchestrator| {
            let step = lock(orchestrator);
            started.send(()).unwrap();
            thread::sleep(MOMENT);
            event.send("step done").unwrap();
            drop(step);
            thread::sleep(MOMENT);
            let _next = lock(orchestrator);
            event.send("next step").unwrap();
        },
        |_| {},
    );
    running.recv_timeout(LIMIT).unwrap();

    let orchestrator = backend.finish();

    assert_eq!(events.try_recv(), Ok("step done"));
    assert!(events.recv_timeout(3 * MOMENT).is_err());
    drop(orchestrator);
    assert_eq!(events.recv_timeout(LIMIT), Ok("next step"));
}

#[test]
fn after_finishing_it_can_take_jobs_again_and_finish_once_more() {
    let user_data = UserDataFolder::new();
    let backend = BackendThread::start(orchestrator(&user_data));

    drop(backend.finish());
    // The app closes after its new version was installed: nothing is left to wait for.
    drop(backend.finish());
    assert_eq!(send(&backend, |_| ()).try_recv(), Ok(Err(JobAborted)));

    backend.resume();
    // Without effect while it takes jobs.
    backend.resume();
    let (first, second) = (send(&backend, |_| 1), send(&backend, |_| 2));
    drop(backend.finish());
    assert_eq!(first.try_recv(), Ok(Ok(1)));
    assert_eq!(second.try_recv(), Ok(Ok(2)));
}

/// The orchestrator for a step beside the queue, as the operations with network lock it.
fn lock(orchestrator: &Mutex<Orchestrator>) -> std::sync::MutexGuard<'_, Orchestrator> {
    orchestrator.lock().unwrap_or_else(PoisonError::into_inner)
}
