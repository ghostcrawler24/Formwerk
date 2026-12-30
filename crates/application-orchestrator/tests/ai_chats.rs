//! Gesprächsarchiv (#281) at Seam B (ADR 0001): every conversation with the AI is a file of
//! its own in the user-local folder, `ai/chats/<ID of the project>/<ID of the conversation>`
//! as JSON (the source) and Markdown (derived from it, for people). *Neuer Chat* begins
//! another conversation and leaves the old one. Never in the project folder.

use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use application_orchestrator::ai::{
    AiChatLine, AiChatRecord, AiEntryChange, AiEntryStatus, AiMode, AiPatch, AiPatchedEntry,
    AiPatchedField, AiSetEntry,
};
use application_orchestrator::{ChangeOperation, Orchestrator, ParameterKind, ParameterState};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// 2026-11-01 09:30:00 UTC; the clock of a test runs a minute with every ask.
const START: u64 = 1_793_525_400;

fn open(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    let asked = Arc::new(AtomicU64::new(0));
    orchestrator.set_ai_clock(move || {
        UNIX_EPOCH + Duration::from_secs(START + 60 * asked.fetch_add(1, Ordering::SeqCst))
    });
    orchestrator.open_project(project.path()).unwrap();
    (orchestrator, project)
}

fn user(text: &str, mode: Option<AiMode>) -> AiChatLine {
    AiChatLine::User {
        text: text.to_string(),
        mode,
    }
}

fn ai(text: &str) -> AiChatLine {
    AiChatLine::Ai {
        text: text.to_string(),
    }
}

fn chat(lines: Vec<AiChatLine>) -> AiChatRecord {
    AiChatRecord {
        provider: Some("claude".to_string()),
        model: Some("klein-1".to_string()),
        lines,
        ..AiChatRecord::default()
    }
}

/// The files of the conversations of the project, by name.
fn archive(user_data: &UserDataFolder) -> Vec<(String, Vec<u8>)> {
    let folder = user_data
        .path()
        .join("ai/chats/project-valid-hosted-opening");
    if !folder.exists() {
        return Vec::new();
    }
    folder_contents(&folder)
}

fn names(files: &[(String, Vec<u8>)], extension: &str) -> Vec<String> {
    files
        .iter()
        .filter(|(name, _)| name.ends_with(extension))
        .map(|(name, _)| name.clone())
        .collect()
}

fn text_of(files: &[(String, Vec<u8>)], extension: &str) -> String {
    let file = files
        .iter()
        .find(|(name, _)| name.ends_with(extension))
        .unwrap();
    String::from_utf8(file.1.clone()).unwrap()
}

#[test]
fn two_conversations_with_a_new_chat_between_are_two_pairs_of_files_outside_the_project() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project) = open(&user_data);
    let in_the_project = folder_contents(project.path());

    orchestrator
        .save_ai_chat(&chat(vec![user("Hallo?", Some(AiMode::Ask)), ai("Hallo.")]))
        .unwrap();
    orchestrator.new_ai_chat().unwrap();
    assert_eq!(orchestrator.ai_chat().unwrap(), AiChatRecord::default());
    orchestrator
        .save_ai_chat(&chat(vec![user("Zweiter Chat", None)]))
        .unwrap();

    let files = archive(&user_data);
    let json = names(&files, ".json");
    let markdown = names(&files, ".md");
    assert_eq!(json.len(), 2, "{files:?}");
    assert_eq!(markdown.len(), 2);
    for name in &json {
        // <yyyymmdd>-<hhmmss>-<six hex digits>
        let stem = name.strip_suffix(".json").unwrap();
        assert!(markdown.contains(&format!("{stem}.md")));
        let parts: Vec<&str> = stem.split('-').collect();
        assert_eq!(parts[0], "20261101");
        assert_eq!(parts[1].len(), 6);
        assert_eq!(parts[2].len(), 6);
        assert!(parts[2].chars().all(|c| c.is_ascii_hexdigit()));
    }
    assert_eq!(
        orchestrator.ai_chat().unwrap().lines,
        vec![user("Zweiter Chat", None)]
    );
    assert_eq!(folder_contents(project.path()), in_the_project);

    // The current conversation continues in its own file.
    let mut current = orchestrator.ai_chat().unwrap();
    current.lines.push(ai("Antwort"));
    orchestrator.save_ai_chat(&current).unwrap();
    assert_eq!(names(&archive(&user_data), ".json").len(), 2);
    assert_eq!(orchestrator.ai_chat().unwrap().lines.len(), 2);
}

#[test]
fn the_markdown_is_derived_from_the_json_with_the_sections_of_the_conversation() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let entry = |title: &str, status, ids: &[&str], message: Option<&str>| AiSetEntry {
        title: title.to_string(),
        status,
        changes: ids
            .iter()
            .map(|id| AiEntryChange {
                entity_id: id.to_string(),
                label: format!("Wand {id}"),
                operation: ChangeOperation::Created,
                component: None,
                parameters: Vec::new(),
            })
            .collect(),
        warnings: Vec::new(),
        message: message.map(str::to_string),
        patch: None,
    };
    // The chat names the fields of a patch, not only what the user sees as its title.
    let patch = AiSetEntry {
        patch: Some(AiPatch {
            file: "cad/layers.json".to_string(),
            entries: vec![AiPatchedEntry {
                name: "Layer „Wand“".to_string(),
                fields: vec![AiPatchedField {
                    pointer: "/entries/0/name".to_string(),
                    label: Some("Name".to_string()),
                    kind: Some(ParameterKind::Text),
                    before: ParameterState::Set {
                        value: "Wand".into(),
                    },
                    after: ParameterState::Missing,
                    before_name: None,
                    after_name: None,
                }],
            }],
            components: vec!["wall-001".to_string()],
        }),
        ..entry(
            "Layer „Wand“ ändern",
            AiEntryStatus::Accepted,
            &["layer-001"],
            None,
        )
    };
    orchestrator
        .save_ai_chat(&chat(vec![
            user("Lege eine Wand an\n📎 plan.pdf", Some(AiMode::Approval)),
            AiChatLine::System {
                ok: true,
                text: "Übersicht gelesen".to_string(),
            },
            AiChatLine::System {
                ok: false,
                text: "Wand nicht gefunden
wall-099 gibt es nicht"
                    .to_string(),
            },
            ai("Ich habe eine Wand angelegt."),
            AiChatLine::ChangeSet {
                entries: vec![
                    entry("Wand anlegen", AiEntryStatus::Accepted, &["wall-004"], None),
                    entry(
                        "Wand teilen",
                        AiEntryStatus::Open,
                        &["wall-001", "wall-007"],
                        None,
                    ),
                    entry(
                        "Wand verschieben",
                        AiEntryStatus::Blocked,
                        &[],
                        Some("gesperrt"),
                    ),
                    patch.clone(),
                ],
            },
            AiChatLine::ChangeSet {
                entries: Vec::new(),
            },
            AiChatLine::Account {
                text: "Kein API-Key gesetzt".to_string(),
            },
            user("Alter Auftrag ohne Modus", None),
        ]))
        .unwrap();

    let files = archive(&user_data);
    let expected = "\
# Gespräch vom 2026-11-01, 09:30:00 UTC

Anbieter: claude · Modell: klein-1

**Nutzer** (Approval):

Lege eine Wand an
📎 plan.pdf

> ✓ Übersicht gelesen

> ✗ Wand nicht gefunden
>
> wall-099 gibt es nicht

**KI**:

Ich habe eine Wand angelegt.

> ✓ Wand anlegen #wall-004 (angenommen)

> ✓ Wand teilen #wall-001, #wall-007 (offen)

> ✗ Wand verschieben (blockiert: gesperrt)

> ✓ Patch an cad/layers.json: /entries/0/name \"Wand\" → (leer) #layer-001 (angenommen)

> ✗ Kein API-Key gesetzt

**Nutzer**:

Alter Auftrag ohne Modus
";
    assert_eq!(text_of(&files, ".md"), expected);

    // The JSON is the source: it holds the lines, the ID and the start.
    let record: AiChatRecord = serde_json::from_str(&text_of(&files, ".json")).unwrap();
    let json_name = names(&files, ".json").remove(0);
    assert_eq!(record.id.as_deref(), json_name.strip_suffix(".json"));
    assert_eq!(record.started.as_deref(), Some("2026-11-01T09:30:00Z"));
    assert_eq!(record.lines.len(), 8);
    assert!(record.lines.iter().any(|line| matches!(
        line,
        AiChatLine::ChangeSet { entries } if entries.contains(&patch)
    )));

    // Saving again derives the Markdown anew.
    let mut current = orchestrator.ai_chat().unwrap();
    current.lines.push(ai("Noch etwas."));
    orchestrator.save_ai_chat(&current).unwrap();
    let again = text_of(&archive(&user_data), ".md");
    assert!(again.ends_with("**KI**:\n\nNoch etwas.\n"), "{again}");
}

#[test]
fn only_an_entry_that_lapsed_is_called_so_whatever_the_message_of_a_rejected_one() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let entry = |title: &str, status, message: &str| AiSetEntry {
        title: title.to_string(),
        status,
        changes: Vec::new(),
        warnings: Vec::new(),
        message: Some(message.to_string()),
        patch: None,
    };

    orchestrator
        .save_ai_chat(&chat(vec![AiChatLine::ChangeSet {
            entries: vec![
                entry("Eins", AiEntryStatus::Rejected, "verfallen: steht im Namen"),
                entry("Zwei", AiEntryStatus::Lapsed, "neuer Auftrag"),
            ],
        }]))
        .unwrap();

    let markdown = text_of(&archive(&user_data), ".md");
    assert!(
        markdown.ends_with("> ✗ Eins (abgelehnt)\n\n> ✗ Zwei (verfallen: neuer Auftrag)\n"),
        "{markdown}"
    );
}

#[test]
fn an_empty_new_chat_writes_no_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);

    orchestrator.new_ai_chat().unwrap();
    orchestrator.save_ai_chat(&AiChatRecord::default()).unwrap();
    assert!(archive(&user_data).is_empty());

    orchestrator
        .save_ai_chat(&chat(vec![user("Eins", None)]))
        .unwrap();
    orchestrator.new_ai_chat().unwrap();
    orchestrator.new_ai_chat().unwrap();
    orchestrator.save_ai_chat(&AiChatRecord::default()).unwrap();
    assert_eq!(names(&archive(&user_data), ".json").len(), 1);
}

#[test]
fn the_chat_from_before_becomes_the_first_conversation() {
    let user_data = UserDataFolder::new();
    let old = user_data
        .path()
        .join("ai/chats/project-valid-hosted-opening.json");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(
        &old,
        r#"{"provider":"claude","model":"klein-1","lines":[{"kind":"user","text":"Von früher"},{"kind":"ai","text":"Ja."}]}"#,
    )
    .unwrap();
    let (orchestrator, _project) = open(&user_data);

    let chat = orchestrator.ai_chat().unwrap();

    assert_eq!(chat.lines, vec![user("Von früher", None), ai("Ja.")]);
    assert_eq!(chat.provider.as_deref(), Some("claude"));
    assert!(!old.exists(), "the old file should be gone");
    let files = archive(&user_data);
    assert_eq!(names(&files, ".json").len(), 1);
    assert_eq!(names(&files, ".md").len(), 1);
    // The ID is that of the date of change of the old file: the current year at least.
    let id = chat.id.as_deref().unwrap();
    assert!(id.starts_with("20"), "{id}");
    assert_eq!(id.len(), "20261101-093000-abcdef".len());
    assert!(text_of(&files, ".md").contains("Von früher"));

    // It goes on as the current conversation.
    let mut current = orchestrator.ai_chat().unwrap();
    current.lines.push(ai("Weiter."));
    orchestrator.save_ai_chat(&current).unwrap();
    assert_eq!(names(&archive(&user_data), ".json").len(), 1);
}

/// A conversation as it was saved before #514: its AI Change Set has entries without `patch`,
/// the title of an AI Patch still naming file and fields, and the file has no `outcomes`.
const CHAT_BEFORE_514: &str = r##"{
  "id": "20261101-093000-abcdef",
  "started": "2026-11-01T09:30:00Z",
  "provider": "claude",
  "lines": [
    { "kind": "user", "text": "Nenne den Layer Mauer", "mode": "fullAccess" },
    { "kind": "changeSet", "entries": [
      {
        "title": "Patch an cad/layers.json: /entries/0/name \"Wand\" → \"Mauer\"",
        "status": "accepted",
        "changes": [
          { "entityId": "layer-001", "label": "Layer „Mauer“", "operation": "updated" }
        ],
        "warnings": []
      },
      {
        "title": "Wand verschieben",
        "status": "blocked",
        "changes": [],
        "warnings": [],
        "message": "gesperrt"
      }
    ] },
    { "kind": "ai", "text": "Erledigt." }
  ]
}"##;

#[test]
fn a_conversation_saved_before_the_fields_of_a_patch_is_read_and_stays_in_its_markdown() {
    let user_data = UserDataFolder::new();
    let folder = user_data
        .path()
        .join("ai/chats/project-valid-hosted-opening");
    fs::create_dir_all(&folder).unwrap();
    let id = "20261101-093000-abcdef";
    fs::write(folder.join(format!("{id}.json")), CHAT_BEFORE_514).unwrap();
    let (orchestrator, _project) = open(&user_data);

    let list = orchestrator.ai_chats().unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].id, id);
    assert_eq!(list[0].lines, 3);
    assert_eq!(list[0].first_user.as_deref(), Some("Nenne den Layer Mauer"));
    let read = orchestrator.ai_chat_by_id(id).unwrap();
    assert!(matches!(
        &read.lines[1],
        AiChatLine::ChangeSet { entries }
            if entries.len() == 2 && entries.iter().all(|entry| entry.patch.is_none())
    ));

    // It is the current conversation and goes on; its Markdown is derived with what it holds.
    let mut current = orchestrator.ai_chat().unwrap();
    assert_eq!(current, read);
    current.lines.push(ai("Weiter."));
    orchestrator.save_ai_chat(&current).unwrap();
    let markdown = text_of(&archive(&user_data), ".md");
    for quote in [
        "> ✓ Patch an cad/layers.json: /entries/0/name \"Wand\" → \"Mauer\" #layer-001 (angenommen)",
        "> ✗ Wand verschieben (blockiert: gesperrt)",
    ] {
        assert!(markdown.contains(quote), "{markdown}");
    }
}

#[test]
fn an_empty_or_invalid_chat_from_before_just_goes() {
    for content in [r#"{"lines":[]}"#, "{ kaputt"] {
        let user_data = UserDataFolder::new();
        let old = user_data
            .path()
            .join("ai/chats/project-valid-hosted-opening.json");
        fs::create_dir_all(old.parent().unwrap()).unwrap();
        fs::write(&old, content).unwrap();
        let (orchestrator, _project) = open(&user_data);

        assert_eq!(orchestrator.ai_chat().unwrap(), AiChatRecord::default());
        assert!(!old.exists());
        assert!(archive(&user_data).is_empty());
    }
}

#[test]
fn the_latest_conversation_is_the_current_one_after_a_restart() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    orchestrator
        .save_ai_chat(&chat(vec![user("Eins", None)]))
        .unwrap();
    orchestrator.new_ai_chat().unwrap();
    orchestrator
        .save_ai_chat(&chat(vec![user("Zwei", None)]))
        .unwrap();

    let (restarted, _same) = open(&user_data);

    assert_eq!(restarted.ai_chat().unwrap().lines, vec![user("Zwei", None)]);
}

/// Saves `lines` as a conversation of its own (a *Neuer Chat* before it) and returns its ID.
fn conversation(orchestrator: &Orchestrator, lines: Vec<AiChatLine>) -> String {
    orchestrator.new_ai_chat().unwrap();
    orchestrator.save_ai_chat(&chat(lines)).unwrap();
    orchestrator.ai_chat().unwrap().id.unwrap()
}

#[test]
fn the_list_has_the_newest_first_with_the_fields_of_each_conversation() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    assert!(orchestrator.ai_chats().unwrap().is_empty());
    let long = "x".repeat(200);
    let first = conversation(
        &orchestrator,
        vec![ai("Vorspann"), user("Hallo?", None), ai("Hallo.")],
    );
    let second = conversation(&orchestrator, vec![user(&long, Some(AiMode::Ask))]);

    let list = orchestrator.ai_chats().unwrap();

    assert_eq!(
        list.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        vec![second.as_str(), first.as_str()]
    );
    assert_eq!(list[0].started, "2026-11-01T09:31:00Z");
    assert_eq!(list[1].started, "2026-11-01T09:30:00Z");
    assert_eq!(list[1].provider.as_deref(), Some("claude"));
    assert_eq!(list[1].model.as_deref(), Some("klein-1"));
    assert_eq!(list[1].lines, 3);
    // The first line of the user, not the first line.
    assert_eq!(list[1].first_user.as_deref(), Some("Hallo?"));
    assert_eq!(list[0].lines, 1);
    assert_eq!(list[0].first_user.as_deref(), Some("x".repeat(80).as_str()));
}

#[test]
fn the_list_leaves_out_a_missing_or_invalid_file() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let kept = conversation(&orchestrator, vec![user("Bleibt", None)]);
    let broken = conversation(&orchestrator, vec![user("Kaputt", None)]);
    let lone_markdown = "20261101-120000-abcdef";
    let folder = user_data
        .path()
        .join("ai/chats/project-valid-hosted-opening");
    fs::write(folder.join(format!("{broken}.json")), "{ kaputt").unwrap();
    fs::write(folder.join(format!("{lone_markdown}.md")), "# Nur Markdown").unwrap();

    let list = orchestrator.ai_chats().unwrap();

    assert_eq!(
        list.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        vec![kept.as_str()]
    );
}

#[test]
fn a_conversation_can_be_read_by_its_id_and_a_missing_one_says_so() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let old = conversation(&orchestrator, vec![user("Alt", None), ai("Ja.")]);
    conversation(&orchestrator, vec![user("Neu", None)]);

    let read = orchestrator.ai_chat_by_id(&old).unwrap();

    assert_eq!(read.lines, vec![user("Alt", None), ai("Ja.")]);
    assert_eq!(read.id.as_deref(), Some(old.as_str()));
    // Reading does not make it the current one.
    assert_eq!(
        orchestrator.ai_chat().unwrap().lines,
        vec![user("Neu", None)]
    );
    let error = orchestrator
        .ai_chat_by_id("20200101-000000-000000")
        .unwrap_err();
    assert!(error.to_string().contains("gibt es nicht"), "{error}");
    assert!(orchestrator.ai_chat_by_id("../../x").is_err());
}

#[test]
fn deleting_removes_both_files_and_only_those() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let old = conversation(&orchestrator, vec![user("Alt", None)]);
    let current = conversation(&orchestrator, vec![user("Neu", None)]);

    orchestrator.delete_ai_chat(&old).unwrap();

    let files = archive(&user_data);
    assert_eq!(
        names(&files, ".json"),
        vec![format!("{current}.json")],
        "{files:?}"
    );
    assert_eq!(names(&files, ".md"), vec![format!("{current}.md")]);
    assert_eq!(
        orchestrator.ai_chat().unwrap().lines,
        vec![user("Neu", None)]
    );
    let error = orchestrator.delete_ai_chat(&old).unwrap_err();
    assert!(error.to_string().contains("gibt es nicht"), "{error}");
}

#[test]
fn deleting_the_current_conversation_empties_the_chat_and_a_save_begins_another() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open(&user_data);
    let before = conversation(&orchestrator, vec![user("Alt", None)]);
    let current = conversation(&orchestrator, vec![user("Aktuell", None)]);

    orchestrator.delete_ai_chat(&current).unwrap();

    assert_eq!(orchestrator.ai_chat().unwrap(), AiChatRecord::default());
    assert_eq!(names(&archive(&user_data), ".json").len(), 1);
    // The older one does not become the current one by itself; the next save is a new file.
    orchestrator
        .save_ai_chat(&chat(vec![user("Danach", None)]))
        .unwrap();
    let list = orchestrator.ai_chats().unwrap();
    assert_eq!(list.len(), 2);
    assert!(list.iter().any(|row| row.id == before));
    assert_eq!(
        orchestrator.ai_chat().unwrap().lines,
        vec![user("Danach", None)]
    );
}

#[test]
fn the_archive_operations_need_an_open_project() {
    let user_data = UserDataFolder::new();
    let orchestrator = orchestrator_with(FakeEngine::new(), &user_data);

    assert!(orchestrator.ai_chats().is_err());
    assert!(orchestrator.ai_chat_by_id("x").is_err());
    assert!(orchestrator.delete_ai_chat("x").is_err());
}
