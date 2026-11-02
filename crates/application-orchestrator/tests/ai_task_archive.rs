//! Testlauf schreibt Gespräche ins Archiv der App (#296) at Seam B (ADR 0001): a run of the
//! test orders (#280) writes each order as a conversation into the archive of the chats in
//! the user data folder, with `testRun` and the checks as lines of the system, and leaves
//! the project the orders start from in `ai/tests/project/`. Opened in the app, the history
//! of that project lists the conversations. The run plays the scripted fake provider here;
//! the one against Claude (`crates/ai-tasks`) uses the same code.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiChatLine, AiChatRecord, AiMode};
use serde_json::Value;

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

#[path = "support/ai_tasks.rs"]
mod ai_tasks;
use ai_tasks::{
    Archive, Run, TEST_PROJECT_FOLDER, USER_DATA_VARIABLE, heute, run_tasks_in, select, tasks,
    user_data_folder,
};

/// Plays the first two tasks of the catalog with their solutions into an archive in a
/// temporary user data folder.
fn run_two_tasks(user_data: &UserDataFolder) -> Vec<ai_tasks::Outcome> {
    let tasks = tasks();
    let ids = format!("{},{}", tasks[0].id, tasks[1].id);
    let selected = select(tasks, None, Some(&ids)).unwrap();
    let script: Vec<Value> = selected
        .tasks
        .iter()
        .flat_map(|task| task.solution.as_array().unwrap().clone())
        .collect();
    let provider = ScriptedProvider::from_json(&serde_json::to_string(&script).unwrap()).unwrap();
    let archive = Archive {
        user_data: user_data.path(),
        run: "lauf-1".to_string(),
        selection: selected.selection.clone(),
    };
    run_tasks_in(
        &selected.tasks,
        &Run {
            provider_id: "fake",
            provider: Arc::new(provider),
            key: None,
            model: None,
            variant: heute(),
            budget: None,
        },
        Some(&archive),
        |_| {},
    )
}

/// The project of the run, opened as the app would open it from the user data folder.
fn open_test_project(user_data: &UserDataFolder) -> application_orchestrator::Orchestrator {
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator
        .open_project(&user_data.path().join(TEST_PROJECT_FOLDER))
        .unwrap();
    orchestrator
}

#[test]
fn a_run_of_two_orders_archives_two_conversations_with_test_run_and_checks() {
    let user_data = UserDataFolder::new();
    let outcomes = run_two_tasks(&user_data);
    assert!(
        outcomes.iter().all(|outcome| outcome.success),
        "{outcomes:#?}"
    );

    let orchestrator = open_test_project(&user_data);
    let summaries = orchestrator.ai_chats().unwrap();
    assert_eq!(summaries.len(), 2);

    let mut task_ids = Vec::new();
    for summary in &summaries {
        let chat = orchestrator.ai_chat_by_id(&summary.id).unwrap();
        let test = chat.test_run.expect("a conversation of a run has testRun");
        assert_eq!(test.run, "lauf-1");
        assert_eq!(test.variant, "heute");
        assert!(test.success);
        assert_eq!(test.selection.ids.len(), 2);
        assert_eq!(test.selection.milestone, None);
        assert_eq!(test.task.milestone, "M3.8");
        assert!(!test.task.category.is_empty());
        assert!(!test.checks.is_empty());

        // The order as the chat holds it: the user with the mode first, then the checks.
        assert!(matches!(
            &chat.lines[0],
            AiChatLine::User { mode: Some(mode), .. } if matches!(mode, AiMode::Approval | AiMode::Ask | AiMode::FullAccess)
        ));
        let checks: Vec<(bool, &str)> = chat
            .lines
            .iter()
            .rev()
            .take(test.checks.len())
            .filter_map(|line| match line {
                AiChatLine::System { ok, text } => Some((*ok, text.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(checks.len(), test.checks.len(), "{:#?}", chat.lines);
        assert!(checks.iter().all(|(ok, _)| *ok));

        // The Markdown names the order and the result.
        let markdown = fs::read_to_string(
            user_data
                .path()
                .join(format!("ai/chats/project-ai-tasks/{}.md", summary.id)),
        )
        .unwrap();
        assert!(
            markdown.contains(&format!("Testauftrag: {}", test.task.id)),
            "{markdown}"
        );
        assert!(markdown.contains("Ergebnis: erreicht"), "{markdown}");
        assert!(markdown.contains("> ✓ "), "{markdown}");
        task_ids.push(test.task.id);
    }
    task_ids.sort();
    let mut expected: Vec<String> = tasks().iter().take(2).map(|task| task.id.clone()).collect();
    expected.sort();
    assert_eq!(task_ids, expected);
}

#[test]
fn a_missed_check_is_a_cross_line_and_the_result_is_missed() {
    let user_data = UserDataFolder::new();
    let id = tasks()[0].id.clone();
    let selected = select(tasks(), None, Some(&id)).unwrap();
    let provider = ScriptedProvider::from_json(r#"[{ "text": "Erledigt." }]"#).unwrap();
    let archive = Archive {
        user_data: user_data.path(),
        run: "lauf-2".to_string(),
        selection: selected.selection.clone(),
    };
    let outcomes = run_tasks_in(
        &selected.tasks,
        &Run {
            provider_id: "fake",
            provider: Arc::new(provider),
            key: None,
            model: None,
            variant: heute(),
            budget: None,
        },
        Some(&archive),
        |_| {},
    );
    assert!(!outcomes[0].success);

    let orchestrator = open_test_project(&user_data);
    let id = orchestrator.ai_chats().unwrap()[0].id.clone();
    let chat = orchestrator.ai_chat_by_id(&id).unwrap();
    assert!(!chat.test_run.as_ref().unwrap().success);
    assert!(
        chat.lines
            .iter()
            .any(|line| matches!(line, AiChatLine::System { ok: false, .. }))
    );
    let markdown = fs::read_to_string(
        user_data
            .path()
            .join(format!("ai/chats/project-ai-tasks/{id}.md")),
    )
    .unwrap();
    assert!(markdown.contains("Ergebnis: verfehlt"), "{markdown}");
    assert!(markdown.contains("> ✗ "), "{markdown}");
}

#[test]
fn a_new_run_replaces_the_test_project() {
    let user_data = UserDataFolder::new();
    run_two_tasks(&user_data);
    let marker = user_data
        .path()
        .join(TEST_PROJECT_FOLDER)
        .join("marker.txt");
    fs::write(&marker, "von Hand").unwrap();

    run_two_tasks(&user_data);

    assert!(!marker.exists());
    assert!(
        user_data
            .path()
            .join(TEST_PROJECT_FOLDER)
            .join("project.json")
            .exists()
    );
}

#[test]
fn the_list_of_the_history_names_test_run_of_each_entry_and_none_for_a_user_conversation() {
    let user_data = UserDataFolder::new();
    run_two_tasks(&user_data);
    let orchestrator = open_test_project(&user_data);
    // A conversation of a run never becomes the current one: this saves a new one.
    orchestrator
        .save_ai_chat(&AiChatRecord {
            lines: vec![AiChatLine::User {
                text: "Hallo".to_string(),
                mode: None,
            }],
            ..AiChatRecord::default()
        })
        .unwrap();

    let summaries = orchestrator.ai_chats().unwrap();

    assert_eq!(summaries.len(), 3);
    let (runs, users): (Vec<_>, Vec<_>) = summaries
        .iter()
        .partition(|summary| summary.test_run.is_some());
    assert_eq!(users.len(), 1);
    assert_eq!(runs.len(), 2);
    for summary in runs {
        let test = summary.test_run.as_ref().unwrap();
        assert_eq!(test.run, "lauf-1");
        assert_eq!(test.task.milestone, "M3.8");
        assert!(!test.task.id.is_empty());
        assert!(!test.task.category.is_empty());
        assert!(test.success);
        let json = serde_json::to_value(summary).unwrap();
        assert!(json["testRun"]["task"]["id"].is_string(), "{json}");
    }
}

/// Every conversation of a run in the archive of the open project, by its ID.
fn test_conversations(
    orchestrator: &application_orchestrator::Orchestrator,
) -> Vec<(String, AiChatRecord)> {
    orchestrator
        .ai_chats()
        .unwrap()
        .into_iter()
        .filter(|summary| summary.test_run.is_some())
        .map(|summary| {
            let chat = orchestrator.ai_chat_by_id(&summary.id).unwrap();
            (summary.id, chat)
        })
        .collect()
}

#[test]
fn opened_after_a_run_the_test_project_begins_an_empty_chat_and_a_save_leaves_the_run_alone() {
    let user_data = UserDataFolder::new();
    run_two_tasks(&user_data);
    let orchestrator = open_test_project(&user_data);
    let before = test_conversations(&orchestrator);
    assert_eq!(before.len(), 2);

    // The conversations of the run are only there to read.
    assert_eq!(orchestrator.ai_chat().unwrap(), AiChatRecord::default());
    let hello = AiChatRecord {
        lines: vec![AiChatLine::User {
            text: "Hallo".to_string(),
            mode: None,
        }],
        ..AiChatRecord::default()
    };
    orchestrator.save_ai_chat(&hello).unwrap();

    assert_eq!(test_conversations(&orchestrator), before);
    assert_eq!(orchestrator.ai_chats().unwrap().len(), 3);
    assert_eq!(orchestrator.ai_chat().unwrap().lines, hello.lines);
}

#[test]
fn opened_after_a_run_the_test_project_goes_on_with_the_newest_conversation_of_the_user() {
    let user_data = UserDataFolder::new();
    {
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        orchestrator
            .open_project(support::fixture_project("ai-tasks/project").path())
            .unwrap();
        orchestrator
            .save_ai_chat(&AiChatRecord {
                lines: vec![AiChatLine::User {
                    text: "Vor dem Lauf".to_string(),
                    mode: None,
                }],
                ..AiChatRecord::default()
            })
            .unwrap();
    }
    run_two_tasks(&user_data);

    let orchestrator = open_test_project(&user_data);

    let current = orchestrator.ai_chat().unwrap();
    assert_eq!(current.test_run, None);
    assert!(
        matches!(&current.lines[..], [AiChatLine::User { text, .. }] if text == "Vor dem Lauf"),
        "{current:#?}"
    );
}

#[test]
fn a_run_changes_nothing_in_the_user_data_folder_but_the_archive_and_the_test_project() {
    let user_data = UserDataFolder::new();

    run_two_tasks(&user_data);

    // No list of recent projects with temporary folders, no usage counted, no settings.
    assert!(!user_data.path().join("recent-projects.json").exists());
    assert!(!user_data.path().join("ai/usage.json").exists());
    let files: Vec<String> = support::folder_contents(&user_data.path())
        .into_iter()
        .map(|(path, _)| path)
        .filter(|path| {
            !path.starts_with("ai/chats/project-ai-tasks/")
                && !path.starts_with(&format!("{TEST_PROJECT_FOLDER}/"))
        })
        .collect();
    assert!(files.is_empty(), "{files:#?}");
    let conversations =
        support::folder_contents(&user_data.path().join("ai/chats/project-ai-tasks"));
    assert_eq!(
        conversations.len(),
        4,
        "two conversations, JSON and Markdown each"
    );
}

#[test]
fn a_conversation_without_test_run_loads_unchanged() {
    let user_data = UserDataFolder::new();
    let orchestrator = {
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        orchestrator
            .open_project(support::fixture_project("ai-tasks/project").path())
            .unwrap();
        orchestrator
    };
    let chat = AiChatRecord {
        lines: vec![AiChatLine::User {
            text: "Hallo".to_string(),
            mode: None,
        }],
        ..AiChatRecord::default()
    };
    orchestrator.save_ai_chat(&chat).unwrap();

    let id = orchestrator.ai_chats().unwrap()[0].id.clone();
    let loaded = orchestrator.ai_chat_by_id(&id).unwrap();
    assert_eq!(loaded.test_run, None);
    let json = fs::read_to_string(
        user_data
            .path()
            .join(format!("ai/chats/project-ai-tasks/{id}.json")),
    )
    .unwrap();
    let saved: Value = serde_json::from_str(&json).unwrap();
    assert!(saved["testRun"].is_null(), "{json}");
    let markdown = fs::read_to_string(
        user_data
            .path()
            .join(format!("ai/chats/project-ai-tasks/{id}.md")),
    )
    .unwrap();
    assert!(!markdown.contains("Testauftrag"), "{markdown}");
    // A file from before #296 has no `testRun` at all.
    let old: AiChatRecord = serde_json::from_str(r#"{ "lines": [] }"#).unwrap();
    assert_eq!(old.test_run, None);
}

#[test]
fn the_user_data_folder_is_the_one_of_the_app_unless_the_variable_names_another() {
    let environment = |name: &str| match name {
        "APPDATA" => Some("C:/Users/x/AppData/Roaming".to_string()),
        "HOME" => Some("/home/x".to_string()),
        _ => None,
    };
    let folder = user_data_folder(environment).unwrap();
    assert!(folder.ends_with("de.formwerk.desktop"), "{folder:?}");

    let overridden = |name: &str| match name {
        USER_DATA_VARIABLE => Some("D:/Test".to_string()),
        other => environment(other),
    };
    assert_eq!(
        user_data_folder(overridden).unwrap(),
        PathBuf::from("D:/Test")
    );

    let message = user_data_folder(|_| None).unwrap_err();
    assert!(message.contains(USER_DATA_VARIABLE), "{message}");
}
