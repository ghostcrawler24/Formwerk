//! The merge of a Model Branch into the current one (#363, ADR 0016), at Seam B (ADR 0001):
//! with a temporary project folder, the real Project Kernel and real libgit2, from the start
//! to the merge commit with two parents. The merge lives in memory until it is finished;
//! aborting it changes nothing. Like `branches.rs`, this test program hides the machine's Git
//! configuration and sets the author in each repository.

use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    MergeAnswer, MergeEntryKind, MergeEntryStatus, MergeResultOperation, NewWindow, OpeningAnchor,
    OpeningMove, Orchestrator, ParameterSetting, ParameterState, WallSide,
};
use git2::{Oid, Repository};
use project_kernel::{ProvenanceDecision, load_project};
use serde_json::Value;

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, folder_contents,
    hide_machine_git_configuration, set_test_author, wall_from,
};

#[test]
fn a_merge_without_a_contradiction_ends_in_a_merge_commit_with_both_branches_as_parents() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, on_main, on_variante) =
        variante_thicker_main_higher(&user_data, &folder);

    let state = orchestrator.merge_start("variante").unwrap();

    assert_eq!(
        (state.source.as_str(), state.target.as_str()),
        ("variante", "main")
    );
    assert_eq!(
        entries(&state.step1),
        [("chg:wall-001", "parameters.height")]
    );
    assert_eq!(
        entries(&state.step2),
        [("chg:wall-001", "parameters.thickness")]
    );
    assert_eq!(state.step1[0].kind, MergeEntryKind::Updated);
    assert_eq!(state.step1[0].name, "Wand");
    assert_eq!(state.step1[0].status, MergeEntryStatus::Open);
    assert!(!state.step1_done);
    assert!(state.result.is_none());
    assert_eq!(orchestrator.merge_state().unwrap(), Some(state));

    let state = orchestrator.merge_keep_all().unwrap();
    assert_eq!(
        state.step1[0].status,
        MergeEntryStatus::Decided {
            answer: MergeAnswer::Keep
        }
    );
    assert!(state.result.is_none(), "the result waits for step 2");

    let state = orchestrator.merge_take_all_without_conflict().unwrap();
    let result = state.result.as_ref().expect("both steps are done");
    assert_eq!(
        result
            .entries
            .iter()
            .map(|entry| (
                entry.entity_id.as_str(),
                entry.operation,
                entry
                    .parameters
                    .iter()
                    .map(|parameter| parameter.path.as_str())
                    .collect::<Vec<_>>()
            ))
            .collect::<Vec<_>>(),
        [(
            "wall-001",
            MergeResultOperation::Updated,
            vec!["parameters.height", "parameters.thickness"]
        )]
    );
    assert!(result.can_finish);

    let state = orchestrator.merge_finish().unwrap();

    let wall = &state.scenes[0].walls[0];
    assert_eq!((wall.height, wall.thickness), (3.0, 0.3));
    assert_eq!(state.undo, None);
    assert_eq!(orchestrator.merge_state().unwrap(), None);
    let repository = Repository::open(folder.path()).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(
        head.parent_ids()
            .map(|id| id.to_string())
            .collect::<Vec<_>>(),
        [on_main.clone(), on_variante.clone()]
    );
    assert_eq!(head.message(), Some("Merge variante in main\n"));
    let provenance = merge_provenance(folder.path());
    assert_eq!(provenance["target"], "main");
    assert_eq!(provenance["source"], "variante");
    assert_eq!(provenance["targetCommit"], on_main.as_str());
    assert_eq!(provenance["sourceCommit"], on_variante.as_str());
    assert_eq!(
        provenance["answers"]["step2"][0]["decision"],
        Value::from("take")
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    // The source stays as it was.
    let variante = orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.name == "variante")
        .unwrap();
    assert_eq!(variante.commit_id, Some(on_variante));
    let merge_base = repository
        .merge_base(head.id(), Oid::from_str(&on_main).unwrap())
        .unwrap();
    assert_eq!(merge_base.to_string(), on_main);
}

#[test]
fn a_change_taken_back_in_step_one_leaves_the_common_state_of_that_wall_in_the_project() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, _) = variante_thicker_main_higher(&user_data, &folder);
    orchestrator.merge_start("variante").unwrap();

    // The height of main is taken back; the thickness of variante is taken.
    let state = orchestrator
        .merge_answer("chg:wall-001", MergeAnswer::Revert)
        .unwrap();
    assert_eq!(
        state.step1[0].status,
        MergeEntryStatus::Decided {
            answer: MergeAnswer::Revert
        }
    );
    orchestrator
        .merge_answer("chg:wall-001", MergeAnswer::Take)
        .unwrap();
    let state = orchestrator.merge_finish().unwrap();

    let wall = &state.scenes[0].walls[0];
    assert_eq!((wall.height, wall.thickness), (2.8, 0.3));
    let provenance = merge_provenance(folder.path());
    assert_eq!(
        provenance["answers"]["step1"][0]["decision"],
        Value::from("revert")
    );
}

#[test]
fn working_changes_block_the_start_of_a_merge() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, _) = variante_thicker_main_higher(&user_data, &folder);
    set_wall_parameter(&mut orchestrator, "height", 3.5);

    let error = orchestrator.merge_start("variante").unwrap_err();

    assert_eq!(
        error.to_string(),
        "Ein Merge braucht einen Stand ohne Working Changes: Erst committen oder verwerfen."
    );
    assert_eq!(orchestrator.merge_state().unwrap(), None);
}

/// The log of a lapsed AI Change Set is a new file under `provenance/` (Story 74): alone it
/// does not block a merge; it stays in the folder and comes into the merge commit once.
#[test]
fn the_log_of_a_lapsed_ai_change_set_blocks_no_merge_and_comes_into_its_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, _) = variante_thicker_main_higher(&user_data, &folder);
    let storey = orchestrator.project_state().unwrap().storeys[0].id.clone();
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(
            ScriptedProvider::from_json(&format!(
                r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Fertig." }} ]"#,
                propose_wall_on(&storey)
            ))
            .unwrap(),
        ),
    );
    let orchestrator = Mutex::new(orchestrator);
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
    let mut orchestrator = orchestrator.into_inner().unwrap();
    // The set lapses with the switch; its log comes along back to `main`.
    orchestrator.switch_branch("variante", None).unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    let log = provenance_logs(folder.path());
    assert_eq!(log.len(), 1, "{log:?}");

    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap();

    assert_eq!(provenance_logs(folder.path()), log);
    let repository = Repository::open(folder.path()).unwrap();
    let tree = repository.head().unwrap().peel_to_tree().unwrap();
    assert!(tree.get_path(Path::new(&log[0].0)).is_ok());
    assert!(
        repository
            .statuses(None)
            .unwrap()
            .iter()
            .all(|entry| entry.status().is_ignored()),
        "nothing left as a Working Change"
    );
}

#[test]
fn a_branch_without_a_commit_that_the_current_one_lacks_has_nothing_to_merge() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    // The new branch has the commit of its Branch Code (#455), `main` none that it lacks.
    orchestrator.create_branch("variante", None).unwrap();

    let error = orchestrator.merge_start("main").unwrap_err();

    assert_eq!(
        error.to_string(),
        "Es gibt nichts zu mergen: „main“ hat keinen Commit, der nicht schon in „variante“ ist."
    );
    assert_eq!(
        orchestrator
            .merge_start("variante")
            .unwrap_err()
            .to_string(),
        "Es gibt nichts zu mergen: „variante“ hat keinen Commit, der nicht schon in „variante“ ist."
    );
    assert_eq!(orchestrator.merge_state().unwrap(), None);
}

#[test]
fn aborting_a_merge_leaves_the_project_folder_and_the_repository_as_they_were() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, on_main, _) = variante_thicker_main_higher(&user_data, &folder);
    let before = project_files(folder.path());
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();

    orchestrator.merge_abort();

    assert_eq!(orchestrator.merge_state().unwrap(), None);
    assert_eq!(project_files(folder.path()), before);
    assert_eq!(head(folder.path()), on_main);
    assert_eq!(
        orchestrator.merge_finish().unwrap_err().to_string(),
        "Es läuft kein Merge."
    );
}

#[test]
fn while_a_merge_runs_switching_and_a_second_merge_are_blocked_and_closing_aborts_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, _) = variante_thicker_main_higher(&user_data, &folder);
    orchestrator.merge_start("variante").unwrap();

    assert_eq!(
        orchestrator
            .switch_branch("variante", None)
            .unwrap_err()
            .to_string(),
        "Während eines Merge lässt sich der Branch nicht wechseln."
    );
    assert_eq!(
        orchestrator
            .create_branch("neu", None)
            .unwrap_err()
            .to_string(),
        "Während eines Merge lässt sich der Branch nicht wechseln."
    );
    assert_eq!(
        orchestrator
            .merge_start("variante")
            .unwrap_err()
            .to_string(),
        "Es läuft schon ein Merge."
    );

    orchestrator.close_project();
    orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(orchestrator.merge_state().unwrap(), None);
}

/// Spec: „Ändert der Nutzer trotzdem etwas im aktuellen Branch, bricht das den Merge ab, mit
/// Hinweis.“ A blocked change changes nothing and leaves the merge running.
#[test]
fn a_change_in_the_current_branch_aborts_the_merge_with_a_notice() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, _) = variante_thicker_main_higher(&user_data, &folder);
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();

    let blocked = orchestrator
        .change_object_parameters(
            &["wall-001".to_string()],
            &[ParameterSetting::number("height", 0.0)],
        )
        .unwrap();
    assert_eq!(
        blocked.status,
        application_orchestrator::ChangeStatus::Blocked
    );
    assert_eq!(blocked.notice, None);
    assert!(orchestrator.merge_state().unwrap().is_some());

    let changed = orchestrator
        .change_object_parameters(
            &["wall-001".to_string()],
            &[ParameterSetting::number("height", 3.2)],
        )
        .unwrap();

    assert_accepted(&changed);
    assert_eq!(
        changed.notice.as_deref(),
        Some("Der Merge von „variante“ wurde abgebrochen, weil sich „main“ geändert hat.")
    );
    assert_eq!(orchestrator.merge_state().unwrap(), None);
    assert_eq!(
        orchestrator.merge_finish().unwrap_err().to_string(),
        "Es läuft kein Merge."
    );
}

/// The open AI Change Set lapses before the merged state is written; its Provenance Log comes
/// into the merge commit.
#[test]
fn finishing_a_merge_lets_an_open_ai_change_set_lapse_with_merge_abgeschlossen() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let (mut orchestrator, _, _) = variante_thicker_main_higher(&user_data, &folder);
    let storey = orchestrator.project_state().unwrap().storeys[0].id.clone();
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(
            ScriptedProvider::from_json(&format!(
                r#"[ {{ "toolCalls": [{}] }}, {{ "text": "Fertig." }} ]"#,
                propose_wall_on(&storey)
            ))
            .unwrap(),
        ),
    );
    let orchestrator = Mutex::new(orchestrator);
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
    let mut orchestrator = orchestrator.into_inner().unwrap();
    assert!(orchestrator.ai_open_set().is_some());
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();

    orchestrator.merge_finish().unwrap();

    assert!(orchestrator.ai_open_set().is_none());
    let logs = load_project(folder.path()).unwrap();
    let [log] = logs.provenance_logs() else {
        panic!("one Provenance Log: {:?}", logs.provenance_logs());
    };
    let entry = &log.entries()[0].result.entries[0];
    assert_eq!(entry.decision, ProvenanceDecision::Rejected);
    assert_eq!(
        entry.message.as_deref(),
        Some("verfallen: Merge abgeschlossen")
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
}

/// Both branches changed the height of wall-001 (#365): the contradiction waits for an
/// answer per parameter; „wie hereinkommend“ writes the height of `variante`, the thickness
/// only `variante` changed comes along.
#[test]
fn a_contradiction_answered_like_the_incoming_branch_writes_the_value_of_the_other_branch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("variante", None).unwrap();
    set_wall_parameter(&mut orchestrator, "height", 3.2);
    set_wall_parameter(&mut orchestrator, "thickness", 0.3);
    orchestrator.model_commit("Höher und dicker", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    set_wall_parameter(&mut orchestrator, "height", 3.0);
    orchestrator.model_commit("Höher", "").unwrap();
    orchestrator.merge_start("variante").unwrap();
    orchestrator.merge_keep_all().unwrap();

    let state = orchestrator.merge_take_all_without_conflict().unwrap();

    let entry = &state.step2[0];
    assert_eq!(
        entry
            .conflicts
            .iter()
            .map(|conflict| (
                conflict.path.as_str(),
                conflict.target.clone(),
                conflict.incoming.clone(),
                conflict.answer
            ))
            .collect::<Vec<_>>(),
        [(
            "parameters.height",
            ParameterState::Set {
                value: Value::from(3.0)
            },
            ParameterState::Set {
                value: Value::from(3.2)
            },
            None
        )]
    );
    assert_eq!(entry.status, MergeEntryStatus::Open);
    assert!(state.result.is_none(), "the result waits for the answer");

    let state = orchestrator
        .merge_answer("chg:wall-001|parameters.height", MergeAnswer::Incoming)
        .unwrap();
    assert_eq!(
        state.step2[0].conflicts[0].answer,
        Some(MergeAnswer::Incoming)
    );
    assert!(state.result.is_some());
    let state = orchestrator.merge_finish().unwrap();

    let wall = &state.scenes[0].walls[0];
    assert_eq!((wall.height, wall.thickness), (3.2, 0.3));
    assert_eq!(
        merge_provenance(folder.path())["answers"]["step2"],
        serde_json::json!([{
            "entityId": "wall-001",
            "path": "parameters.height",
            "decision": "incoming"
        }])
    );
    let repository = Repository::open(folder.path()).unwrap();
    assert_eq!(
        repository
            .head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .message(),
        Some("Merge variante in main\n\n- wall-001 parameters.height: wie variante\n")
    );
}

/// `main` deleted wall-001 with its window, `variante` moved the window and set a second
/// one into the wall (#366): step 2 asks once, at the wall; „wiederherstellen“ writes the
/// wall and both windows as `variante` has them.
#[test]
fn restoring_a_wall_the_target_deleted_writes_the_wall_and_its_windows_as_incoming() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    add_window(&mut orchestrator, 2.0);
    orchestrator.model_commit("Wand mit Fenster", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .move_openings(&[OpeningMove {
                entity_id: "window-001".to_string(),
                center_distance: 3.0,
            }])
            .unwrap(),
    );
    add_window(&mut orchestrator, 4.8);
    orchestrator
        .model_commit("Fenster verschoben, zweites Fenster", "")
        .unwrap();
    let wall_on_variante = wall_files(folder.path());
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-001".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Wand gelöscht", "").unwrap();
    orchestrator.merge_start("variante").unwrap();

    let state = orchestrator.merge_keep_all().unwrap();
    let entry = &state.step2[..];
    assert_eq!(
        entry
            .iter()
            .map(|entry| (
                entry.key.as_str(),
                entry.kind,
                entry.shown.clone(),
                entry.against.clone()
            ))
            .collect::<Vec<_>>(),
        [(
            "res:wall-001",
            MergeEntryKind::Restore,
            // The second window came in `variante`, with a Branch ID (#456).
            vec![
                "wall-001".to_string(),
                "window-001".to_string(),
                "window~VA-m23ynw".to_string()
            ],
            vec!["window-001".to_string(), "window~VA-m23ynw".to_string()]
        )],
        "one question at the wall, not one per window"
    );

    orchestrator
        .merge_answer("res:wall-001", MergeAnswer::Take)
        .unwrap();
    let state = orchestrator.merge_finish().unwrap();

    // In `main` the second window gets its Main ID (#458), with its Branch ID as `branchId`.
    let as_in_main: Vec<(String, Vec<u8>)> = wall_on_variante
        .into_iter()
        .map(|(path, bytes)| match path.as_str() {
            "objects/wall-001/window~VA-m23ynw.json" => (
                "objects/wall-001/window-002.json".to_string(),
                String::from_utf8(bytes)
                    .unwrap()
                    .replace(
                        "\"id\": \"window~VA-m23ynw\",",
                        "\"id\": \"window-002\",\n  \"branchId\": \"window~VA-m23ynw\",",
                    )
                    .into_bytes(),
            ),
            _ => (path, bytes),
        })
        .collect();
    assert_eq!(wall_files(folder.path()), as_in_main);
    assert_eq!(state.scenes[0].walls.len(), 1);
    assert_eq!(
        merge_provenance(folder.path())["answers"]["step2"],
        serde_json::json!([{ "entityId": "wall-001", "decision": "restore" }])
    );
}

/// Both branches replied to comment-001, `variante` marked it „Erledigt“, and each branch
/// started a thread of its own (#395): the replies come together without a contradiction,
/// `resolved` comes from `variante`, the thread of `variante` arrives in `main` with its Main
/// ID (ADR 0019), and the merge commit holds all of it.
#[test]
fn comment_threads_of_both_branches_come_into_the_merge_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let wall = ["wall-001".to_string()];
    assert_accepted(
        &orchestrator
            .create_comment(&wall, "Brüstung prüfen")
            .unwrap(),
    );
    orchestrator.model_commit("Kommentar", "").unwrap();
    orchestrator.create_branch("variante", Some("VA")).unwrap();
    assert_accepted(
        &orchestrator
            .reply_to_comment("comment-001", "In variante geprüft")
            .unwrap(),
    );
    assert_accepted(&orchestrator.resolve_comment("comment-001", true).unwrap());
    assert_accepted(&orchestrator.create_comment(&wall, "Dämmung?").unwrap());
    orchestrator.model_commit("Geprüft", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_accepted(
        &orchestrator
            .reply_to_comment("comment-001", "Auf main nachgemessen")
            .unwrap(),
    );
    assert_accepted(&orchestrator.create_comment(&wall, "Putz?").unwrap());
    orchestrator.model_commit("Nachgemessen", "").unwrap();

    let state = orchestrator.merge_start("variante").unwrap();
    assert_eq!(
        state
            .step1
            .iter()
            .map(|entry| (
                entry.key.as_str(),
                entry.name.as_str(),
                entry.host_id.clone()
            ))
            .collect::<Vec<_>>(),
        [
            ("chg:comment-001", "Kommentar", None),
            ("new:comment-002", "Kommentar", None)
        ]
    );
    orchestrator.merge_keep_all().unwrap();
    let state = orchestrator.merge_take_all_without_conflict().unwrap();
    assert_eq!(
        state
            .step2
            .iter()
            .map(|entry| (entry.key.as_str(), entry.conflicts.len()))
            .collect::<Vec<_>>(),
        [("chg:comment-001", 0), ("new:comment~VA-m23ynw", 0)],
        "the thread of `variante` has its Branch ID until the finish"
    );
    assert!(
        state
            .result
            .as_ref()
            .expect("both steps are done")
            .can_finish
    );

    orchestrator.merge_finish().unwrap();

    let threads = orchestrator.comment_threads().unwrap();
    assert_eq!(
        threads
            .iter()
            .map(|thread| (
                thread.id.as_str(),
                thread.resolved,
                // Entries of the same second go by their random short ID.
                sorted(thread.entries.iter().map(|entry| entry.text.as_str()))
            ))
            .collect::<Vec<_>>(),
        [
            (
                "comment-001",
                true,
                vec![
                    "Auf main nachgemessen",
                    "Brüstung prüfen",
                    "In variante geprüft"
                ]
            ),
            ("comment-002", false, vec!["Putz?"]),
            ("comment-003", false, vec!["Dämmung?"]),
        ]
    );
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    let repository = Repository::open(folder.path()).unwrap();
    let head = repository.head().unwrap().peel_to_commit().unwrap();
    assert_eq!(head.parent_count(), 2);
    assert_eq!(
        head.message(),
        Some("Merge variante in main\n\n- comment~VA-m23ynw heißt jetzt comment-003\n")
    );
}

/// `texts` in alphabetical order.
fn sorted<'a>(texts: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut texts: Vec<&str> = texts.collect();
    texts.sort_unstable();
    texts
}

/// „Fenster anlegen“: a window 1.0 m wide in wall-001 with its centre at `distance`.
fn add_window(orchestrator: &mut Orchestrator, distance: f64) {
    let window = NewWindow {
        host_ref: "wall-001".to_string(),
        distance,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: vec![ParameterSetting::number("width", 1.0)],
    };
    assert_accepted(&orchestrator.create_window(&window).unwrap());
}

/// The files of the folder of wall-001 of the project in `folder`, with their bytes.
fn wall_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    project_files(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("objects/wall-001/"))
        .collect()
}

/// „Änderung vorschlagen“ of a wall from (0, 6) to (4, 6) on the Storey `storey`, as JSON for
/// the script.
fn propose_wall_on(storey: &str) -> String {
    format!(
        r#"{{ "name": "propose_change", "arguments": {{ "change": {{
            "type": "createWall", "baseStorey": "{storey}",
            "start": [0, 6], "end": [4, 6],
            "parameters": [
                {{ "key": "height", "value": 2.8 }},
                {{ "key": "thickness", "value": 0.24 }}
            ]
        }} }} }}"#
    )
}

/// The project of [`committed_project_with_a_wall`] with the branch `variante`, where wall-001
/// is 0.3 m thick, and `main`, where it is 3 m high, each committed; `main` is current. With
/// the IDs of the last commits of `main` and `variante`.
fn variante_thicker_main_higher(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> (Orchestrator, String, String) {
    let mut orchestrator = committed_project_with_a_wall(user_data, folder);
    orchestrator.create_branch("variante", None).unwrap();
    set_wall_parameter(&mut orchestrator, "thickness", 0.3);
    orchestrator.model_commit("Dicker", "").unwrap();
    let on_variante = head(folder.path());
    orchestrator.switch_branch("main", None).unwrap();
    set_wall_parameter(&mut orchestrator, "height", 3.0);
    orchestrator.model_commit("Höher", "").unwrap();
    (orchestrator, head(folder.path()), on_variante)
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0), 2.8 m high, in its
/// first Model Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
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

/// „Einstellungen ändern“: wall-001 gets `value` for the parameter `key`.
fn set_wall_parameter(orchestrator: &mut Orchestrator, key: &str, value: f64) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number(key, value)],
            )
            .unwrap(),
    );
}

/// The key and the changed parameters of each entry of a step.
fn entries(entries: &[application_orchestrator::MergeEntry]) -> Vec<(&str, &str)> {
    entries
        .iter()
        .flat_map(|entry| {
            entry
                .parameters
                .iter()
                .map(|parameter| (entry.key.as_str(), parameter.path.as_str()))
        })
        .collect()
}

/// The one Provenance file below `provenance/merge/` of the project in `folder`.
fn merge_provenance(folder: &Path) -> Value {
    let files: Vec<_> = folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/merge/"))
        .collect();
    let [(path, bytes)] = files.as_slice() else {
        panic!("one Provenance file of the merge: {files:?}");
    };
    assert!(path.ends_with(".json"), "{path}");
    serde_json::from_slice(bytes).unwrap()
}

/// The files under `provenance/ai/` (Provenance Logs of AI Change Sets) with their bytes.
fn provenance_logs(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| path.starts_with("provenance/ai/"))
        .collect()
}

/// ID of the last commit of the current branch of the repository in `folder`.
fn head(folder: &Path) -> String {
    Repository::open(folder)
        .unwrap()
        .head()
        .unwrap()
        .peel_to_commit()
        .unwrap()
        .id()
        .to_string()
}

/// Every file of the project in `folder` with its bytes, without the repository and
/// `.cache/`.
fn project_files(folder: &Path) -> Vec<(String, Vec<u8>)> {
    folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/") && !path.starts_with(".cache/"))
        .collect()
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
