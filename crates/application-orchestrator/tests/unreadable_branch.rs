//! The current branch cannot be read (#678), at Seam B (ADR 0001): the version control is real
//! Git whose `current_branch` fails when the test says so ([`UnreadableBranch`]). Without the
//! branch nobody knows whether a new ID is a Main ID or a Branch ID, so a change, opening and
//! the AI say so and write nothing; once it can be read again, the same goes through with a
//! Branch ID. Where something is written already or only checked, the ID-Schema stays the one
//! from before. The random parts come from the fixed sequence with seed 1 (`m23ynw`, `02smkj`,
//! …). Like `branch_ids.rs`, this test program hides the machine's Git configuration and sets
//! the author in each repository.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiDecision, AiMode, AiOrder, AiOrderEnd, run_ai_order,
};
use application_orchestrator::{
    ChangeOperation, ChangeResult, Orchestrator, OrchestratorError, ProjectState,
};
use serde_json::json;

mod support;
use support::unreadable_branch::{UNREADABLE, UnreadableBranch};
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

#[test]
fn a_change_in_a_branch_that_cannot_be_read_is_refused_and_goes_through_afterwards() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let mut orchestrator = in_branch(&user_data, &folder, &git);
    let before = files(folder.path());
    let wall = wall_from([0.0, 3.0], [4.0, 3.0]);

    git.fails_once();
    let refused = orchestrator.create_wall(&wall).unwrap_err();

    assert_unreadable(&refused);
    assert_eq!(files(folder.path()), before);

    let created = created(&orchestrator.create_wall(&wall).unwrap());
    assert_eq!(created, "wall~DV-m23ynw");
}

/// The Line Types are missing, so opening gives out IDs.
#[test]
fn a_project_whose_branch_cannot_be_read_does_not_open_and_opens_afterwards() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let mut orchestrator = in_branch(&user_data, &folder, &git);
    orchestrator.close_project();
    std::fs::remove_file(folder.path().join("cad/line-types.json")).unwrap();
    let before = files(folder.path());

    git.fails_when(|| true);
    let refused = orchestrator.open_project(folder.path()).unwrap_err();

    assert_unreadable(&refused);
    assert_eq!(files(folder.path()), before);

    git.is_readable_again();
    orchestrator.open_project(folder.path()).unwrap();
    let line_types = std::fs::read_to_string(folder.path().join("cad/line-types.json")).unwrap();
    assert!(
        line_types.contains(r#""id": "line-type~DV-m23ynw""#),
        "{line_types}"
    );
}

/// Whichever reading of the branch fails while the project opens, the first, the last or one in
/// between: it does not open and nothing is written or committed, or it opens as always. Here a
/// migration of `skizze` and the completion of the Line Types would write.
#[test]
fn an_opening_is_whole_or_writes_nothing_whichever_reading_fails() {
    for_each_reading(|git, failing| {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let mut orchestrator = in_branch(&user_data, &folder, git);
        orchestrator.close_project();
        branch_from_before(&folder, "skizze");
        std::fs::remove_file(folder.path().join("cad/line-types.json")).unwrap();
        let before = (files(folder.path()), heads(folder.path()));

        let failed = git.fails_at(failing);
        match orchestrator.open_project(folder.path()) {
            Err(error) => {
                assert_unreadable(&error);
                assert_eq!((files(folder.path()), heads(folder.path())), before);
            }
            Ok(state) => {
                assert_eq!(state.id_migration_pending, None);
                assert_ne!(heads(folder.path()), before.1, "`skizze` is migrated");
                let path = folder.path().join("cad/line-types.json");
                let line_types = std::fs::read_to_string(path).unwrap();
                assert!(line_types.contains("line-type~DV-"), "{line_types}");
            }
        }
        failed.load(Ordering::Relaxed)
    });
}

/// The question about the Working Changes of a branch from before the ID system is asked, or the
/// project does not open: without the question the branch would give out Main IDs.
#[test]
fn an_opening_does_not_lose_the_question_whichever_reading_fails() {
    for_each_reading(|git, failing| {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let mut orchestrator = in_branch(&user_data, &folder, git);
        orchestrator.switch_branch("main", None).unwrap();
        orchestrator.close_project();
        branch_from_before(&folder, "skizze");
        set_head(&folder, "skizze");
        let project = folder.path().join("project.json");
        let text = std::fs::read_to_string(&project).unwrap();
        std::fs::write(&project, text.replacen("Musterhaus", "Neubau", 1)).unwrap();
        let before = (files(folder.path()), heads(folder.path()));

        let failed = git.fails_at(failing);
        match orchestrator.open_project(folder.path()) {
            Err(error) => {
                assert_unreadable(&error);
                assert_eq!((files(folder.path()), heads(folder.path())), before);
            }
            Ok(state) => assert_eq!(state.id_migration_pending.as_deref(), Some("skizze")),
        }
        failed.load(Ordering::Relaxed)
    });
}

/// The switch knows the branch it goes to: one from before the ID system is migrated and gives out
/// Branch IDs, also if nothing can read the branch right after the checkout.
#[test]
fn a_branch_from_before_is_migrated_after_a_switch_although_it_cannot_be_read() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let mut orchestrator = in_branch(&user_data, &folder, &git);
    orchestrator.switch_branch("main", None).unwrap();
    branch_from_before(&folder, "skizze");
    let before = heads(folder.path());

    let head = folder.path().join(".git/HEAD");
    git.fails_when(move || {
        std::fs::read_to_string(&head)
            .unwrap()
            .contains("refs/heads/skizze")
    });
    let state = orchestrator.switch_branch("skizze", None).unwrap();
    git.is_readable_again();

    assert_eq!(state.id_migration_pending, None);
    let after = heads(folder.path());
    assert_eq!(after["HEAD"], "refs/heads/skizze");
    assert_ne!(after["refs/heads/skizze"], before["refs/heads/skizze"]);
    let wall = created(
        &orchestrator
            .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
            .unwrap(),
    );
    assert!(wall.starts_with("wall~"), "{wall}");
}

/// Nobody knows whether the branch from before has Working Changes: the project opens, the question
/// stands with this reason, and trying again migrates the branch.
#[test]
fn a_branch_from_before_whose_changes_cannot_be_read_waits_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let mut orchestrator = in_branch(&user_data, &folder, &git);
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator.close_project();
    branch_from_before(&folder, "skizze");
    set_head(&folder, "skizze");
    let before = heads(folder.path());

    git.changes_fail(true);
    let state = orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(state.id_migration_pending.as_deref(), Some("skizze"));
    let failure = state.id_migration_failure.unwrap();
    assert!(failure.contains("Working Changes"), "{failure}");
    assert!(failure.contains(UNREADABLE), "{failure}");
    assert_eq!(heads(folder.path()), before);

    git.changes_fail(false);
    let state = orchestrator.migrate_current_branch(None).unwrap();

    assert_eq!(state.id_migration_pending, None);
    assert_eq!(state.id_migration_failure, None);
    let skizze = "refs/heads/skizze";
    assert_ne!(heads(folder.path())[skizze], before[skizze]);
}

/// The wall is written when the branch cannot be read any more: the change counts, and the open
/// state keeps its ID-Schema ([`support::assert_as_on_disk`]).
#[test]
fn a_change_already_written_keeps_the_id_schema_it_was_made_with() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let mut orchestrator = in_branch(&user_data, &folder, &git);
    let wall = folder.path().join("objects/wall~DV-m23ynw");

    git.fails_when(move || wall.exists());
    let first = orchestrator
        .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
        .unwrap();
    git.is_readable_again();
    let second = orchestrator
        .create_wall(&wall_from([0.0, 6.0], [4.0, 6.0]))
        .unwrap();

    assert_eq!(created(&first), "wall~DV-m23ynw");
    assert_eq!(created(&second), "wall~DV-02smkj");
}

#[test]
fn the_error_of_a_branch_id_on_main_stays_while_the_branch_cannot_be_read() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let mut orchestrator = in_branch(&user_data, &folder, &git);
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 3.0], [4.0, 3.0]))
            .unwrap(),
    );
    git2::Repository::open(folder.path())
        .unwrap()
        .set_head("refs/heads/main")
        .unwrap();
    let state = orchestrator.open_project(folder.path()).unwrap();
    assert!(names_branch_id_on_main(&state));

    git.fails_when(|| true);

    let state = orchestrator.project_state().unwrap();
    assert!(names_branch_id_on_main(&state));
}

#[test]
fn accepting_a_proposal_in_a_branch_that_cannot_be_read_is_refused_and_works_afterwards() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let orchestrator = with_ai(in_branch(&user_data, &folder, &git), &proposing_a_wall());
    run(&orchestrator, AiMode::Approval);
    let before = files(folder.path());
    let accept = || {
        orchestrator
            .lock()
            .unwrap()
            .decide_ai_entries(&[1], AiDecision::Accept)
    };

    git.fails_once();
    let refused = accept().unwrap_err();

    assert_unreadable(&refused);
    assert_eq!(files(folder.path()), before);
    assert_eq!(created(&accept().unwrap()), "wall~DV-m23ynw");
}

/// The AI reads why, and may propose the same again.
#[test]
fn a_proposal_in_a_branch_that_cannot_be_read_gets_the_reason_and_works_afterwards() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let provider = proposing_a_wall_times(2);
    let orchestrator = with_ai(in_branch(&user_data, &folder, &git), &provider);

    // The first proposal belongs to the first answer of the AI.
    let asked = provider.clone();
    git.fails_when(move || asked.requests().len() == 1);
    run(&orchestrator, AiMode::FullAccess);

    let requests = provider.requests();
    let results: Vec<&String> = requests[1..]
        .iter()
        .map(|request| match request.messages.last() {
            Some(AiMessage::ToolResults { results }) => &results[0].content,
            other => panic!("the last message should hold a tool result, is {other:?}"),
        })
        .collect();
    assert!(results[0].contains(UNREADABLE), "{}", results[0]);
    assert!(
        results[1].contains("Wand wall~DV-m23ynw erstellt"),
        "{}",
        results[1]
    );
    assert!(folder.path().join("objects/wall~DV-m23ynw").exists());
}

#[test]
fn full_access_in_a_branch_that_cannot_be_read_writes_nothing_and_says_so() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let provider = proposing_a_wall();
    let orchestrator = with_ai(in_branch(&user_data, &folder, &git), &provider);
    let before = files(folder.path());

    // The AI has answered when the order applies what it proposed.
    git.fails_when(move || provider.requests().len() == 2);
    let end = run(&orchestrator, AiMode::FullAccess);

    let failures = failures(&end);
    assert!(
        matches!(&failures[..], [failure] if failure.contains(UNREADABLE)),
        "{failures:?}"
    );
    assert_eq!(files(folder.path()), before);
}

/// The change of the AI is written when the branch cannot be read any more: its Provenance Log
/// gives out no ID and is not lost.
#[test]
fn the_provenance_log_of_a_change_already_written_does_not_need_the_branch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let git = UnreadableBranch::new();
    let orchestrator = with_ai(in_branch(&user_data, &folder, &git), &proposing_a_wall());
    let wall = folder.path().join("objects/wall~DV-m23ynw");

    git.fails_when(move || wall.exists());
    let end = run(&orchestrator, AiMode::FullAccess);

    assert_eq!(failures(&end), [""; 0]);
    let files = files(folder.path());
    let logs = files
        .keys()
        .filter(|path| path.starts_with("provenance/ai"))
        .count();
    assert_eq!(logs, 1, "{:?}", files.keys());
}

/// The operation says that the branch cannot be read, why, and what to do.
#[track_caller]
fn assert_unreadable(error: &OrchestratorError) {
    let OrchestratorError::VersionControl { message } = error else {
        panic!("an error of the version control, is {error:?}");
    };
    for part in ["Der Branch in „", UNREADABLE, "noch einmal", "neu öffnen"] {
        assert!(message.contains(part), "{part}: {message}");
    }
}

fn names_branch_id_on_main(state: &ProjectState) -> bool {
    state
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.code.as_deref() == Some("branchIdOnMain"))
}

/// Calls `opening` with a version control and the number of the reading that has to fail, from the
/// first on, until it says that there was no such reading any more.
fn for_each_reading(opening: impl Fn(&UnreadableBranch, usize) -> bool) {
    for failing in 0.. {
        if !opening(&UnreadableBranch::new(), failing) {
            assert!(failing > 1, "the branch is read more than once");
            return;
        }
    }
}

/// What HEAD names and the last commit of each local branch of the project in `folder`.
fn heads(folder: &Path) -> BTreeMap<String, String> {
    let repository = git2::Repository::open(folder).unwrap();
    let mut heads: BTreeMap<String, String> = repository
        .references_glob("refs/heads/*")
        .unwrap()
        .map(|reference| {
            let reference = reference.unwrap();
            let tip = reference.target().unwrap().to_string();
            (reference.name().unwrap().to_string(), tip)
        })
        .collect();
    let head = repository.find_reference("HEAD").unwrap();
    let head = head.symbolic_target().unwrap().to_string();
    heads.insert("HEAD".to_string(), head);
    heads
}

/// Makes the branch `name` at the last commit of `main`, by Git alone: without a Branch Code, as
/// before the ID system.
fn branch_from_before(folder: &ProjectFixture, name: &str) {
    let repository = git2::Repository::open(folder.path()).unwrap();
    let main = repository.refname_to_id("refs/heads/main").unwrap();
    let main = repository.find_commit(main).unwrap();
    repository.branch(name, &main, false).unwrap();
}

/// Makes `name` the current branch, by Git alone; the files stay.
fn set_head(folder: &ProjectFixture, name: &str) {
    git2::Repository::open(folder.path())
        .unwrap()
        .set_head(&format!("refs/heads/{name}"))
        .unwrap();
}

/// Every file of the project in `folder` with its content, without those of Git.
fn files(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn collect(folder: &Path, root: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_file() {
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                files.insert(relative, std::fs::read(&path).unwrap());
            } else if path != root.join(".git") {
                collect(&path, root, files);
            }
        }
    }
    let mut files = BTreeMap::new();
    collect(folder, folder, &mut files);
    files
}

/// A new project in `folder` with a wall in its first Model Commit, open in the branch
/// `dachvariante` with the Branch Code `DV`, over the version control `git`.
fn in_branch(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
    git: &UnreadableBranch,
) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = support::orchestrator_over(FakeEngine::new(), git.clone(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    orchestrator
}

fn with_ai(
    mut orchestrator: Orchestrator,
    provider: &Arc<ScriptedProvider>,
) -> Mutex<Orchestrator> {
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    Mutex::new(orchestrator)
}

/// An AI that proposes a wall, then answers.
fn proposing_a_wall() -> Arc<ScriptedProvider> {
    proposing_a_wall_times(1)
}

/// An AI that proposes the same wall in each of `rounds` rounds, then answers.
fn proposing_a_wall_times(rounds: usize) -> Arc<ScriptedProvider> {
    let propose = json!({ "toolCalls": [{
        "name": "propose_change",
        "arguments": { "change": {
            "type": "createWall", "baseStorey": "storey-ground",
            "start": [0.0, 3.0], "end": [4.0, 3.0],
            "parameters": [
                { "key": "height", "value": 2.8 },
                { "key": "thickness", "value": 0.24 }
            ]
        } }
    }] });
    let mut script = vec![propose; rounds];
    script.push(json!({ "text": "Fertig." }));
    Arc::new(ScriptedProvider::from_json(&json!(script).to_string()).unwrap())
}

fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: "Wand".to_string(),
        mode,
        provider: None,
        model: None,
    };
    run_ai_order(orchestrator, &order, &AiCancel::new())
}

/// What `end` tells the user went wrong.
fn failures(end: &AiOrderEnd) -> Vec<&str> {
    end.lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::System { ok: false, text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The ID of the one Project Entity the accepted change `result` created.
fn created(result: &ChangeResult) -> String {
    assert_accepted(result);
    let created: Vec<String> = result
        .entries
        .iter()
        .filter(|entry| entry.operation == ChangeOperation::Created)
        .map(|entry| entry.entity_id.clone())
        .collect();
    assert_eq!(created.len(), 1, "{created:?}");
    created.into_iter().next().unwrap()
}
