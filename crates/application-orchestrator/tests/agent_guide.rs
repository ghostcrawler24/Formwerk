//! Agent-Doku (#288) at Seam B (ADR 0001): `AGENTS.md` and `schema/` in the project folder
//! for agents outside Formwerk, made from the source of `describe_type`.
//!
//! The golden file `fixtures/agent-guide/AGENTS.md` holds the text of a new project's
//! `AGENTS.md`. After a change of what it says, raise `AGENT_GUIDE_VERSION` and write it
//! anew (in the root folder of the repository) and check it in:
//!
//! `FORMWERK_UPDATE_AGENT_GUIDE=1 cargo test -p application-orchestrator --test agent_guide`

use std::fs;
use std::path::Path;

use application_orchestrator::{AGENT_GUIDE_VERSION, DiagnosticSeverity};
use git2::Repository;

mod support;
use support::{
    ProjectFixture, UserDataFolder, fixture_project, folder_contents,
    hide_machine_git_configuration, orchestrator, set_test_author,
};

/// The environment variable that writes the golden file anew instead of checking it.
const UPDATE_GUIDE: &str = "FORMWERK_UPDATE_AGENT_GUIDE";

fn golden_path() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/agent-guide/AGENTS.md")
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

fn read(folder: &Path, path: &str) -> String {
    fs::read_to_string(folder.join(path)).unwrap()
}

#[test]
fn a_new_project_has_the_guide_and_a_schema_per_kind_and_a_second_opening_changes_nothing() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.create_project(folder.path()).unwrap();

    assert!(read(folder.path(), "AGENTS.md").contains("Erzeugt von Formwerk"));
    let schemas = schema_files(folder.path());
    assert!(schemas.contains(&"project.schema.json".to_string()));
    assert!(schemas.contains(&"object.wall.schema.json".to_string()));
    assert!(
        schemas.iter().all(|name| name.ends_with(".schema.json")),
        "{schemas:?}"
    );
    for name in &schemas {
        let text = read(folder.path(), &format!("schema/{name}"));
        serde_json::from_str::<serde_json::Value>(&text)
            .unwrap_or_else(|error| panic!("{name} is no JSON: {error}"));
    }
    // Seam A: the files bring no diagnostic.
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

#[test]
fn a_project_without_a_guide_gets_it_when_it_opens() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    assert!(read(project.path(), "AGENTS.md").contains("Erzeugt von Formwerk"));
    assert!(schema_files(project.path()).contains(&"object.wall.schema.json".to_string()));
    assert_eq!(state.diagnostics, []);
}

#[test]
fn a_smaller_version_is_replaced_and_a_schema_that_is_no_longer_made_is_removed() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    project.write("AGENTS.md", b"<!-- Version der Agent-Doku: 0 -->\nalt\n");
    project.write("schema/object.old.schema.json", b"{}");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    let guide = read(project.path(), "AGENTS.md");
    assert!(guide.contains(&format!("Version der Agent-Doku: {AGENT_GUIDE_VERSION} ")));
    assert!(!guide.contains("alt\n"));
    assert!(!schema_files(project.path()).contains(&"object.old.schema.json".to_string()));
    assert_eq!(state.diagnostics, []);
}

#[test]
fn the_same_or_a_larger_version_stays_untouched() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    let larger = format!(
        "<!-- Version der Agent-Doku: {} -->\nneuer\n",
        AGENT_GUIDE_VERSION + 1
    );
    project.write("AGENTS.md", larger.clone().into_bytes());
    project.write("schema/object.future.schema.json", b"{}");
    let mut orchestrator = orchestrator(&user_data);

    orchestrator.open_project(project.path()).unwrap();

    assert_eq!(read(project.path(), "AGENTS.md"), larger);
    assert_eq!(schema_files(project.path()), ["object.future.schema.json"]);
}

#[test]
fn a_guide_that_cannot_be_written_is_a_warning_and_the_project_opens() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let project = fixture_project("ai-tasks/project");
    // A file where the folder `schema/` belongs.
    project.write("schema", b"keine Ordner");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator.open_project(project.path()).unwrap();

    let [warning] = state.diagnostics.as_slice() else {
        panic!("one diagnostic expected: {:?}", state.diagnostics);
    };
    assert_eq!(warning.severity, DiagnosticSeverity::Warning);
    assert_eq!(warning.record_path.as_deref(), Some("AGENTS.md"));
    assert!(warning.message.contains("schema"), "{}", warning.message);
}

#[test]
fn the_schema_of_the_wall_has_each_field_where_the_record_has_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let schema: serde_json::Value =
        serde_json::from_str(&read(folder.path(), "schema/object.wall.schema.json")).unwrap();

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

#[test]
fn the_guide_equals_the_golden_file() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let guide = read(folder.path(), "AGENTS.md");

    if std::env::var_os(UPDATE_GUIDE).is_some() {
        fs::create_dir_all(golden_path().parent().unwrap()).unwrap();
        fs::write(golden_path(), &guide).unwrap();
    }

    assert_eq!(
        guide,
        fs::read_to_string(golden_path()).expect("the golden file should exist"),
        "AGENTS.md changed: raise AGENT_GUIDE_VERSION and write the golden file anew with \
         {UPDATE_GUIDE}=1"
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
