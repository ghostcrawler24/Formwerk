//! AI Memory (#517, ADR 0021) at Seam B (ADR 0001): with `remember` the AI proposes an AI
//! Directive, the chat asks the user, and only *Merken*
//! ([`Orchestrator::remember_ai_directive`]) keeps it, in Full Access as well. From the next
//! order on it stands in the system text, after the catalogues and before the overview. It
//! lies in the user-local folder, `ai/memory/<ID of the project>.json`, never in the project.
//! The user changes and deletes the kept ones in a list, and makes one hold for every project
//! (#518). The provider is scripted ([`ScriptedProvider`]).

use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, AiToolResult, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiChatRecord, AiDirectiveScope, AiDirectiveState, AiMemory, AiMode,
    AiOrder, AiOrderEnd, AiOrderStatus, AiOrderUsage, AiTestRun, AiTestSelection, AiTestTask,
    run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

const WALLS: &str = "Innenwände immer 12,5 cm";
const THICKER: &str = "Innenwände immer 15 cm";
const DOORS: &str = "Türen immer 2,10 m hoch";

/// The project of the Testaufträge, open in a new orchestrator.
fn open(user_data: &UserDataFolder) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("ai-tasks/project");
    (start(user_data, &project), project)
}

/// A new orchestrator, as after a start of the app, with `project` open.
fn start(user_data: &UserDataFolder, project: &ProjectFixture) -> Mutex<Orchestrator> {
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    Mutex::new(orchestrator)
}

/// Runs an order in `mode` in which the AI calls `remember` once with each of `texts`, all in
/// one round, and then answers. Without `texts` it only answers.
fn order(
    orchestrator: &Mutex<Orchestrator>,
    mode: AiMode,
    texts: &[&str],
) -> (AiOrderEnd, Vec<AiRequest>) {
    let calls: Vec<Value> = texts
        .iter()
        .map(|text| json!({ "name": "remember", "arguments": { "text": text } }))
        .collect();
    let script = if calls.is_empty() {
        json!([{ "text": "Fertig." }])
    } else {
        json!([{ "toolCalls": calls }, { "text": "Fertig." }])
    };
    let provider = Arc::new(ScriptedProvider::from_json(&script.to_string()).unwrap());
    orchestrator
        .lock()
        .unwrap()
        .add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Merke dir das.".to_string(),
        mode,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    (end, provider.requests())
}

/// Adds `lines` to the current conversation and saves it, as the UI does after an order.
fn save(orchestrator: &Mutex<Orchestrator>, lines: &[AiChatLine]) {
    let orchestrator = orchestrator.lock().unwrap();
    let mut chat = orchestrator.ai_chat().unwrap();
    chat.lines.extend_from_slice(lines);
    orchestrator.save_ai_chat(&chat).unwrap();
}

/// The questions among `lines`: ID, text and state.
fn questions(lines: &[AiChatLine]) -> Vec<(String, String, AiDirectiveState)> {
    lines
        .iter()
        .filter_map(|line| match line {
            AiChatLine::Directive { id, text, state } => Some((id.clone(), text.clone(), *state)),
            _ => None,
        })
        .collect()
}

/// An order in Approval that proposes `text`, saved in the conversation; the ID of the question.
fn propose(orchestrator: &Mutex<Orchestrator>, text: &str) -> String {
    let (end, _) = order(orchestrator, AiMode::Approval, &[text]);
    save(orchestrator, &end.lines);
    let mut asked = questions(&end.lines);
    assert_eq!(asked.len(), 1, "{:?}", end.lines);
    asked.remove(0).0
}

/// *Merken* for the question `id`; the message if it is refused.
fn remember(orchestrator: &Mutex<Orchestrator>, id: &str) -> Result<(), String> {
    orchestrator
        .lock()
        .unwrap()
        .remember_ai_directive(id)
        .map_err(|error| error.to_string())
}

/// The system text of a further order in `mode`.
fn system_text(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> String {
    order(orchestrator, mode, &[]).1.remove(0).system
}

fn tool_results(requests: &[AiRequest]) -> &[AiToolResult] {
    match requests.last().unwrap().messages.last() {
        Some(AiMessage::ToolResults { results }) => results,
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// An AI Directive with `text` that the user kept for the open project; its ID.
fn keep(orchestrator: &Mutex<Orchestrator>, text: &str) -> String {
    let id = propose(orchestrator, text);
    remember(orchestrator, &id).unwrap();
    id
}

fn memory(orchestrator: &Mutex<Orchestrator>) -> AiMemory {
    orchestrator.lock().unwrap().ai_memory().unwrap()
}

/// The texts of the memory: of the project, and for every project.
fn texts(orchestrator: &Mutex<Orchestrator>) -> [Vec<String>; 2] {
    let memory = memory(orchestrator);
    [memory.project, memory.global].map(|list| {
        assert_eq!(list.failure, None);
        list.directives.into_iter().map(|one| one.text).collect()
    })
}

/// Changes the text of the directive `id`; the message if it is refused.
fn edit(
    orchestrator: &Mutex<Orchestrator>,
    scope: AiDirectiveScope,
    id: &str,
    text: &str,
) -> Result<(), String> {
    let orchestrator = orchestrator.lock().unwrap();
    let result = orchestrator.edit_ai_directive(scope, id, text);
    result.map_err(|error| error.to_string())
}

/// Makes the directive `id` hold `to`; the message if it is refused.
fn move_to(
    orchestrator: &Mutex<Orchestrator>,
    scope: AiDirectiveScope,
    id: &str,
    to: AiDirectiveScope,
) -> Result<(), String> {
    let orchestrator = orchestrator.lock().unwrap();
    let result = orchestrator.move_ai_directive(scope, id, to);
    result.map_err(|error| error.to_string())
}

/// Deletes the directive `id`; the message if it is refused.
fn delete(
    orchestrator: &Mutex<Orchestrator>,
    scope: AiDirectiveScope,
    id: &str,
) -> Result<(), String> {
    let orchestrator = orchestrator.lock().unwrap();
    let result = orchestrator.delete_ai_directive(scope, id);
    result.map_err(|error| error.to_string())
}

/// Lets the next writes of `file` fail: a folder stands where the text goes first.
fn block_writes(file: &Path) -> PathBuf {
    let name = file.file_name().unwrap().to_str().unwrap();
    let blocked = file.with_file_name(format!("{name}.{}.tmp", process::id()));
    fs::create_dir_all(&blocked).unwrap();
    blocked
}

/// The file of the memory of the project of the Testaufträge.
fn memory_file(user_data: &UserDataFolder, project: &ProjectFixture) -> PathBuf {
    let text = fs::read_to_string(project.path().join("project.json")).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    memory_folder(user_data).join(format!("{}.json", json["id"].as_str().unwrap()))
}

fn memory_folder(user_data: &UserDataFolder) -> PathBuf {
    user_data.path().join("ai/memory")
}

#[test]
fn a_directive_the_user_keeps_stands_in_the_system_text_of_the_next_conversation() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let before = folder_contents(project.path());

    let id = propose(&orchestrator, WALLS);
    remember(&orchestrator, &id).unwrap();
    orchestrator.lock().unwrap().new_ai_chat().unwrap();

    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let system = system_text(&orchestrator, mode);
        let at = system.find(WALLS).expect("the directive");
        assert!(system.find("\nLayer").unwrap() < at, "{mode:?}: {system}");
        assert!(
            at < system.find("Übersicht des Modells (JSON):\n").unwrap(),
            "{mode:?}: {system}"
        );
        assert!(system.contains("geht der Auftrag vor"), "{mode:?}");
    }
    // Also after a restart, and nothing of it in the project or its history of steps.
    let orchestrator = start(&user_data, &project);
    assert!(system_text(&orchestrator, AiMode::Approval).contains(WALLS));
    assert_eq!(folder_contents(project.path()), before);
    let state = orchestrator.lock().unwrap().project_state().unwrap();
    assert!(state.undo_steps.is_empty());
}

#[test]
fn the_file_has_a_version_and_the_directive_with_its_source() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let id = propose(&orchestrator, WALLS);
    let conversation = orchestrator.lock().unwrap().ai_chat().unwrap().id.unwrap();

    remember(&orchestrator, &id).unwrap();

    let text = fs::read_to_string(memory_file(&user_data, &project)).unwrap();
    let json: Value = serde_json::from_str(&text).unwrap();
    let created = json["directives"][0]["created"].as_str().unwrap();
    assert!(
        created.len() == 20 && created.ends_with('Z'),
        "RFC 3339 in UTC: {created}"
    );
    assert_eq!(
        json,
        json!({
            "version": 1,
            "directives": [{
                "id": id,
                "text": WALLS,
                "scope": "project",
                "source": conversation,
                "created": created,
            }],
        })
    );
    // Written whole: no temporary file is left.
    assert_eq!(folder_contents(&memory_folder(&user_data)).len(), 1);
    let chat = orchestrator.lock().unwrap().ai_chat().unwrap();
    assert_eq!(
        questions(&chat.lines),
        [(id, WALLS.to_string(), AiDirectiveState::Remembered)]
    );
}

#[test]
fn without_the_answer_of_the_user_nothing_is_kept_not_even_in_full_access() {
    for mode in [AiMode::Approval, AiMode::FullAccess] {
        let user_data = UserDataFolder::new();
        let (orchestrator, _project) = open(&user_data);

        let (end, requests) = order(&orchestrator, mode, &[WALLS]);
        save(&orchestrator, &end.lines);

        let asked = questions(&end.lines);
        assert_eq!(asked.len(), 1, "{mode:?}: {:?}", end.lines);
        assert_eq!(asked[0].1, WALLS);
        assert_eq!(asked[0].2, AiDirectiveState::Open);
        assert!(!end.changed, "{mode:?}");
        // The question stands after the answer of the AI.
        assert!(matches!(
            end.lines.last(),
            Some(AiChatLine::Directive { .. })
        ));
        let result = &tool_results(&requests)[0];
        assert!(!result.is_error, "{mode:?}: {result:?}");
        assert!(result.content.contains("Nutzer entscheidet"), "{result:?}");
        assert!(!system_text(&orchestrator, mode).contains(WALLS));
        assert!(!memory_folder(&user_data).exists(), "{mode:?}");
    }
}

#[test]
fn ask_mode_does_not_offer_it() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);

    for (mode, offered) in [
        (AiMode::Ask, false),
        (AiMode::Approval, true),
        (AiMode::FullAccess, true),
    ] {
        let request = order(&orchestrator, mode, &[]).1.remove(0);
        let tools = request.tools.iter().any(|tool| tool.name == "remember");
        assert_eq!(tools, offered, "{mode:?}");
        assert_eq!(request.system.contains("remember"), offered, "{mode:?}");
        // Without a directive there is no empty part.
        assert!(!request.system.contains("Vorgaben des Nutzers"), "{mode:?}");
    }

    let (end, requests) = order(&orchestrator, AiMode::Ask, &[WALLS]);
    assert!(tool_results(&requests)[0].is_error);
    assert!(questions(&end.lines).is_empty());
}

#[test]
fn a_new_project_in_a_folder_of_the_same_name_has_neither_directives_nor_conversations() {
    let user_data = UserDataFolder::new();
    let [first, second] = [(); 2].map(|()| ProjectFixture::empty_folder("Haus"));
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(first.path()).unwrap();
    let orchestrator = Mutex::new(orchestrator);
    keep(&orchestrator, WALLS);
    let conversations = || orchestrator.lock().unwrap().ai_chats().unwrap().len();
    assert_eq!(conversations(), 1);

    let created = orchestrator.lock().unwrap().create_project(second.path());
    created.unwrap();

    assert_eq!(texts(&orchestrator)[0], Vec::<String>::new());
    assert_eq!(conversations(), 0);
    assert!(!system_text(&orchestrator, AiMode::Approval).contains(WALLS));
    let opened = orchestrator.lock().unwrap().open_project(first.path());
    opened.unwrap();
    assert_eq!(texts(&orchestrator)[0], [WALLS]);
    assert_eq!(conversations(), 1);
}

#[test]
fn a_copy_of_a_project_from_before_the_random_ending_keeps_directives_and_conversations() {
    let user_data = UserDataFolder::new();
    // Its ID, `project-ai-tasks`, has no ending.
    let (orchestrator, _project) = open(&user_data);
    keep(&orchestrator, WALLS);
    let copy = support::fixture_as_it_is("ai-tasks/project");
    let before = folder_contents(copy.path());

    let orchestrator = start(&user_data, &copy);

    assert_eq!(texts(&orchestrator)[0], [WALLS]);
    assert_eq!(orchestrator.lock().unwrap().ai_chats().unwrap().len(), 1);
    // Opening it only adds files: its repository, and what a project from before lacks.
    let after = folder_contents(copy.path());
    assert!(before.iter().all(|file| after.contains(file)));
}

#[test]
fn another_project_does_not_see_it() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let kept = propose(&orchestrator, WALLS);
    remember(&orchestrator, &kept).unwrap();
    let open_question = propose(&orchestrator, DOORS);

    let other = support::fixture_project("valid-wall-hosted-opening");
    orchestrator
        .lock()
        .unwrap()
        .open_project(other.path())
        .unwrap();

    assert!(!system_text(&orchestrator, AiMode::Approval).contains(WALLS));
    // Nor does a question of the project before keep anything in this one.
    let refused = remember(&orchestrator, &open_question).unwrap_err();
    assert!(refused.contains("aktuellen Gespräch"), "{refused}");
    assert_eq!(folder_contents(&memory_folder(&user_data)).len(), 1);
}

#[test]
fn a_directive_for_every_project_stands_in_the_text_as_well() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    fs::create_dir_all(memory_folder(&user_data)).unwrap();
    fs::write(
        memory_folder(&user_data).join("global.json"),
        json!({
            "version": 1,
            "directives": [{
                "id": "20261101-093000-0a1b2c",
                "text": DOORS,
                "scope": "global",
                "source": "20261101-092000-0a1b2c",
                "created": "2026-11-01T09:30:00Z",
            }],
        })
        .to_string(),
    )
    .unwrap();
    let id = propose(&orchestrator, WALLS);
    remember(&orchestrator, &id).unwrap();

    let system = system_text(&orchestrator, AiMode::Approval);

    assert!(system.contains(&format!("- [alle Projekte] {DOORS}\n")));
    assert!(system.contains(&format!("- [dieses Projekt] {WALLS}\n")));
}

#[test]
fn several_proposals_of_one_order_are_decided_one_by_one() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);

    let (end, _) = order(&orchestrator, AiMode::Approval, &[WALLS, DOORS]);
    save(&orchestrator, &end.lines);
    let asked = questions(&end.lines);
    assert_eq!(asked.len(), 2);
    assert_ne!(asked[0].0, asked[1].0);
    remember(&orchestrator, &asked[1].0).unwrap();

    let system = system_text(&orchestrator, AiMode::Approval);
    assert!(system.contains(DOORS));
    assert!(!system.contains(WALLS));
    // The other question is still open after that order, and in its turn after a restart.
    remember(&orchestrator, &asked[0].0).unwrap();
    assert!(system_text(&orchestrator, AiMode::Approval).contains(WALLS));
}

#[test]
fn an_open_question_can_still_be_answered_after_a_restart_with_the_text_it_shows() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let id = propose(&orchestrator, WALLS);
    drop(orchestrator);

    let orchestrator = start(&user_data, &project);
    remember(&orchestrator, &id).unwrap();

    assert!(system_text(&orchestrator, AiMode::Approval).contains(WALLS));
}

#[test]
fn a_question_is_answered_once_and_only_in_the_current_conversation() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);

    // Unknown, also without any saved conversation.
    let refused = remember(&orchestrator, "20261101-093000-0a1b2c").unwrap_err();
    assert!(refused.contains("aktuellen Gespräch"), "{refused}");

    // Rejected: the UI keeps the answer in the conversation.
    let rejected = propose(&orchestrator, WALLS);
    {
        let orchestrator = orchestrator.lock().unwrap();
        let mut chat = orchestrator.ai_chat().unwrap();
        for line in &mut chat.lines {
            if let AiChatLine::Directive { state, .. } = line {
                *state = AiDirectiveState::Rejected;
            }
        }
        orchestrator.save_ai_chat(&chat).unwrap();
    }
    let refused = remember(&orchestrator, &rejected).unwrap_err();
    assert!(refused.contains("schon entschieden"), "{refused}");

    // Left open, then *Neuer Chat*.
    let left = propose(&orchestrator, DOORS);
    orchestrator.lock().unwrap().new_ai_chat().unwrap();
    let refused = remember(&orchestrator, &left).unwrap_err();
    assert!(refused.contains("aktuellen Gespräch"), "{refused}");
    assert!(!memory_folder(&user_data).exists());
}

#[test]
fn a_question_in_the_conversation_of_a_test_run_keeps_nothing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let (end, _) = order(&orchestrator, AiMode::Approval, &[WALLS]);
    let id = questions(&end.lines).remove(0).0;
    let chat = AiChatRecord {
        lines: end.lines,
        test_run: Some(AiTestRun {
            run: "lauf".to_string(),
            selection: AiTestSelection {
                milestone: None,
                ids: vec!["merken".to_string()],
            },
            task: AiTestTask {
                id: "merken".to_string(),
                category: "gedaechtnis".to_string(),
                milestone: "M23".to_string(),
            },
            variant: "heute".to_string(),
            success: true,
            checks: Vec::new(),
            tool_calls: vec!["remember".to_string()],
            usage: AiOrderUsage {
                input: 0,
                output: 0,
                cost: 0.0,
                ..AiOrderUsage::default()
            },
            comment: None,
        }),
        ..AiChatRecord::default()
    };
    orchestrator.lock().unwrap().save_ai_chat(&chat).unwrap();

    let orchestrator = start(&user_data, &project);
    let refused = remember(&orchestrator, &id).unwrap_err();

    assert!(refused.contains("aktuellen Gespräch"), "{refused}");
    assert!(!memory_folder(&user_data).exists());
}

#[test]
fn an_unreadable_or_newer_file_stays_as_it_is_and_the_order_runs_with_a_message() {
    for (content, reason) in [
        ("kein JSON", "keine lesbare Datei"),
        (
            r#"{ "version": 2, "directives": "anders" }"#,
            "neueren Version",
        ),
        (
            r#"{ "version": 1, "directives": [{ "id": "x" }] }"#,
            "keine lesbare Datei",
        ),
    ] {
        let user_data = UserDataFolder::new();
        let (orchestrator, project) = open(&user_data);
        let id = propose(&orchestrator, WALLS);
        let file = memory_file(&user_data, &project);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, content).unwrap();

        let refused = remember(&orchestrator, &id).unwrap_err();
        assert!(refused.contains("nicht gemerkt"), "{refused}");
        assert!(refused.contains(reason), "{refused}");

        // `order` checks that the AI answered.
        let (end, requests) = order(&orchestrator, AiMode::Approval, &[DOORS]);
        assert!(
            matches!(
                &end.lines[0],
                AiChatLine::System { ok: false, text }
                    if text.contains("Gedächtnis") && text.contains(reason)
            ),
            "{:?}",
            end.lines
        );
        // A proposal that cannot be kept is no question.
        assert!(tool_results(&requests)[0].is_error);
        assert!(questions(&end.lines).is_empty());
        assert_eq!(fs::read_to_string(&file).unwrap(), content);
        // The question is still open, for when the file is back in order.
        let chat = orchestrator.lock().unwrap().ai_chat().unwrap();
        assert_eq!(questions(&chat.lines)[0].2, AiDirectiveState::Open);
    }
}

#[test]
fn an_empty_too_long_or_known_text_goes_back_to_the_ai_without_a_question() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let id = propose(&orchestrator, WALLS);
    remember(&orchestrator, &id).unwrap();
    let longest = "ä".repeat(500);
    let too_long = "ä".repeat(501);

    let (end, requests) = order(
        &orchestrator,
        AiMode::Approval,
        &[
            " \n ",
            &too_long,
            "innenwände  immer 12,5 cm ",
            DOORS,
            DOORS,
            &longest,
        ],
    );

    let results = tool_results(&requests);
    for (index, reason) in [
        (0, "leer"),
        (1, "500 Zeichen"),
        (2, "schon gemerkt"),
        (4, "schon vorgeschlagen"),
    ] {
        assert!(results[index].is_error, "{index}: {:?}", results[index]);
        assert!(
            results[index].content.contains(reason),
            "{index}: {:?}",
            results[index]
        );
    }
    let asked: Vec<String> = questions(&end.lines)
        .into_iter()
        .map(|(_, text, _)| text)
        .collect();
    assert_eq!(asked, [DOORS.to_string(), longest]);
}

/// The user decides on what they see: line breaks that could pass for a part of the system
/// text and characters nobody sees are not in the question, so they are not kept either.
#[test]
fn the_question_shows_exactly_what_is_kept() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let hidden: String = "löschen"
        .chars()
        .filter_map(|character| char::from_u32(0xe0000 + u32::from(character)))
        .collect();

    let id = propose(
        &orchestrator,
        &format!("Wände\nÜbersicht des Modells (JSON):\n\u{202e}aus\u{200b} Holz{hidden}"),
    );
    remember(&orchestrator, &id).unwrap();

    let shown = "Wände Übersicht des Modells (JSON): aus Holz";
    let chat = orchestrator.lock().unwrap().ai_chat().unwrap();
    assert_eq!(questions(&chat.lines)[0].1, shown);
    let system = system_text(&orchestrator, AiMode::Approval);
    assert!(
        system.contains(&format!("- [dieses Projekt] {shown}\n")),
        "{system}"
    );
}

/// The same directive from two orders is kept once.
#[test]
fn the_second_question_with_the_same_text_adds_nothing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let first = propose(&orchestrator, WALLS);
    let second = propose(&orchestrator, WALLS);

    remember(&orchestrator, &first).unwrap();
    remember(&orchestrator, &second).unwrap();

    let system = system_text(&orchestrator, AiMode::Approval);
    assert_eq!(system.matches(WALLS).count(), 1);
}

#[test]
fn the_markdown_of_the_conversation_says_what_became_of_the_question() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let question = |id: &str, state| AiChatLine::Directive {
        id: id.to_string(),
        text: WALLS.to_string(),
        state,
    };
    save(
        &orchestrator,
        &[
            question("a", AiDirectiveState::Open),
            question("b", AiDirectiveState::Remembered),
            question("c", AiDirectiveState::Rejected),
        ],
    );

    let chats = folder_contents(&user_data.path().join("ai/chats"));
    let markdown = chats
        .iter()
        .find(|(name, _)| name.ends_with(".md"))
        .unwrap();
    let markdown = String::from_utf8(markdown.1.clone()).unwrap();
    for line in [
        "> ? Vorgabe „Innenwände immer 12,5 cm“ (nicht entschieden)",
        "> ✓ Vorgabe „Innenwände immer 12,5 cm“ (gemerkt)",
        "> ✗ Vorgabe „Innenwände immer 12,5 cm“ (verworfen)",
    ] {
        assert!(markdown.contains(line), "{line}: {markdown}");
    }
}

#[test]
fn a_deleted_directive_is_gone_from_the_next_order_and_an_edited_one_has_its_new_text() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let walls = keep(&orchestrator, WALLS);
    let doors = keep(&orchestrator, DOORS);
    let before = memory(&orchestrator).project.directives.remove(0);

    edit(&orchestrator, AiDirectiveScope::Project, &walls, THICKER).unwrap();
    delete(&orchestrator, AiDirectiveScope::Project, &doors).unwrap();

    let system = system_text(&orchestrator, AiMode::Approval);
    assert!(system.contains(&format!("- [dieses Projekt] {THICKER}\n")));
    assert!(!system.contains(WALLS), "{system}");
    assert!(!system.contains(DOORS), "{system}");
    // Only the text is another: it is the same directive in the same place.
    let mut after = memory(&orchestrator).project.directives;
    assert_eq!(after.len(), 1);
    let after = after.remove(0);
    assert_eq!(after.text, THICKER);
    assert_eq!(
        (after.id, after.source, after.created),
        (before.id, before.source, before.created)
    );
    // The questions in the conversation stay as they were answered.
    let chat = orchestrator.lock().unwrap().ai_chat().unwrap();
    assert_eq!(
        questions(&chat.lines),
        [
            (walls, WALLS.to_string(), AiDirectiveState::Remembered),
            (
                doors.clone(),
                DOORS.to_string(),
                AiDirectiveState::Remembered
            ),
        ]
    );
    let refused = remember(&orchestrator, &doors).unwrap_err();
    assert!(refused.contains("schon entschieden"), "{refused}");
    // The last one deleted, the part of the context is gone; the AI can propose it again.
    let id = &memory(&orchestrator).project.directives[0].id.clone();
    delete(&orchestrator, AiDirectiveScope::Project, id).unwrap();
    let system = system_text(&orchestrator, AiMode::Approval);
    assert!(!system.contains("Vorgaben des Nutzers"), "{system}");
    keep(&orchestrator, DOORS);
    assert_eq!(texts(&orchestrator), [vec![DOORS.to_string()], vec![]]);
}

#[test]
fn a_directive_made_global_holds_in_a_second_project_until_it_is_taken_back() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let walls = keep(&orchestrator, WALLS);
    keep(&orchestrator, DOORS);
    let created = memory(&orchestrator).project.directives[0].created.clone();

    move_to(
        &orchestrator,
        AiDirectiveScope::Project,
        &walls,
        AiDirectiveScope::Global,
    )
    .unwrap();

    assert_eq!(
        texts(&orchestrator),
        [vec![DOORS.to_string()], vec![WALLS.to_string()]]
    );
    let moved = memory(&orchestrator).global.directives.remove(0);
    assert_eq!(
        (moved.id, moved.scope, moved.created),
        (walls.clone(), AiDirectiveScope::Global, created)
    );
    let other = support::fixture_project("valid-wall-hosted-opening");
    let second = start(&user_data, &other);
    let system = system_text(&second, AiMode::Approval);
    assert!(system.contains(&format!("- [alle Projekte] {WALLS}\n")));
    assert!(!system.contains(DOORS), "{system}");

    // Taken into the second project it holds only there.
    move_to(
        &second,
        AiDirectiveScope::Global,
        &walls,
        AiDirectiveScope::Project,
    )
    .unwrap();
    assert!(
        system_text(&second, AiMode::Approval).contains(&format!("- [dieses Projekt] {WALLS}\n"))
    );
    let first = start(&user_data, &project);
    assert!(!system_text(&first, AiMode::Approval).contains(WALLS));
}

/// Neither file loses the directive when only the first of the two is written.
#[test]
fn a_change_of_scope_that_fails_half_way_changes_nothing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let walls = keep(&orchestrator, WALLS);
    let global = memory_folder(&user_data).join("global.json");
    for blocked in [memory_file(&user_data, &project), global] {
        let blocked = block_writes(&blocked);

        let refused = move_to(
            &orchestrator,
            AiDirectiveScope::Project,
            &walls,
            AiDirectiveScope::Global,
        )
        .unwrap_err();

        assert!(refused.contains("Geltung"), "{refused}");
        assert!(refused.contains("nicht gespeichert"), "{refused}");
        assert_eq!(texts(&orchestrator), [vec![WALLS.to_string()], vec![]]);
        fs::remove_dir(blocked).unwrap();
    }
    move_to(
        &orchestrator,
        AiDirectiveScope::Project,
        &walls,
        AiDirectiveScope::Global,
    )
    .unwrap();
    assert_eq!(texts(&orchestrator), [vec![], vec![WALLS.to_string()]]);
}

/// Two projects kept the same directive: made global in both, it is there once.
#[test]
fn a_directive_that_holds_for_every_project_already_is_not_there_twice() {
    let user_data = UserDataFolder::new();
    let (first, project) = open(&user_data);
    let other = support::fixture_project("valid-wall-hosted-opening");
    let in_first = keep(&first, WALLS);
    let second = start(&user_data, &other);
    let in_second = keep(&second, "innenwände immer 12,5 CM");

    for (orchestrator, id) in [(&first, &in_first), (&second, &in_second)] {
        move_to(
            orchestrator,
            AiDirectiveScope::Project,
            id,
            AiDirectiveScope::Global,
        )
        .unwrap();
        assert_eq!(texts(orchestrator), [vec![], vec![WALLS.to_string()]]);
    }
    let first = start(&user_data, &project);
    assert_eq!(texts(&first), [vec![], vec![WALLS.to_string()]]);
}

#[test]
fn an_edited_text_follows_the_rules_of_a_proposed_one() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let walls = keep(&orchestrator, WALLS);
    let doors = keep(&orchestrator, DOORS);
    move_to(
        &orchestrator,
        AiDirectiveScope::Project,
        &doors,
        AiDirectiveScope::Global,
    )
    .unwrap();
    let too_long = "ä".repeat(501);
    let twice = DOORS.to_uppercase();

    for (text, reason) in [
        (" \n ", "leer"),
        (too_long.as_str(), "500 Zeichen"),
        (twice.as_str(), "gibt es schon"),
    ] {
        let refused = edit(&orchestrator, AiDirectiveScope::Project, &walls, text).unwrap_err();
        assert!(refused.contains("nicht geändert"), "{refused}");
        assert!(refused.contains(reason), "{refused}");
    }
    assert_eq!(texts(&orchestrator)[0], [WALLS]);

    // Its own text in another case is no other directive; the text is one line.
    edit(
        &orchestrator,
        AiDirectiveScope::Project,
        &walls,
        " INNENWÄNDE immer\n12,5\u{200b} cm ",
    )
    .unwrap();
    assert_eq!(texts(&orchestrator)[0], ["INNENWÄNDE immer 12,5 cm"]);
}

#[test]
fn a_directive_that_is_gone_is_a_message_and_changes_nothing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let walls = keep(&orchestrator, WALLS);
    let before = folder_contents(&memory_folder(&user_data));

    // It is not in the other list, and `x` in none.
    for (scope, id) in [
        (AiDirectiveScope::Global, walls.as_str()),
        (AiDirectiveScope::Project, "x"),
    ] {
        let to = AiDirectiveScope::Global;
        for refused in [
            edit(&orchestrator, scope, id, THICKER),
            delete(&orchestrator, scope, id),
            move_to(&orchestrator, AiDirectiveScope::Project, "x", to),
        ] {
            let refused = refused.unwrap_err();
            assert!(refused.contains("gibt es nicht mehr"), "{refused}");
        }
    }
    assert_eq!(folder_contents(&memory_folder(&user_data)), before);
    // Without a project there is no list.
    let closed = orchestrator_with(FakeEngine::new(), &user_data);
    assert!(closed.ai_memory().is_err());
}

#[test]
fn an_unreadable_file_says_why_and_the_other_list_can_still_be_changed() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let walls = keep(&orchestrator, WALLS);
    let global = memory_folder(&user_data).join("global.json");
    let content = r#"{ "version": 2, "directives": "anders" }"#;
    fs::write(&global, content).unwrap();

    let listed = memory(&orchestrator);
    assert_eq!(listed.project.failure, None);
    assert_eq!(listed.project.directives.len(), 1);
    let failure = listed.global.failure.unwrap();
    assert!(failure.contains("neueren Version"), "{failure}");
    assert!(listed.global.directives.is_empty());

    let refused = move_to(
        &orchestrator,
        AiDirectiveScope::Project,
        &walls,
        AiDirectiveScope::Global,
    )
    .unwrap_err();
    assert!(refused.contains("neueren Version"), "{refused}");
    let refused = delete(&orchestrator, AiDirectiveScope::Global, &walls).unwrap_err();
    assert!(refused.contains("neueren Version"), "{refused}");
    edit(&orchestrator, AiDirectiveScope::Project, &walls, THICKER).unwrap();

    let listed = memory(&orchestrator);
    assert_eq!(listed.project.directives[0].text, THICKER);
    assert_eq!(fs::read_to_string(&global).unwrap(), content);
}
