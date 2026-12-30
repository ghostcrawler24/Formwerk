//! Agent-Doku (#288, #403) at Seam B (ADR 0001): `AGENTS.md` and the JSON Schemas of
//! `schema/` for agents, made from the source of `describe_type`. Formwerk writes them into
//! no project folder (ADR 0017); the AI reads them from the program with
//! `read_project_file`, and opening a project removes the ones an earlier Formwerk wrote.
//!
//! The golden file `fixtures/agent-guide/AGENTS.md` holds the text of `AGENTS.md`. After a
//! change of what it says, raise `AGENT_GUIDE_VERSION` and write it anew (in the root folder
//! of the repository) and check it in:
//!
//! `FORMWERK_UPDATE_AGENT_GUIDE=1 cargo test -p application-orchestrator --test agent_guide`

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, ScriptedProvider};
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{AGENT_GUIDE_VERSION, DiagnosticSeverity};
use git2::Repository;

mod support;
use support::{
    ProjectFixture, RemovalLock, UserDataFolder, fixture_project, folder_contents,
    hide_machine_git_configuration, orchestrator, set_test_author,
};

/// The environment variable that writes the golden file anew instead of checking it.
const UPDATE_GUIDE: &str = "FORMWERK_UPDATE_AGENT_GUIDE";

fn golden_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/agent-guide/AGENTS.md")
}

/// The text Formwerk makes for `path` (`AGENTS.md` or `schema/<name>`), as the AI reads it
/// with `read_project_file` in a new project.
fn generated(path: &str) -> String {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let script = format!(
        r#"[{{ "toolCalls": [{{ "name": "read_project_file", "arguments": {{ "path": {path:?} }} }}] }}, {{ "text": "Gelesen." }}]"#
    );
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Lies die Datei.".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };

    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    match provider.requests()[1].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].content.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// The files below `schema/` of the project, by name.
fn schema_files(folder: &Path) -> Vec<String> {
    folder_contents(folder)
        .into_iter()
        .filter_map(|(path, _)| path.strip_prefix("schema/").map(str::to_string))
        .collect()
}

/// The paths with a status in the repository of `folder`, untracked ones included.
fn changed_paths(folder: &Path) -> Vec<String> {
    let repository = Repository::open(folder).unwrap();
    let mut options = git2::StatusOptions::new();
    options.include_untracked(true).recurse_untracked_dirs(true);
    repository
        .statuses(Some(&mut options))
        .unwrap()
        .iter()
        .map(|entry| entry.path().unwrap().to_string())
        .collect()
}

#[test]
fn a_new_project_has_neither_the_guide_nor_the_schemas_and_a_second_opening_changes_nothing() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.create_project(folder.path()).unwrap();

    assert!(!folder.path().join("AGENTS.md").exists());
    assert!(!folder.path().join("schema").exists());
    assert_eq!(state.diagnostics, []);

    set_test_author(folder.path());
    orchestrator.model_commit("Erster Stand", "").unwrap();
    let before = folder_contents(folder.path());
    orchestrator.close_project();

    let reopened = orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(reopened.diagnostics, []);
    assert_eq!(folder_contents(folder.path()), before);
    assert_eq!(changed_paths(folder.path()), Vec::<String>::new());
}

/// An earlier Formwerk wrote `AGENTS.md` and `schema/`, also schemas under names it no
/// longer makes; opening removes them, files of others stay.
#[test]
fn opening_removes_the_guide_and_the_schemas_formwerk_wrote_and_keeps_other_files() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    let guide = fs::read_to_string(golden_path()).unwrap();
    project.write(
        "AGENTS.md",
        guide.replace(&format!(": {AGENT_GUIDE_VERSION} -->"), ": 1 -->"),
    );
    project.write(
        "schema/object.wall.schema.json",
        generated("schema/object.wall.schema.json"),
    );
    project.write(
        "schema/object.old.schema.json",
        "{\n  \"title\": \"Formwerk: object.json der Bauteilart old\"\n}\n",
    );
    project.write("schema/mine.schema.json", "{ \"title\": \"Meine Wand\" }\n");
    project.write("schema/notizen.txt", "Formwerk: object.json\n");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert!(!project.path().join("AGENTS.md").exists());
    assert_eq!(
        schema_files(project.path()),
        ["mine.schema.json", "notizen.txt"]
    );
    assert_eq!(state.diagnostics, []);
}

#[test]
fn a_schema_folder_with_only_formwerks_schemas_goes_with_them() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    project.write(
        "schema/project.schema.json",
        generated("schema/project.schema.json"),
    );
    let mut orchestrator = orchestrator(&user_data);

    orchestrator.open_project(project.path()).unwrap();

    assert!(!project.path().join("schema").exists());
}

#[test]
fn a_guide_formwerk_did_not_write_stays() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    let own = "# Mein Projekt\n\n<!-- Version der Agent-Doku: 1 -->\nVon Hand geschrieben.\n";
    project.write("AGENTS.md", own);
    let mut orchestrator = orchestrator(&user_data);

    orchestrator.open_project(project.path()).unwrap();

    assert_eq!(
        fs::read_to_string(project.path().join("AGENTS.md")).unwrap(),
        own
    );
}

#[test]
fn a_schema_that_cannot_be_removed_is_a_warning_and_the_project_opens() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    project.write(
        "schema/project.schema.json",
        generated("schema/project.schema.json"),
    );
    let lock = RemovalLock::new(&project.path().join("schema/project.schema.json"));
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(project.path()).unwrap();
    drop(lock);

    let [warning] = state.diagnostics.as_slice() else {
        panic!("one diagnostic expected: {:?}", state.diagnostics);
    };
    assert_eq!(warning.severity, DiagnosticSeverity::Warning);
    assert_eq!(warning.record_path.as_deref(), Some("AGENTS.md"));
    assert!(
        warning.message.contains("project.schema.json"),
        "{}",
        warning.message
    );
    assert_eq!(schema_files(project.path()), ["project.schema.json"]);
}

#[test]
fn the_schema_of_the_wall_has_each_field_where_the_record_has_it() {
    let schema: serde_json::Value =
        serde_json::from_str(&generated("schema/object.wall.schema.json")).unwrap();

    let properties = &schema["properties"];
    let parameters = &properties["parameters"]["properties"];
    assert_eq!(properties["layerRef"]["type"], "string", "{schema:#}");
    assert_eq!(
        properties["references"]["properties"]["topStorey"]["type"], "string",
        "{schema:#}"
    );
    assert_eq!(
        properties["placement"]["properties"]["arcAngle"]["type"], "number",
        "{schema:#}"
    );
    assert_eq!(parameters["height"]["type"], "number", "{schema:#}");
    assert_eq!(
        parameters["sideSurfaces"]["properties"]["left"]["type"], "string",
        "{schema:#}"
    );
    assert_eq!(properties["description"]["maxLength"], 500, "{schema:#}");
    // The choices of the dialog that are no field of the record are in no place of it.
    for key in [
        "layerRef",
        "topStorey",
        "arcAngle",
        "structure",
        "separateSides",
    ] {
        assert!(
            parameters.get(key).is_none(),
            "parameters.{key}: {schema:#}"
        );
    }
    for key in ["structure", "separateSides"] {
        assert!(properties.get(key).is_none(), "{key}: {schema:#}");
    }
}

/// The two forms of an ID (#462, ADR 0019): the guide explains them as `describe_type`
/// does, and the schema of every object names `branchId`.
#[test]
fn the_guide_explains_both_forms_of_an_id_and_the_schema_names_branch_id() {
    let guide = generated("AGENTS.md");
    let schema: serde_json::Value =
        serde_json::from_str(&generated("schema/object.wall.schema.json")).unwrap();

    let (_, ids) = guide
        .split_once(
            "
## IDs
",
        )
        .expect("a section IDs");
    let ids = ids
        .split(
            "
## ",
        )
        .next()
        .unwrap();
    for text in [
        "Main ID",
        "Branch ID",
        "Branch Code",
        "`branchId`",
        "`mainIds`",
    ] {
        assert!(ids.contains(text), "{text}: {ids}");
    }
    let properties = &schema["properties"];
    assert_eq!(properties["branchId"]["type"], "string", "{schema:#}");
    assert!(
        properties["id"]["description"]
            .as_str()
            .unwrap()
            .contains("wall~DV-7f3k9q"),
        "{schema:#}"
    );
}

/// The sides of the slab with a Surface of their own (#480): the guide says what `top`,
/// `bottom` and `edge` are, and the schema has each where the record has it.
#[test]
fn the_guide_and_the_schema_of_the_slab_name_the_sides_top_bottom_and_edge() {
    let guide = generated("AGENTS.md");
    let schema: serde_json::Value =
        serde_json::from_str(&generated("schema/object.slab.schema.json")).unwrap();

    let (_, slab) = guide
        .split_once("## Bauteilart `slab`")
        .expect("a section of the slab");
    let slab = slab.split("\n## ").next().unwrap();
    for text in [
        "der Oberseite (top)",
        "der Unterseite (bottom)",
        "allen Kanten zusammen (edge",
        "`sideSurfaces.top`",
        "`sideSurfaces.bottom`",
        "`sideSurfaces.edge`",
    ] {
        assert!(slab.contains(text), "{text}: {slab}");
    }
    let parameters = &schema["properties"]["parameters"]["properties"];
    for side in ["top", "bottom", "edge"] {
        assert_eq!(
            parameters["sideSurfaces"]["properties"][side]["type"], "string",
            "{schema:#}"
        );
    }
    assert_eq!(parameters["surface"]["type"], "string", "{schema:#}");
    assert_eq!(parameters["cutContourPen"]["type"], "integer", "{schema:#}");
}

/// The guide against ADR 0017 (#554): it is no file of the project, the AI reads it from the
/// program and changes no file itself.
#[test]
fn the_guide_says_that_it_comes_from_the_program_and_that_the_ai_writes_no_file() {
    let guide = generated("AGENTS.md");

    let introduction = guide.split("\n## IDs\n").next().unwrap();
    for text in [
        "Diese Beschreibung liegt nicht darin",
        "`read_project_file`",
        "Du änderst keine Datei selbst",
    ] {
        assert!(introduction.contains(text), "{text}: {introduction}");
    }
    for text in [
        "Dieser Ordner ist",
        "Formwerk schreibt beides neu",
        "Du änderst die Dateien direkt",
    ] {
        assert!(!guide.contains(text), "{text}");
    }
}

/// The Provenance Log has a file per order and per merge; its old single file (#554) is in no
/// part of the guide, the glossary included.
#[test]
fn the_guide_names_the_folders_of_the_provenance_and_not_the_old_file() {
    let guide = generated("AGENTS.md");

    assert!(guide.contains("- `provenance/ai/`: "));
    assert!(guide.contains("- `provenance/merge/`: "));
    let old: Vec<&str> = guide
        .lines()
        .filter(|line| line.contains("provenance.jsonl"))
        .collect();
    assert_eq!(old, Vec::<&str>::new());
}

/// Freiform and Objekt are two kinds (#554, ADR 0020), each with a section and a schema of its
/// own; the section „IDs“ says that an old Freiform got another ID (#553).
#[test]
fn the_guide_describes_freeform_and_object_apart() {
    let guide = generated("AGENTS.md");
    let section = |heading: &str| {
        let (_, text) = guide
            .split_once(&format!("\n## {heading}\n"))
            .unwrap_or_else(|| panic!("no section {heading}"));
        text.split("\n## ").next().unwrap()
    };

    let freeform = section("Bauteilart `freeform` (Freiform)");
    assert!(freeform.contains("parameters.size"), "{freeform}");
    assert!(!freeform.contains("assetRef"), "{freeform}");
    let object = section("Bauteilart `genericObject`");
    assert!(object.contains("parameters.assetRef"), "{object}");
    assert!(!object.contains("Freeform"), "{object}");
    let ids = section("IDs");
    assert!(ids.contains("`generic-001`"), "{ids}");
    assert!(ids.contains("`freeform-001`"), "{ids}");
    for kind in ["freeform", "genericObject"] {
        let schema: serde_json::Value =
            serde_json::from_str(&generated(&format!("schema/object.{kind}.schema.json"))).unwrap();
        assert_eq!(schema["properties"]["type"]["const"], kind);
    }
}

#[test]
fn the_guide_equals_the_golden_file() {
    let guide = generated("AGENTS.md");

    if std::env::var_os(UPDATE_GUIDE).is_some() {
        fs::create_dir_all(golden_path().parent().unwrap()).unwrap();
        fs::write(golden_path(), &guide).unwrap();
    }

    let golden = fs::read_to_string(golden_path()).expect("the golden file should exist");
    // Only the first difference: both files in one message cut off the log of the CI.
    let line = (guide.lines().zip(golden.lines()))
        .position(|(made, held)| made != held)
        .unwrap_or_else(|| guide.lines().count().min(golden.lines().count()));
    assert!(
        guide == golden,
        "AGENTS.md changed in line {}: {:?} instead of {:?}. Raise AGENT_GUIDE_VERSION and write \
         the golden file anew with {UPDATE_GUIDE}=1",
        line + 1,
        guide.lines().nth(line),
        golden.lines().nth(line)
    );
}

#[test]
fn the_version_of_the_golden_file_is_the_version_in_the_code() {
    let golden = fs::read_to_string(golden_path()).expect("the golden file should exist");

    assert!(
        golden.contains(&format!(
            "<!-- Version der Agent-Doku: {AGENT_GUIDE_VERSION} -->"
        )),
        "the golden file names another version than AGENT_GUIDE_VERSION ({AGENT_GUIDE_VERSION}): \
         raise it together with the content"
    );
}

/// The new shapes of windows and doors (#445) raised the version to 6 (the glossary of the
/// review of 23.11.2026 to 7, the two forms of an ID of #462 to 8); the guide the AI reads
/// names it and the new terms, and stays the same when the project is opened a second time
/// without a new version.
#[test]
fn the_guide_of_version_6_names_the_new_shapes_and_a_second_opening_does_not_change_it() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator.model_commit("Erster Stand", "").unwrap();
    let read = r#"{ "toolCalls": [{ "name": "read_project_file", "arguments": { "path": "AGENTS.md" } }] }, { "text": "Gelesen." }"#;
    let provider = Arc::new(ScriptedProvider::from_json(&format!("[{read}, {read}]")).unwrap());
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Lies die Agent-Doku.".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };
    let read_guide = |request: usize| match provider.requests()[request].messages.last() {
        Some(AiMessage::ToolResults { results }) => results[0].content.clone(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    };

    let first = run_ai_order(&orchestrator, &order, &AiCancel::new());
    {
        let mut orchestrator = orchestrator.lock().unwrap();
        orchestrator.close_project();
        orchestrator.open_project(folder.path()).unwrap();
    }
    let second = run_ai_order(&orchestrator, &order, &AiCancel::new());

    assert_eq!(first.status, AiOrderStatus::Answered, "{:?}", first.lines);
    assert_eq!(second.status, AiOrderStatus::Answered, "{:?}", second.lines);
    let guide = read_guide(1);
    assert!(
        guide.contains(&format!(
            "<!-- Version der Agent-Doku: {AGENT_GUIDE_VERSION} -->"
        )),
        "{:?}",
        guide.lines().take(3).collect::<Vec<_>>()
    );
    for term in [
        "**Corner Window (Eckfenster)**",
        "**Arch (Stichbogen, Rundbogen)**",
        "**Sliding Door (Schiebetür)**",
        "**Wall Pocket (Wandtasche)**",
        "**Panelled Leaf (Kassettentürblatt)**",
    ] {
        assert!(guide.contains(term), "{term}");
    }
    assert_eq!(read_guide(3), guide, "the second opening changed the guide");
}
