//! The Working Changes in the state of the project (#629), at Seam B (ADR 0001): each state,
//! whatever gave it, carries what [`Orchestrator::working_changes`] gives. They come from
//! comparing only the records that differ from the last commit; that they are those of the folder
//! and the commit loaded anew, the orchestrator of [`support`] checks with every state in every
//! test program ([`support::assert_fresh_working_changes`]). Here are long random sequences of
//! all that moves the project or its last commit, the AI, and Git that fails.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    ChangeStatus, MergeIntoMain, Orchestrator, OrchestratorError, ParameterSetting, ProjectState,
    PullOutcome, Stage, SwitchChoice, connect_remote, merge_into_main_finish,
    merge_into_main_start, pull_remote, push_remote,
};
use git2::{Repository, RepositoryInitOptions};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration, orchestrator,
    set_test_author, wall_from,
};

const WALL_001: &str = "objects/wall-001/object.json";

/// A new project in `folder` with a Model Commit of the wall wall-001.
fn committed_project(user_data: &UserDataFolder, folder: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    draw_wall(&mut orchestrator, 0.0);
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

fn draw_wall(orchestrator: &mut Orchestrator, y: f64) -> ProjectState {
    let result = orchestrator
        .create_wall(&wall_from([0.0, y], [6.0, y]))
        .unwrap();
    assert_accepted(&result);
    result.state
}

fn set_height(orchestrator: &mut Orchestrator, wall: &str, height: f64) -> ProjectState {
    let result = orchestrator
        .change_object_parameters(
            &[wall.to_string()],
            &[ParameterSetting::number("height", height)],
        )
        .unwrap();
    assert_accepted(&result);
    result.state
}

/// The IDs of the Working Changes in `state`, which says of no failure.
#[track_caller]
fn changed(state: &ProjectState) -> Vec<&str> {
    assert_eq!(state.working_changes_failure, None);
    let changes = state.working_changes.as_ref().expect("the state has them");
    let ids = changes.entries.iter();
    ids.map(|entry| entry.entity_id.as_str()).collect()
}

/// `state` carries what `working_changes` gives.
#[track_caller]
fn assert_carried(orchestrator: &Orchestrator, state: &ProjectState, step: &str) {
    assert_eq!(state.working_changes_failure, None, "after {step}");
    assert_eq!(
        state.working_changes,
        Some(orchestrator.working_changes().unwrap()),
        "after {step}"
    );
}

/// Commits everything in the project folder with `git`, beside Formwerk.
fn commit_outside(folder: &Path) {
    let repository = Repository::open(folder).unwrap();
    let mut index = repository.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.update_all(["*"], None).unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    let author = repository.signature().unwrap();
    repository
        .commit(Some("HEAD"), &author, &author, "Von Hand", &tree, &[&head])
        .unwrap();
}

#[test]
fn a_change_undo_redo_a_commit_and_a_switch_give_the_working_changes_with_the_state() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    assert_eq!(changed(&orchestrator.project_state().unwrap()), [""; 0]);

    let state = set_height(&mut orchestrator, "wall-001", 3.0);
    assert_eq!(changed(&state), ["wall-001"]);
    let changes = state.working_changes.unwrap();
    assert_eq!(changes.entries[0].parameters[0].path, "parameters.height");
    assert_eq!(changes.commit_blocked, None);

    let state = draw_wall(&mut orchestrator, 3.0);
    assert_eq!(changed(&state), ["wall-001", "wall-002"]);
    assert_eq!(
        changed(&orchestrator.undo().unwrap().state),
        ["wall-001"],
        "Rückgängig"
    );
    assert_eq!(
        changed(&orchestrator.redo().unwrap().state),
        ["wall-001", "wall-002"],
        "Wiederholen"
    );
    // A blocked change left the project, and its state has what there was.
    let blocked = orchestrator
        .create_wall(&wall_from([1.0, 1.0], [1.0, 1.0]))
        .unwrap();
    assert_eq!(blocked.status, ChangeStatus::Blocked);
    assert_eq!(changed(&blocked.state), ["wall-001", "wall-002"]);

    orchestrator.model_commit("Zwei Wände", "").unwrap();
    assert_eq!(changed(&orchestrator.project_state().unwrap()), [""; 0]);

    orchestrator.create_branch("variante", None).unwrap();
    set_height(&mut orchestrator, "wall-002", 3.5);
    let state = orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();
    assert_eq!(changed(&state), [""; 0]);
}

/// Edited by hand, the folder is another one than the open project until the next change: the
/// state read anew („Aktualisieren“) has the edit in its Working Changes, and so has one that
/// another choice for the views gives.
#[test]
fn an_edit_by_hand_shows_in_the_state_read_anew_and_stays_there() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let wall = fs::read_to_string(folder.path().join(WALL_001)).unwrap();

    folder.write(WALL_001, wall.replace("2.8", "2.6"));
    assert_eq!(
        changed(&orchestrator.project_state().unwrap()),
        ["wall-001"]
    );
    let state = orchestrator
        .choose_renovation_filter("renovation-filter-003")
        .unwrap();
    assert_eq!(changed(&state), ["wall-001"]);

    // A record that is no JSON is an error of the folder, which blocks the commit.
    folder.write(WALL_001, "{");
    let state = orchestrator.project_state().unwrap();
    let blocked = state.working_changes.unwrap().commit_blocked;
    assert!(blocked.is_some());

    folder.write(WALL_001, wall);
    assert_eq!(changed(&orchestrator.project_state().unwrap()), [""; 0]);
}

#[test]
fn a_change_after_the_first_loads_and_validates_nothing_for_the_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    draw_wall(&mut orchestrator, 3.0);
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    orchestrator.project_state().unwrap();
    let mut counts = |action: &mut dyn FnMut(&mut Orchestrator)| {
        orchestrator.profiled("change", |orchestrator| action(orchestrator));
        let profile = orchestrator.last_profile().unwrap();
        [Stage::Load, Stage::Validate].map(|stage| profile.stage(stage).count)
    };

    let height = counts(&mut |orchestrator| {
        set_height(orchestrator, "wall-001", 3.0);
    });
    let deletion = counts(&mut |orchestrator| {
        let result = orchestrator
            .delete_objects(&["wall-002".to_string()])
            .unwrap();
        assert_eq!(changed(&result.state), ["wall-001", "wall-002"]);
    });

    // One load and the checks of the kernel for the change itself, as without the Working Changes
    // (`profile.rs`); for the first component deleted the check of the last commit as well.
    assert_eq!((height, deletion), ([1, 1], [1, 4]));
}

/// With a last commit Git cannot read, nobody can tell the Working Changes. The change is made all
/// the same, and the state says why it has none. Without a repository there is no branch to give
/// out IDs for either, so changes are refused (#678), and the state says why as before.
#[test]
fn where_git_fails_the_state_says_why_it_has_no_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let assert_failed = |orchestrator: &Orchestrator, state: &ProjectState| {
        let Err(error) = orchestrator.working_changes() else {
            panic!("Git should fail");
        };
        assert!(matches!(error, OrchestratorError::VersionControl { .. }));
        assert_eq!(state.working_changes, None);
        assert_eq!(state.working_changes_failure, Some(error.to_string()));
    };

    // `HEAD` names a commit that is not there.
    let head = folder.path().join(".git/refs/heads/main");
    let commit = fs::read_to_string(&head).unwrap();
    fs::write(&head, format!("{}\n", "1".repeat(40))).unwrap();
    let state = set_height(&mut orchestrator, "wall-001", 3.0);
    assert_failed(&orchestrator, &state);
    fs::write(&head, commit).unwrap();
    let state = orchestrator.project_state().unwrap();
    assert_eq!(changed(&state), ["wall-001"]);

    let git = folder.path().join(".git");
    fs::create_dir_all(folder.path().join(".cache")).unwrap();
    fs::rename(&git, folder.path().join(".cache/git-weg")).unwrap();
    let refused = [
        orchestrator.create_wall(&wall_from([0.0, 3.0], [6.0, 3.0])),
        orchestrator.undo(),
    ];
    for result in refused {
        assert!(matches!(
            result,
            Err(OrchestratorError::VersionControl { .. })
        ));
    }
    assert_failed(&orchestrator, &orchestrator.project_state().unwrap());

    fs::rename(folder.path().join(".cache/git-weg"), &git).unwrap();
    let state = draw_wall(&mut orchestrator, 3.0);
    assert_eq!(changed(&state), ["wall-001", "wall-002"]);
}

#[test]
fn a_change_of_the_ai_gives_the_working_changes_with_the_state() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project(&user_data, &folder);
    let wall = r#"[
        { "toolCalls": [{ "name": "propose_change", "arguments": { "change": {
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [0.0, 5.0], "end": [4.0, 5.0],
            "parameters": [
                { "key": "height", "value": 2.8 },
                { "key": "thickness", "value": 0.24 }
            ]
        } } }] },
        { "text": "Angelegt." }
    ]"#;
    let provider = Arc::new(ScriptedProvider::from_json(wall).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider);
    let orchestrator = Mutex::new(orchestrator);

    let order = AiOrder {
        max_rounds: None,
        text: "Lege eine Wand an".to_string(),
        mode: AiMode::FullAccess,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let mut orchestrator = orchestrator.into_inner().unwrap();
    let state = orchestrator.project_state().unwrap();
    assert_eq!(changed(&state), ["wall-002"]);
    assert_carried(&orchestrator, &state, "the change of the AI");
    let state = orchestrator.undo().unwrap().state;
    assert_eq!(changed(&state), [""; 0]);
}

/// Pseudo-random numbers, the same in every run (xorshift64*).
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % end
    }
}

/// Two computers with one Remote: the first one's project is under test, the other one pushes.
struct Computers {
    mine: Mutex<Orchestrator>,
    folder: ProjectFixture,
    other: Mutex<Orchestrator>,
    random: Random,
    /// How many walls were drawn and branches created, for a place and a name of their own.
    made: usize,
}

impl Computers {
    fn mine(&mut self) -> &mut Orchestrator {
        self.mine.get_mut().unwrap()
    }

    fn next_y(&mut self) -> f64 {
        self.made += 1;
        3.0 * self.made as f64
    }

    /// The ID of some wall of the open project, `None` without one.
    fn some_wall(&mut self) -> Option<String> {
        let list = self.mine().component_list().unwrap();
        let walls: Vec<_> = list
            .into_iter()
            .filter(|entry| entry.object_type == "wall")
            .map(|entry| entry.id)
            .collect();
        (!walls.is_empty()).then(|| walls[self.random.below(walls.len())].clone())
    }

    fn current_branch(&mut self) -> String {
        let branches = self.mine().branches().unwrap();
        let current = branches.into_iter().find(|branch| branch.current);
        current.unwrap().name
    }

    /// Settles the merge that runs, with the values of the current branch.
    fn finish_merge(&mut self) -> Option<ProjectState> {
        let mine = self.mine();
        let _ = mine.merge_keep_all();
        let _ = mine.merge_take_all_without_conflict();
        let finished = mine.merge_finish().ok();
        if finished.is_none() {
            mine.merge_abort();
        }
        finished
    }

    /// The other branches than `current`, the first of them at random.
    fn others_than(&mut self, current: &str) -> Vec<String> {
        let branches = self.mine().branches().unwrap();
        let mut others: Vec<_> = branches
            .into_iter()
            .map(|branch| branch.name)
            .filter(|name| name != current)
            .collect();
        if !others.is_empty() {
            let first = self.random.below(others.len());
            others.rotate_left(first);
        }
        others
    }

    /// Merges the first other branch with something new into `main`, where its objects get
    /// their Main IDs. A merge needs a state without Working Changes.
    fn merge_into_main(&mut self) -> (String, Option<ProjectState>) {
        let _ = self.mine().model_commit("Vor dem Merge", "");
        let _ = self.mine().switch_branch("main", None);
        for source in self.others_than("main") {
            if let Ok(MergeIntoMain::Merging { .. }) = merge_into_main_start(&self.mine, &source) {
                let mine = self.mine();
                let _ = mine.merge_keep_all();
                let _ = mine.merge_take_all_without_conflict();
                if let Ok(MergeIntoMain::Finished { project }) = merge_into_main_finish(&self.mine)
                {
                    return (format!("{source} merged into main"), Some(*project));
                }
            }
            self.mine().merge_abort();
        }
        ("nothing merged into main".into(), None)
    }

    /// Merges the first other branch with something new into a Model Branch: the current one,
    /// or some other on `main`.
    fn merge_into_a_branch(&mut self) -> (String, Option<ProjectState>) {
        let _ = self.mine().model_commit("Vor dem Merge", "");
        if self.current_branch() == "main" {
            let Some(branch) = self.others_than("main").into_iter().next() else {
                return ("nothing".into(), None);
            };
            let _ = self.mine().switch_branch(&branch, None);
        }
        let current = self.current_branch();
        for source in self.others_than(&current) {
            if self.mine().merge_start(&source).is_ok() {
                let state = self.finish_merge();
                return (format!("the merge of {source} into {current}"), state);
            }
        }
        (format!("nothing to merge into {current}"), None)
    }

    /// Does something at random and says what, with the state it gave; `None` if it gives none.
    fn step(&mut self) -> (String, Option<ProjectState>) {
        let discard = Some(SwitchChoice::Discard);
        let height = 2.0 + self.random.below(20) as f64 / 10.0;
        match self.random.below(20) {
            0 | 1 => {
                let y = self.next_y();
                let wall = wall_from([0.0, y], [6.0, y]);
                let result = self.mine().create_wall(&wall);
                ("a new wall".into(), result.ok().map(|it| it.state))
            }
            2..=4 => match self.some_wall() {
                // An error if it was deleted by hand.
                Some(wall) => {
                    let setting = ParameterSetting::number("height", height);
                    let result = self
                        .mine()
                        .change_object_parameters(std::slice::from_ref(&wall), &[setting]);
                    let state = result.ok().map(|it| it.state);
                    (format!("{wall} {height} m high"), state)
                }
                None => ("nothing".into(), None),
            },
            5 => match self.some_wall() {
                Some(wall) => {
                    let result = self.mine().delete_objects(std::slice::from_ref(&wall));
                    (format!("{wall} deleted"), result.ok().map(|it| it.state))
                }
                None => ("nothing".into(), None),
            },
            6..=8 => {
                let result = self.mine().undo();
                ("Rückgängig".into(), result.ok().map(|it| it.state))
            }
            9 => {
                let result = self.mine().redo();
                ("Wiederholen".into(), result.ok().map(|it| it.state))
            }
            10 | 11 => {
                let made = self.mine().model_commit("Stand", "").is_ok();
                (format!("a Model Commit ({made})"), None)
            }
            12 => {
                self.made += 1;
                let name = format!("variante-{}", self.made);
                let made = self.mine().create_branch(&name, None).is_ok();
                (format!("the new branch {name} ({made})"), None)
            }
            13 => {
                let branches = self.mine().branches().unwrap();
                let name = branches[self.random.below(branches.len())].name.clone();
                let choice = if self.random.below(2) == 0 {
                    discard
                } else {
                    Some(SwitchChoice::Commit {
                        title: "Vor dem Wechsel".to_string(),
                        description: String::new(),
                    })
                };
                let result = self.mine().switch_branch(&name, choice);
                (format!("the switch to {name}"), result.ok())
            }
            14 => self.merge_into_main(),
            15 => self.merge_into_a_branch(),
            // The other computer pushes a wall, and this one pulls.
            16 => {
                let pulled = pull_remote(&self.other, discard.clone());
                if matches!(pulled, Ok(PullOutcome::Merging { .. })) {
                    self.other.get_mut().unwrap().merge_abort();
                }
                let y = self.next_y();
                let other = self.other.get_mut().unwrap();
                let _ = other.create_wall(&wall_from([0.0, y], [6.0, y]));
                let _ = other.model_commit("Zweiter Rechner", "");
                let pushed = push_remote(&self.other).is_ok();
                let step = format!("a Pull (pushed: {pushed})");
                match pull_remote(&self.mine, discard) {
                    Ok(PullOutcome::FastForwarded { project }) => (step, Some(*project)),
                    Ok(PullOutcome::Merging { .. }) => (step, self.finish_merge()),
                    _ => (step, None),
                }
            }
            // By hand in the folder: a wall edited, deleted, or as it was in the last commit.
            17 | 18 => {
                let Some(wall) = self.some_wall() else {
                    return ("nothing".into(), None);
                };
                let path = format!("objects/{wall}/object.json");
                let file = self.folder.path().join(&path);
                let what = self.random.below(3);
                match (what, fs::read_to_string(&file)) {
                    (0, Ok(text)) => {
                        let mut json: serde_json::Value = serde_json::from_str(&text).unwrap();
                        json["parameters"]["height"] = height.into();
                        fs::write(&file, json.to_string()).unwrap();
                    }
                    (1, Ok(_)) => fs::remove_file(&file).unwrap(),
                    _ => {
                        let repository = Repository::open(self.folder.path()).unwrap();
                        let tree = repository.head().unwrap().peel_to_tree().unwrap();
                        if let Ok(entry) = tree.get_path(Path::new(&path)) {
                            let blob = repository.find_blob(entry.id()).unwrap();
                            fs::write(&file, blob.content()).unwrap();
                        }
                    }
                }
                (format!("the edit {what} of {path} by hand"), None)
            }
            _ => {
                commit_outside(self.folder.path());
                ("a commit beside Formwerk".into(), None)
            }
        }
    }
}

/// After every step the state it gave, and the one read anew, have the Working Changes that
/// loading the folder and the commit gives (the check of [`support`]).
#[test]
fn random_sequences_of_all_that_moves_the_project_give_the_working_changes_with_each_state() {
    let mut states = 0;
    let mut with_changes = 0;
    let mut gave_a_state = Vec::new();
    for sequence in 0..4 {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let remote = ProjectFixture::empty_folder("remote.git");
        let address = remote.path().to_string_lossy().into_owned();
        let options = &mut RepositoryInitOptions::new();
        Repository::init_opts(remote.path(), options.bare(true).initial_head("main")).unwrap();
        let mine = Mutex::new(committed_project(&user_data, &folder));
        connect_remote(&mine, &address).unwrap();
        let other_folder = ProjectFixture::empty_folder("Zweiter Rechner");
        Repository::clone(&address, other_folder.path()).unwrap();
        set_test_author(other_folder.path());
        let mut other = orchestrator(&user_data);
        other.open_project(other_folder.path()).unwrap();
        let mut computers = Computers {
            mine,
            folder,
            other: Mutex::new(other),
            random: Random(0x629 + sequence * 7919),
            made: 0,
        };

        let mut history = Vec::new();
        for _ in 0..45 {
            let (step, state) = computers.step();
            if state.is_some() {
                gave_a_state.push(step.clone());
            }
            history.push(step);
            let steps = format!("sequence {sequence}: {history:#?}");
            let mine = computers.mine();
            if let Some(state) = &state {
                assert_carried(mine, state, &steps);
            }
            let read = mine.project_state().unwrap();
            assert_carried(mine, &read, &steps);
            states += 1 + usize::from(state.is_some());
            with_changes += usize::from(!changed(&read).is_empty());
        }
    }
    // Otherwise it would hold without comparing much.
    assert!(
        states > 250 && with_changes > 40,
        "{states}, {with_changes}"
    );
    for step in [
        "a new wall",
        " high",
        " deleted",
        "Rückgängig",
        "Wiederholen",
        "the switch to ",
        "the merge of ",
        " merged into main",
        "a Pull",
    ] {
        assert!(
            gave_a_state.iter().any(|given| given.contains(step)),
            "no state of {step:?}: {gave_a_state:#?}"
        );
    }
}
