//! Das Werkzeug `read_project_file` (#285) at Seam B (ADR 0001): the AI reads the text
//! files of the project from the snapshot of the orchestrator, not from the disk, in every
//! mode; paths outside the allowed places are refused with a message that names them.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiRequest, ScriptedProvider};
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use application_orchestrator::{Orchestrator, ParameterSetting, ParameterValue};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The project `valid-wall-hosted-opening` open in a new orchestrator whose only AI
/// provider plays `script`; `prepare` may add files to the folder before it is opened.
fn open_with(
    user_data: &UserDataFolder,
    script: &str,
    prepare: impl FnOnce(&ProjectFixture),
) -> (Mutex<Orchestrator>, Arc<ScriptedProvider>, ProjectFixture) {
    let provider = Arc::new(ScriptedProvider::from_json(script).unwrap());
    let project = support::fixture_project("valid-wall-hosted-opening");
    prepare(&project);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    (Mutex::new(orchestrator), provider, project)
}

fn order(mode: AiMode) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: "Lies die Datei.".to_string(),
        mode,
        provider: None,
        model: None,
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, mode: AiMode) -> AiOrderEnd {
    run_ai_order(orchestrator, &order(mode), &AiCancel::new())
}

/// The results of the tools in the last request, one text per call.
fn tool_results(request: &AiRequest) -> Vec<String> {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| result.content.clone())
            .collect(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// One scripted answer that calls `read_project_file` with `path`.
fn read(path: &str) -> String {
    format!(
        r#"{{ "toolCalls": [{{ "name": "read_project_file", "arguments": {{ "path": {path:?} }} }}] }}"#
    )
}

#[test]
fn the_tool_gives_the_file_as_the_snapshot_holds_it() {
    let user_data = UserDataFolder::new();
    let script = format!(
        "[{}, {{ \"text\": \"Gelesen.\" }}]",
        read("objects/wall-001/object.json")
    );
    let (orchestrator, provider, project) = open_with(&user_data, &script, |_| {});
    let on_disk =
        std::fs::read_to_string(project.path().join("objects/wall-001/object.json")).unwrap();

    let end = run(&orchestrator, AiMode::Ask);

    assert_eq!(end.status, AiOrderStatus::Answered);
    assert_eq!(
        end.lines[0],
        AiChatLine::System {
            ok: true,
            text: "Datei objects/wall-001/object.json gelesen".to_string(),
        }
    );
    assert_eq!(tool_results(&provider.requests()[1]), [on_disk]);
}

#[test]
fn the_tool_reads_a_change_that_is_not_committed_yet() {
    let user_data = UserDataFolder::new();
    let script = format!(
        "[{}, {{ \"text\": \"Gelesen.\" }}]",
        read("objects/wall-001/object.json")
    );
    let (orchestrator, provider, _project) = open_with(&user_data, &script, |_| {});
    orchestrator
        .lock()
        .unwrap()
        .change_object_parameters(
            &["wall-001".to_string()],
            &[ParameterSetting {
                key: "thickness".to_string(),
                value: Some(ParameterValue::Number(0.37)),
            }],
        )
        .unwrap();

    run(&orchestrator, AiMode::Ask);

    let result = &tool_results(&provider.requests()[1])[0];
    assert!(result.contains("0.37"), "{result}");
}

#[test]
fn paths_outside_the_allowed_places_are_refused_with_the_places() {
    let user_data = UserDataFolder::new();
    let absolute = std::env::temp_dir()
        .join("x.json")
        .to_string_lossy()
        .into_owned();
    let paths = [
        ".git/config",
        "../x",
        "objects/../../x",
        absolute.as_str(),
        "/etc/passwd",
        "provenance/ai/a.jsonl",
        "objects",
        "",
    ];
    let calls: Vec<String> = paths.iter().map(|path| read(path)).collect();
    // One tool call per answer: the script plays them in turn.
    let script = format!("[{}, {{ \"text\": \"Fertig.\" }}]", calls.join(", "));
    let (orchestrator, provider, _project) = open_with(&user_data, &script, |_| {});

    let end = run(&orchestrator, AiMode::Ask);

    assert_eq!(end.status, AiOrderStatus::Answered);
    let requests = provider.requests();
    for (index, path) in paths.iter().enumerate() {
        let result = &tool_results(&requests[index + 1])[0];
        for place in [
            "project.json",
            "storeys.json",
            "AGENTS.md",
            "objects/",
            "cad/",
            "views/",
            "saved-views/",
            "schema/",
        ] {
            assert!(
                result.contains(place),
                "{path:?} should name {place}: {result}"
            );
        }
    }
    assert!(matches!(
        &end.lines[0],
        AiChatLine::System { ok: false, .. }
    ));
}

/// The Views and the Saved Views (#595), beside their commands.
#[test]
fn the_ai_reads_the_file_of_a_view_and_of_a_saved_view() {
    const SAVED_VIEW: &str = r#"{
  "id": "saved-view-001",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Werkplan",
  "viewRef": "view-001",
  "scale": 50
}
"#;
    let user_data = UserDataFolder::new();
    let script = format!(
        r#"[{}, {}, {{ "text": "Fertig." }}]"#,
        read("views/view-001/view.json"),
        read("saved-views/saved-view-001.json")
    );
    let (orchestrator, provider, project) = open_with(&user_data, &script, |project| {
        project.write("saved-views/saved-view-001.json", SAVED_VIEW);
    });

    run(&orchestrator, AiMode::Ask);

    let requests = provider.requests();
    let view = std::fs::read_to_string(project.path().join("views/view-001/view.json")).unwrap();
    for (request, text) in [(&requests[1], view.as_str()), (&requests[2], SAVED_VIEW)] {
        let result = &tool_results(request)[0];
        assert!(result.contains(text.trim_end()), "{result}");
    }
}

#[test]
fn a_file_over_256_kb_is_refused_and_a_missing_file_is_told() {
    let user_data = UserDataFolder::new();
    let script = format!(
        "[{}, {}, {}, {{ \"text\": \"Fertig.\" }}]",
        read("cad/big.json"),
        read("objects/wall-099/object.json"),
        read("schema/object.chair.schema.json"),
    );
    let (orchestrator, provider, _project) = open_with(&user_data, &script, |project| {
        let filler = "x".repeat(256 * 1024);
        project.write("cad/big.json", format!("{{\"filler\": \"{filler}\"}}"));
    });

    run(&orchestrator, AiMode::Ask);

    let requests = provider.requests();
    let big = &tool_results(&requests[1])[0];
    assert!(big.contains("256 KB"), "{big}");
    assert!(!big.contains("xxxxxxxx"), "the file should not be sent");
    let missing = &tool_results(&requests[2])[0];
    assert!(missing.contains("nicht gefunden"), "{missing}");
    assert!(
        missing.contains("objects/wall-099/object.json"),
        "{missing}"
    );
    let schema = &tool_results(&requests[3])[0];
    assert!(schema.contains("nicht gefunden"), "{schema}");
    assert!(
        schema.contains("schema/object.chair.schema.json"),
        "{schema}"
    );
}

#[test]
fn a_path_that_misses_a_known_component_names_where_it_lies() {
    let user_data = UserDataFolder::new();
    // window-001 is a Subblock: it lies in the folder of its topmost Block wall-001.
    let script = format!(
        "[{}, {}, {{ \"text\": \"Fertig.\" }}]",
        read("objects/window-001/object.json"),
        read("objects/wall-002/window-001.json"),
    );
    let (orchestrator, provider, _project) = open_with(&user_data, &script, |_| {});

    run(&orchestrator, AiMode::Ask);

    let requests = provider.requests();
    for (index, path) in [
        "objects/window-001/object.json",
        "objects/wall-002/window-001.json",
    ]
    .into_iter()
    .enumerate()
    {
        let result = &tool_results(&requests[index + 1])[0];
        assert!(result.contains("nicht gefunden"), "{result}");
        assert!(result.contains(path), "{result}");
        assert!(
            result.contains("objects/wall-001/window-001.json"),
            "{result}"
        );
    }
    // The tool says beforehand where a Subblock lies.
    let tool = requests[0]
        .tools
        .iter()
        .find(|tool| tool.name == "read_project_file")
        .unwrap();
    assert!(
        tool.description.contains("objects/<Block-ID>/<ID>.json"),
        "{}",
        tool.description
    );
}

#[test]
fn the_guide_and_the_schema_are_given_as_formwerk_writes_them() {
    let user_data = UserDataFolder::new();
    let script = format!(
        "[{}, {}, {{ \"text\": \"Gelesen.\" }}]",
        read("AGENTS.md"),
        read("schema\\object.wall.schema.json"),
    );
    // A guide of the user's own (without the head of Formwerk) stays on the disk when the
    // project opens (#403); the AI still gets the one Formwerk makes.
    let (orchestrator, provider, project) = open_with(&user_data, &script, |project| {
        project.write(
            "AGENTS.md",
            "<!-- Version der Agent-Doku: 999 -->\n\nVon Hand geändert.\n",
        );
    });
    let golden = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/agent-guide/AGENTS.md"),
    )
    .unwrap();

    let end = run(&orchestrator, AiMode::Ask);

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    assert_eq!(tool_results(&requests[1]), [golden]);
    assert_eq!(
        end.lines[0],
        AiChatLine::System {
            ok: true,
            text: "Datei AGENTS.md gelesen".to_string(),
        }
    );
    // Formwerk writes no schema into the folder (#403); the AI gets it all the same.
    assert!(!project.path().join("schema").exists());
    let schema: serde_json::Value = serde_json::from_str(&tool_results(&requests[2])[0]).unwrap();
    assert_eq!(schema["title"], "Formwerk: object.json der Bauteilart wall");
    assert!(
        schema["properties"]["parameters"]["properties"]["thickness"].is_object(),
        "{schema}"
    );
}

#[test]
fn the_tool_is_offered_in_every_mode_after_select_by_criteria() {
    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let user_data = UserDataFolder::new();
        let (orchestrator, provider, _project) =
            open_with(&user_data, r#"[{ "text": "Hallo." }]"#, |_| {});

        run(&orchestrator, mode);

        let request = &provider.requests()[0];
        let offered: Vec<&str> = request
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect();
        assert_eq!(
            &offered[..4],
            [
                "overview",
                "read_component",
                "select_by_criteria",
                "read_project_file"
            ],
            "{mode:?}"
        );
        assert!(request.system.contains("read_project_file"), "{mode:?}");
    }
}

#[test]
fn a_call_without_a_path_goes_back_as_an_error() {
    let user_data = UserDataFolder::new();
    let script = r#"[{ "toolCalls": [{ "name": "read_project_file", "arguments": {} }] },
                     { "text": "Fertig." }]"#;
    let (orchestrator, provider, _project) = open_with(&user_data, script, |_| {});

    run(&orchestrator, AiMode::Ask);

    let result = &tool_results(&provider.requests()[1])[0];
    assert!(result.contains("path"), "{result}");
}
