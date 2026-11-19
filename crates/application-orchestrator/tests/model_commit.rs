//! Model Commits of the open project, at Seam B (ADR 0001).
//!
//! Each test sets the author in the configuration of its temporary repository, or leaves it
//! out on purpose. So that no test depends on the machine's Git configuration, this test
//! program hides it from libgit2 altogether (see [`hide_machine_git_configuration`]).

use std::path::Path;

use application_orchestrator::{
    ChangeStatus, ModelCommit, NewWall, Orchestrator, OrchestratorError,
};
use git2::Repository;

mod support;
use support::{
    AUTHOR_EMAIL, AUTHOR_NAME, ProjectFixture, UserDataFolder, hide_machine_git_configuration,
    history, set_author, set_test_author,
};

#[test]
fn a_model_commit_of_a_new_project_is_the_first_commit_and_holds_its_records_and_gitignore() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    let commit = orchestrator
        .model_commit("Erster Stand", "")
        .expect("a new project should be committed");

    let repository = Repository::open(folder.path()).unwrap();
    assert_eq!(history(&repository), ["Erster Stand\n"]);
    let head = repository.head().unwrap();
    assert_eq!(head.name(), Some("refs/heads/main"));
    let head = head.peel_to_commit().unwrap();
    assert_eq!(
        commit,
        ModelCommit {
            commit_id: head.id().to_string()
        }
    );
    assert_eq!(
        (head.author().name(), head.author().email()),
        (Some(AUTHOR_NAME), Some(AUTHOR_EMAIL))
    );
    assert_eq!(
        committed_files(&repository),
        [
            ".gitignore",
            "AGENTS.md",
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/door-types.json",
            "cad/hatch-patterns.json",
            "cad/layers.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "cad/window-types.json",
            "id-counters.json",
            "project.json",
            "schema/object.beam.schema.json",
            "schema/object.column.schema.json",
            "schema/object.door.schema.json",
            "schema/object.genericObject.schema.json",
            "schema/object.slab.schema.json",
            "schema/object.wall.schema.json",
            "schema/object.window.schema.json",
            "schema/project.schema.json",
            "storeys.json",
        ]
    );
}

#[test]
fn a_second_model_commit_without_changes_reports_keine_aenderungen_and_keeps_the_history() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator.model_commit("Erster Stand", "").unwrap();

    let error = orchestrator
        .model_commit("Zweiter Stand", "")
        .expect_err("nothing changed since the first commit");

    assert_eq!(error, OrchestratorError::NoChanges);
    assert_eq!(error.to_string(), "Keine Änderungen");
    assert_eq!(
        history(&Repository::open(folder.path()).unwrap()),
        ["Erster Stand\n"]
    );
}

#[test]
fn later_model_commits_record_new_changed_and_deleted_files_on_top_of_the_last_one() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator.model_commit("Erster Stand", "").unwrap();
    let repository = Repository::open(folder.path()).unwrap();

    folder.write("objects/wall-001/object.json", MINIMAL_WALL);
    folder.write("notizen.txt", "Fenster prüfen\n");
    orchestrator.model_commit("Wand und Notizen", "").unwrap();
    assert_eq!(
        committed_files(&repository),
        [
            ".gitignore",
            "AGENTS.md",
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/door-types.json",
            "cad/hatch-patterns.json",
            "cad/layers.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "cad/window-types.json",
            "id-counters.json",
            "notizen.txt",
            "objects/wall-001/object.json",
            "project.json",
            "schema/object.beam.schema.json",
            "schema/object.column.schema.json",
            "schema/object.door.schema.json",
            "schema/object.genericObject.schema.json",
            "schema/object.slab.schema.json",
            "schema/object.wall.schema.json",
            "schema/object.window.schema.json",
            "schema/project.schema.json",
            "storeys.json"
        ]
    );

    std::fs::remove_file(folder.path().join("notizen.txt")).unwrap();
    folder.write(
        "objects/wall-001/object.json",
        MINIMAL_WALL.replace(r#""height": 2.8"#, r#""height": 3.0"#),
    );
    orchestrator.model_commit("Wand höher", "").unwrap();

    assert_eq!(
        history(&repository),
        ["Wand höher\n", "Wand und Notizen\n", "Erster Stand\n"]
    );
    assert_eq!(
        committed_files(&repository),
        [
            ".gitignore",
            "AGENTS.md",
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/door-types.json",
            "cad/hatch-patterns.json",
            "cad/layers.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "cad/window-types.json",
            "id-counters.json",
            "objects/wall-001/object.json",
            "project.json",
            "schema/object.beam.schema.json",
            "schema/object.column.schema.json",
            "schema/object.door.schema.json",
            "schema/object.genericObject.schema.json",
            "schema/object.slab.schema.json",
            "schema/object.wall.schema.json",
            "schema/object.window.schema.json",
            "schema/project.schema.json",
            "storeys.json"
        ]
    );
    assert_eq!(
        committed_text(&repository, "objects/wall-001/object.json"),
        MINIMAL_WALL.replace(r#""height": 2.8"#, r#""height": 3.0"#)
    );
}

#[test]
fn a_model_commit_without_a_title_is_rejected_and_makes_no_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    for message in ["", "   ", "\n\t"] {
        let error = orchestrator
            .model_commit(message, "")
            .expect_err("a Model Commit needs a title");

        assert_eq!(error, OrchestratorError::EmptyCommitMessage);
        assert_eq!(error.to_string(), "Ein Model Commit braucht einen Titel.");
    }
    assert_no_commit(folder.path());
}

#[test]
fn a_project_with_a_validation_error_blocks_the_model_commit() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    fixture.write("objects/wall-001/object.json", WALL_WITHOUT_HEIGHT);
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());

    let error = orchestrator
        .model_commit("Kaputter Stand", "")
        .expect_err("a project with a Validation Error cannot be committed");

    assert_eq!(error, OrchestratorError::CommitBlocked { error_count: 1 });
    assert_eq!(
        error.to_string(),
        "Kein Model Commit möglich: Das Projekt hat 1 Fehler."
    );
    assert_no_commit(fixture.path());
}

#[test]
fn the_working_changes_say_why_no_model_commit_can_be_made_while_the_project_has_errors() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    assert_eq!(orchestrator.working_changes().unwrap().commit_blocked, None);

    fixture.write("objects/wall-001/object.json", WALL_WITHOUT_HEIGHT);
    orchestrator.open_project(fixture.path()).unwrap();

    assert_eq!(
        orchestrator
            .working_changes()
            .unwrap()
            .commit_blocked
            .as_deref(),
        Some("Kein Model Commit möglich: Das Projekt hat 1 Fehler.")
    );
}

#[test]
fn an_id_that_does_not_fit_its_type_blocks_the_model_commit() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    fixture.write(
        "objects/window-001/object.json",
        MINIMAL_WALL.replace("wall-001", "window-001"),
    );
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());

    assert_eq!(
        orchestrator.model_commit("Falsches Präfix", ""),
        Err(OrchestratorError::CommitBlocked { error_count: 1 })
    );
    assert_no_commit(fixture.path());
}

#[test]
fn a_validation_error_written_after_opening_still_blocks_the_model_commit() {
    // The commit records the folder as it is, so the kernel checks the folder, not the
    // state from opening.
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());
    fixture.write("objects/wall-001/object.json", WALL_WITHOUT_HEIGHT);
    fixture.write(
        "objects/wall-002/object.json",
        WALL_WITHOUT_HEIGHT.replace("wall-001", "wall-002"),
    );

    assert_eq!(
        orchestrator.model_commit("Kaputter Stand", ""),
        Err(OrchestratorError::CommitBlocked { error_count: 2 })
    );
    assert_no_commit(fixture.path());
}

#[test]
fn the_message_of_a_project_with_validation_warnings_lists_them_after_the_users_message() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    for (path, text) in [
        (
            "views/view-ground-plan/view.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/view.json"
            ),
        ),
        (
            "views/view-ground-plan/annotations/annotation-orphaned-door-note.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/annotations/annotation-orphaned-door-note.json"
            ),
        ),
        (
            "views/view-ground-plan/overrides/override-orphaned-window-graphics.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/overrides/override-orphaned-window-graphics.json"
            ),
        ),
    ] {
        fixture.write(path, text);
    }
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());

    orchestrator
        .model_commit("Stand mit Warnungen", "")
        .expect("warnings do not block a Model Commit");

    assert_eq!(
        history(&Repository::open(fixture.path()).unwrap()),
        ["Stand mit Warnungen\n\
          \n\
          Warnungen:\n\
          - annotation-orphaned-door-note: annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing\n\
          - override-orphaned-window-graphics: view override override-orphaned-window-graphics is orphaned: related 3D Object window-missing is missing\n"]
    );
}

#[test]
fn an_opening_that_does_not_fit_its_wall_is_an_error_and_blocks_the_commit() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    for path in [
        "objects/wall-001/object.json",
        "objects/wall-001/window-001.json",
    ] {
        fixture.write(
            path,
            std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../fixtures/valid-wall-hosted-opening")
                    .join(path),
            )
            .unwrap(),
        );
    }
    // The window reaches 2.5 m along the wall; the wall is 2.4 m long.
    fixture.write(
        "objects/wall-001/object.json",
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json"))
            .unwrap()
            .replace("[4.0, 0.0, 0.0]", "[2.4, 0.0, 0.0]"),
    );
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());

    let error = orchestrator
        .model_commit("Fenster zu breit", "")
        .expect_err("an opening that does not fit blocks a Model Commit (#352)");

    assert_eq!(error, OrchestratorError::CommitBlocked { error_count: 1 });
    assert_no_commit(fixture.path());
}

#[test]
fn without_an_author_in_the_git_configuration_the_error_names_the_missing_settings() {
    // (user.name, user.email, missing settings, message)
    let cases = [
        (
            None,
            None,
            vec!["user.name", "user.email"],
            "Für den Autor des Model Commits fehlen in der Git-Konfiguration user.name und user.email.",
        ),
        (
            Some(AUTHOR_NAME),
            None,
            vec!["user.email"],
            "Für den Autor des Model Commits fehlt in der Git-Konfiguration user.email.",
        ),
        (
            Some(""),
            Some(AUTHOR_EMAIL),
            vec!["user.name"],
            "Für den Autor des Model Commits fehlt in der Git-Konfiguration user.name.",
        ),
    ];
    for (name, email, missing_settings, text) in cases {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Musterhaus");
        let mut orchestrator = orchestrator(&user_data);
        orchestrator.create_project(folder.path()).unwrap();
        set_author(folder.path(), name, email);

        let error = orchestrator
            .model_commit("Erster Stand", "")
            .expect_err("a Model Commit needs an author");

        assert_eq!(
            error,
            OrchestratorError::CommitAuthorMissing {
                missing_settings: missing_settings
                    .iter()
                    .map(|setting| setting.to_string())
                    .collect()
            }
        );
        assert_eq!(error.to_string(), text);
        assert_no_commit(folder.path());
    }
}

#[test]
fn a_model_commit_keeps_rueckgaengig_and_wiederholen() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    let wall = |y: f64| NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, y],
        end: [4.0, y],
        parameters: vec![
            application_orchestrator::ParameterSetting::number("height", 2.8),
            application_orchestrator::ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    };
    orchestrator.create_wall(&wall(0.0)).unwrap();
    orchestrator.create_wall(&wall(3.0)).unwrap();
    orchestrator.undo().unwrap();

    orchestrator.model_commit("Eine Wand", "").unwrap();

    let state = orchestrator.project_state().unwrap();
    assert_eq!(
        (state.undo.as_deref(), state.redo.as_deref()),
        (Some("Wand anlegen"), Some("Wand anlegen"))
    );
    let undone = orchestrator.undo().unwrap();
    assert_eq!(undone.status, ChangeStatus::Accepted);
    assert!(!folder.path().join("objects/wall-001").exists());
}

#[test]
fn a_model_commit_needs_an_open_project() {
    let user_data = UserDataFolder::new();

    assert_eq!(
        orchestrator(&user_data).model_commit("Erster Stand", ""),
        Err(OrchestratorError::NoOpenProject)
    );
}

#[test]
fn an_unreadable_git_index_reports_that_the_working_changes_could_not_be_read() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    std::fs::write(folder.path().join(".git/index"), "kein Git-Index\n").unwrap();

    let error = orchestrator
        .model_commit("Erster Stand", "")
        .expect_err("without a readable index the Working Changes are unknown");

    let OrchestratorError::VersionControl { message } = &error else {
        panic!("expected an error of version control, got {error:?}");
    };
    let expected = format!(
        "Die Working Changes in „{}“ ließen sich nicht ermitteln: ",
        folder.path().display()
    );
    assert!(
        message.starts_with(&expected),
        "{message:?} should start with {expected:?}"
    );
    assert_no_commit(folder.path());
}

#[test]
fn the_message_of_a_model_commit_is_trimmed() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    orchestrator.model_commit("  Erster Stand \n", "").unwrap();

    assert_eq!(
        history(&Repository::open(folder.path()).unwrap()),
        ["Erster Stand\n"]
    );
}

#[test]
fn a_description_follows_the_title_after_an_empty_line() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    orchestrator
        .model_commit(
            " Erster Stand ",
            "\n  Wände gezeichnet.\nNoch ohne Türen.  \n\n",
        )
        .unwrap();

    assert_eq!(
        history(&Repository::open(folder.path()).unwrap()),
        ["Erster Stand\n\nWände gezeichnet.\nNoch ohne Türen.\n"]
    );
}

#[test]
fn a_description_comes_before_the_warnings() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    for (path, text) in [
        (
            "views/view-ground-plan/view.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/view.json"
            ),
        ),
        (
            "views/view-ground-plan/annotations/annotation-orphaned-door-note.json",
            include_str!(
                "../../../fixtures/orphaned-documentation-warning/views/view-ground-plan/annotations/annotation-orphaned-door-note.json"
            ),
        ),
    ] {
        fixture.write(path, text);
    }
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(fixture.path()).unwrap();
    set_test_author(fixture.path());

    orchestrator
        .model_commit("Stand mit Warnungen", "Die Notiz folgt später.")
        .unwrap();

    assert_eq!(
        history(&Repository::open(fixture.path()).unwrap()),
        ["Stand mit Warnungen\n\
          \n\
          Die Notiz folgt später.\n\
          \n\
          Warnungen:\n\
          - annotation-orphaned-door-note: annotation annotation-orphaned-door-note is orphaned: related 3D Object door-missing is missing\n"]
    );
}

#[test]
fn a_description_without_a_title_makes_no_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    assert_eq!(
        orchestrator.model_commit("  ", "Nur eine Beschreibung"),
        Err(OrchestratorError::EmptyCommitMessage)
    );
    assert_no_commit(folder.path());
}

#[test]
fn derived_outputs_in_cache_are_neither_committed_nor_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    folder.write(".cache/derived/wall-001.json", "{}\n");

    orchestrator.model_commit("Erster Stand", "").unwrap();
    let repository = Repository::open(folder.path()).unwrap();
    assert_eq!(
        committed_files(&repository),
        [
            ".gitignore",
            "AGENTS.md",
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/door-types.json",
            "cad/hatch-patterns.json",
            "cad/layers.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "cad/window-types.json",
            "id-counters.json",
            "project.json",
            "schema/object.beam.schema.json",
            "schema/object.column.schema.json",
            "schema/object.door.schema.json",
            "schema/object.genericObject.schema.json",
            "schema/object.slab.schema.json",
            "schema/object.wall.schema.json",
            "schema/object.window.schema.json",
            "schema/project.schema.json",
            "storeys.json",
        ]
    );

    folder.write(".cache/derived/wall-001.json", "{ \"neu\": true }\n");
    folder.write(".cache/meshes/wall-001.json", "{}\n");
    assert_eq!(
        orchestrator.model_commit("Nur Abgeleitetes", ""),
        Err(OrchestratorError::NoChanges)
    );
    assert_eq!(history(&repository), ["Erster Stand\n"]);
}

/// The wall `wall-001` of the minimal valid project, on the Storey every new project has.
const MINIMAL_WALL: &str =
    include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");

/// `wall-001` edited by hand: it lost its height, a Validation Error.
const WALL_WITHOUT_HEIGHT: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "layerRef": "layer-001",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
  "parameters": { "thickness": 0.24 }
}
"#;

/// An orchestrator over real Git that sees no Git configuration of the machine. Every test
/// gets its orchestrator here before it touches Git in any other way.
fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator(user_data)
}

/// The project's repository has no commit.
fn assert_no_commit(project_folder: &Path) {
    assert_eq!(
        history(&Repository::open(project_folder).unwrap()),
        Vec::<String>::new(),
        "no commit should be made"
    );
}

/// Paths of all files in the commit at HEAD, joined with `/`, sorted.
fn committed_files(repository: &Repository) -> Vec<String> {
    let tree = repository.head().unwrap().peel_to_tree().unwrap();
    let mut files = Vec::new();
    tree.walk(git2::TreeWalkMode::PreOrder, |folder, entry| {
        if entry.kind() == Some(git2::ObjectType::Blob) {
            files.push(format!("{folder}{}", entry.name().unwrap()));
        }
        git2::TreeWalkResult::Ok
    })
    .unwrap();
    files.sort();
    files
}

/// Text of the file at `path` in the commit at HEAD.
fn committed_text(repository: &Repository, path: &str) -> String {
    let entry = repository
        .head()
        .unwrap()
        .peel_to_tree()
        .unwrap()
        .get_path(Path::new(path))
        .unwrap();
    let blob = repository.find_blob(entry.id()).unwrap();
    String::from_utf8(blob.content().to_vec()).unwrap()
}
