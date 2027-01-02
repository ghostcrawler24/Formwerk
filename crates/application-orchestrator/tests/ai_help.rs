//! Questions about Formwerk (#521) at Seam B (ADR 0001): the reading tool `read_help`, offered
//! in every mode, gives the section of the operating help that fits a heading or keyword, from
//! `Documentation/zeichenwerkzeuge/` and `Documentation/ui/`, built into the program. What is
//! only planned is never given as an instruction. The order goes to a scripted fake provider
//! ([`ScriptedProvider`]), which keeps what it got.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderStatus, run_ai_order,
};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// The results of `read_help` for each of `queries`, asked in one round in `mode`, the lines
/// of the chat and the first request.
fn ask(mode: AiMode, queries: &[&str]) -> (Vec<String>, Vec<AiChatLine>, AiRequest) {
    let calls: Vec<Value> = queries
        .iter()
        .map(|query| json!({ "name": "read_help", "arguments": { "query": query } }))
        .collect();
    let script = json!([{ "toolCalls": calls }, { "text": "Fertig." }]).to_string();
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Wie zeichne ich ein gedrehtes Rechteck?".to_string(),
        mode,
        provider: None,
        model: None,
    };

    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    let results = match requests.last().unwrap().messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| {
                assert!(!result.is_error, "{}", result.content);
                result.content.clone()
            })
            .collect(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    };
    (results, end.lines, requests[0].clone())
}

/// The result of `read_help` for one query in Ask Mode.
fn help(query: &str) -> String {
    ask(AiMode::Ask, &[query]).0.remove(0)
}

/// The start of the answer for something that does not exist yet.
const PLANNED: &str = "gibt es in Formwerk noch nicht";
/// The start of the answer for something the help does not know.
const UNKNOWN: &str = "Nichts gefunden";

#[test]
fn a_question_about_the_rotated_rectangle_gets_its_section() {
    let questions = [
        "gedrehtes Rechteck",
        "Wie zeichne ich ein gedrehtes Rechteck?",
        "Rechteck gedreht zeichnen",
        "GEDREHTE RECHTECKE",
    ];
    let (results, lines, _) = ask(AiMode::Ask, &questions);

    for (question, result) in questions.iter().zip(&results) {
        assert!(
            result.starts_with("# Gedrehtes Rechteck zeichnen (Wand und Decke)\n"),
            "{question}: {result}"
        );
        assert!(
            result.contains("Der dritte Klick gibt die Tiefe"),
            "{question}"
        );
    }
    assert!(
        matches!(&lines[0], AiChatLine::System { ok: true, .. }),
        "{lines:?}"
    );
}

#[test]
fn umlauts_sharp_s_and_plural_do_not_matter() {
    for (query, heading) in [
        ("Waende zeichnen", "# Wand zeichnen"),
        ("Türen setzen", "# Tür setzen"),
        ("Tuer setzen", "# Tür setzen"),
        ("Geschoße verwalten", "# Geschosse verwalten"),
        ("Aussparungen in Decken", "# Aussparung in der Decke"),
        (
            "Wand rotieren",
            "# Wand verschieben, drehen, spiegeln, kopieren",
        ),
        (
            "Wand stutzen",
            "# Wand stutzen, versetzen, anpassen, teilen",
        ),
    ] {
        let result = help(query);
        assert!(result.starts_with(heading), "{query}: {result}");
    }
}

#[test]
fn other_hits_follow_as_a_list_of_headings() {
    let result = help("Rechteck");

    assert!(result.contains("read_help mit der Überschrift"), "{result}");
    assert!(result.contains("- Gedrehtes Rechteck zeichnen"), "{result}");
    assert_eq!(
        result.matches("\n# ").count(),
        0,
        "only one section: {result}"
    );
}

#[test]
fn an_unknown_keyword_gets_the_list_of_headings() {
    let result = help("Quantenphysik");

    assert!(result.starts_with(UNKNOWN), "{result}");
    for heading in ["- Wand zeichnen", "- Decke zeichnen", "- KI-Chat"] {
        assert!(result.contains(heading), "{heading}: {result}");
    }
}

#[test]
fn what_is_only_planned_is_not_given_as_an_instruction() {
    for query in [
        "Dach zeichnen",
        "Freiform",
        "Raum als Zone",
        "Stütze setzen",
        "Bauteile gruppieren",
        "Wie exportiere ich eine DXF?",
    ] {
        let result = help(query);
        assert!(result.contains(PLANNED), "{query}: {result}");
        assert!(!result.contains("\n# "), "{query}: {result}");
        assert!(!result.starts_with("# "), "{query}: {result}");
    }
}

#[test]
fn every_mode_offers_it_and_no_documentation_is_in_the_system_text() {
    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let (results, _, request) = ask(mode, &["gedrehtes Rechteck"]);

        assert!(
            request.tools.iter().any(|tool| tool.name == "read_help"),
            "{mode:?}"
        );
        assert!(request.system.contains("read_help"), "{mode:?}");
        // A sentence of the section it gets on its call.
        let sentence = "Der dritte Klick gibt die Tiefe";
        assert!(results[0].contains(sentence), "{mode:?}");
        assert!(!request.system.contains(sentence), "{mode:?}");
        assert!(
            !request.system.contains("Gedrehtes Rechteck zeichnen"),
            "{mode:?}"
        );
    }
}

/// Everyday words of a question („Objekt“, „Größe“) do not make it one about something planned.
#[test]
fn a_question_about_what_exists_is_not_taken_for_something_planned() {
    for (query, heading) in [
        ("Wie lösche ich ein Objekt?", "# Löschen"),
        (
            "Wie ändere ich die Größe eines Fensters?",
            "# Fenster und Türen ändern",
        ),
        ("Objekt auswählen", "# Auswählen"),
        ("Wie ändert man einen Layer?", "# Layer"),
        ("Treppe", "# Treppe anlegen"),
        ("Wie zeichne ich eine Treppe?", "# Treppe anlegen"),
        (
            "Wendeltreppen",
            "# Wendeltreppe, gewendelte Stufen und Spindeltreppe",
        ),
    ] {
        let result = help(query);
        assert!(result.starts_with(heading), "{query}: {result}");
    }
}

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The Markdown files of `folders` below the repository.
fn files(folders: &[&str]) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for folder in folders {
        for entry in fs::read_dir(repository().join(folder)).unwrap() {
            let path = entry.unwrap().path();
            let text = fs::read_to_string(&path).unwrap().replace("\r\n", "\n");
            files.push((path.display().to_string(), text));
        }
    }
    files
}

fn documentation() -> Vec<(String, String)> {
    files(&["Documentation/zeichenwerkzeuge", "Documentation/ui"])
}

/// The headings `### …` of the part `## Bedienung` of `text`.
fn help_headings(text: &str) -> Vec<&str> {
    text.lines()
        .skip_while(|line| *line != "## Bedienung")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.strip_prefix("### "))
        .collect()
}

/// The terms of the lines `<!-- read_help geplant: … -->` of `text`.
fn planned_terms(text: &str) -> Vec<&str> {
    text.lines()
        .filter_map(|line| line.strip_prefix("<!-- read_help geplant:"))
        .filter_map(|line| line.strip_suffix("-->"))
        .flat_map(|terms| terms.split(','))
        .map(str::trim)
        .collect()
}

#[test]
fn every_documentation_file_is_classified_and_built_into_the_program() {
    let index = help("");
    let mut planned = Vec::new();
    for (path, text) in documentation() {
        let headings = help_headings(&text);
        let terms = planned_terms(&text);
        assert!(
            !headings.is_empty() || !terms.is_empty(),
            "{path}: neither a part „## Bedienung“ nor „<!-- read_help geplant: … -->“"
        );
        for heading in headings {
            assert!(
                index.contains(&format!("- {heading}\n")),
                "{path}: {heading}"
            );
        }
        planned.extend(terms.into_iter().map(str::to_string));
    }
    let queries: Vec<&str> = planned.iter().map(String::as_str).collect();

    let (results, _, _) = ask(AiMode::Ask, &queries);

    for (term, result) in queries.iter().zip(results) {
        assert!(result.contains(PLANNED), "{term}: {result}");
    }
}

#[test]
fn every_section_is_short_and_free_of_developer_notes() {
    let headings: Vec<String> = documentation()
        .iter()
        .flat_map(|(_, text)| help_headings(text))
        .map(str::to_string)
        .collect();
    let queries: Vec<&str> = headings.iter().map(String::as_str).collect();

    let (results, _, _) = ask(AiMode::Ask, &queries);

    for (heading, result) in queries.iter().zip(results) {
        assert!(
            result.starts_with(&format!("# {heading}\n")),
            "{heading}: {result}"
        );
        assert!(result.len() <= 2200, "{heading}: {} bytes", result.len());
        for note in ["](", "<!--", "Gebaut", "issues/"] {
            assert!(!result.contains(note), "{heading}: {note}");
        }
    }
}

#[test]
fn every_tool_of_the_toolbar_has_its_help() {
    // The tools of the Tool Registry name themselves `action: { id: "…-tool", label: "…" }`.
    let mut labels = Vec::new();
    for entry in fs::read_dir(repository().join("app/src/workspace")).unwrap() {
        let text = fs::read_to_string(entry.unwrap().path()).unwrap();
        for line in text.lines() {
            let line = line.trim();
            if line.starts_with("action: {") && line.contains("-tool\", label: \"") {
                let label = line.split("label: \"").nth(1).unwrap();
                labels.push(label.split('"').next().unwrap().to_string());
            }
        }
    }
    assert!(labels.len() >= 6, "{labels:?}");
    let queries: Vec<&str> = labels.iter().map(String::as_str).collect();

    let (results, _, _) = ask(AiMode::Ask, &queries);

    for (label, result) in queries.iter().zip(results) {
        assert!(result.starts_with("# "), "{label}: {result}");
    }
}

#[test]
fn nesting_and_promotion_have_their_help() {
    for (query, heading) in [
        ("Detail fördern", "# Detail fördern\n"),
        ("Wie fördere ich den Rahmen?", "# Detail fördern\n"),
        ("Detail zurücknehmen", "# Detail zurücknehmen\n"),
        (
            "In Block aufnehmen",
            "# In Block aufnehmen und aus Block lösen\n",
        ),
    ] {
        let result = help(query);
        assert!(result.starts_with(heading), "{query}: {result}");
    }
}
