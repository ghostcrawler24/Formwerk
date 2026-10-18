//! Model Commits of the open project, at Seam B (ADR 0001).
//!
//! Each test sets the author in the configuration of its temporary repository, or leaves it
//! out on purpose. So that no test depends on the machine's Git configuration, this test
//! program hides it from libgit2 altogether (see [`hide_machine_git_configuration`]).

use std::path::Path;
use std::sync::Once;

use application_orchestrator::{ModelCommit, Orchestrator, OrchestratorError};
use git2::{ConfigLevel, ErrorCode, Repository};

mod support;
use support::{ProjectFixture, UserDataFolder};

#[test]
fn a_model_commit_of_a_new_project_is_the_first_commit_and_holds_its_records_and_gitignore() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    let commit = orchestrator
        .model_commit("Erster Stand")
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
        [".gitignore", "project.json", "storeys.json"]
    );
}

#[test]
fn a_second_model_commit_without_changes_reports_keine_aenderungen_and_keeps_the_history() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    orchestrator.model_commit("Erster Stand").unwrap();

    let error = orchestrator
        .model_commit("Zweiter Stand")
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
    orchestrator.model_commit("Erster Stand").unwrap();
    let repository = Repository::open(folder.path()).unwrap();

    folder.write("objects/wall-001/object.json", MINIMAL_WALL);
    folder.write("notizen.txt", "Fenster prüfen\n");
    orchestrator.model_commit("Wand und Notizen").unwrap();
    assert_eq!(
        committed_files(&repository),
        [
            ".gitignore",
            "notizen.txt",
            "objects/wall-001/object.json",
            "project.json",
            "storeys.json"
        ]
    );

    std::fs::remove_file(folder.path().join("notizen.txt")).unwrap();
    folder.write(
        "objects/wall-001/object.json",
        MINIMAL_WALL.replace(r#""height": 2.8"#, r#""height": 3.0"#),
    );
    orchestrator.model_commit("Wand höher").unwrap();

    assert_eq!(
        history(&repository),
        ["Wand höher\n", "Wand und Notizen\n", "Erster Stand\n"]
    );
    assert_eq!(
        committed_files(&repository),
        [
            ".gitignore",
            "objects/wall-001/object.json",
            "project.json",
            "storeys.json"
        ]
    );
    assert_eq!(
        committed_text(&repository, "objects/wall-001/object.json"),
        MINIMAL_WALL.replace(r#""height": 2.8"#, r#""height": 3.0"#)
    );
}

#[test]
fn a_model_commit_without_a_message_is_rejected_and_makes_no_commit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    for message in ["", "   ", "\n\t"] {
        let error = orchestrator
            .model_commit(message)
            .expect_err("a Model Commit needs a message");

        assert_eq!(error, OrchestratorError::EmptyCommitMessage);
        assert_eq!(
            error.to_string(),
            "Ein Model Commit braucht eine Nachricht."
        );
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
        .model_commit("Kaputter Stand")
        .expect_err("a project with a Validation Error cannot be committed");

    assert_eq!(error, OrchestratorError::CommitBlocked { error_count: 1 });
    assert_eq!(
        error.to_string(),
        "Kein Model Commit möglich: Das Projekt hat 1 Fehler."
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
        orchestrator.model_commit("Kaputter Stand"),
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
        .model_commit("Stand mit Warnungen")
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
            .model_commit("Erster Stand")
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
fn a_model_commit_needs_an_open_project() {
    let user_data = UserDataFolder::new();

    assert_eq!(
        orchestrator(&user_data).model_commit("Erster Stand"),
        Err(OrchestratorError::NoOpenProject)
    );
}

#[test]
fn the_message_of_a_model_commit_is_trimmed() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());

    orchestrator.model_commit("  Erster Stand \n").unwrap();

    assert_eq!(
        history(&Repository::open(folder.path()).unwrap()),
        ["Erster Stand\n"]
    );
}

#[test]
fn derived_outputs_in_cache_are_neither_committed_nor_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    folder.write(".cache/derived/wall-001.json", "{}\n");

    orchestrator.model_commit("Erster Stand").unwrap();
    let repository = Repository::open(folder.path()).unwrap();
    assert_eq!(
        committed_files(&repository),
        [".gitignore", "project.json", "storeys.json"]
    );

    folder.write(".cache/derived/wall-001.json", "{ \"neu\": true }\n");
    folder.write(".cache/meshes/wall-001.json", "{}\n");
    assert_eq!(
        orchestrator.model_commit("Nur Abgeleitetes"),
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

/// Makes libgit2 find no system, XDG, global or ProgramData configuration (and no global
/// ignore file) for the rest of this test program, so only the configuration of each
/// temporary repository counts. libgit2 honours `GIT_CONFIG_GLOBAL` and
/// `GIT_CONFIG_NOSYSTEM` only for repositories opened from the environment, which
/// `GitVersionControl` does not do, and changing `HOME` would affect the whole process as
/// well; the search paths of libgit2 are the switch that fits.
fn hide_machine_git_configuration() {
    static HIDDEN: Once = Once::new();
    HIDDEN.call_once(|| {
        for level in [
            ConfigLevel::ProgramData,
            ConfigLevel::System,
            ConfigLevel::XDG,
            ConfigLevel::Global,
        ] {
            // SAFETY: Changing the search paths is not synchronized with other libgit2 calls
            // in the process. Each test of this program calls this function before its first
            // Git operation, and `Once` holds back every other caller until the paths are
            // set, so no thread uses libgit2 meanwhile. Other test programs run in processes
            // of their own and keep the machine's configuration.
            unsafe { git2::opts::set_search_path(level, "") }
                .expect("the search path of a configuration level should be settable");
        }
    });
}

/// Names [`AUTHOR_NAME`] and [`AUTHOR_EMAIL`] as the author in the configuration of the
/// project's repository.
fn set_test_author(project_folder: &Path) {
    set_author(project_folder, Some(AUTHOR_NAME), Some(AUTHOR_EMAIL));
}

const AUTHOR_NAME: &str = "Erika Mustermann";
const AUTHOR_EMAIL: &str = "erika@example.invalid";

/// Sets `user.name` and `user.email` in the configuration of the project's repository; a
/// `None` leaves the setting out.
fn set_author(project_folder: &Path, name: Option<&str>, email: Option<&str>) {
    let mut config = Repository::open(project_folder)
        .unwrap()
        .config()
        .unwrap()
        .open_level(ConfigLevel::Local)
        .unwrap();
    for (setting, value) in [("user.name", name), ("user.email", email)] {
        if let Some(value) = value {
            config.set_str(setting, value).unwrap();
        }
    }
}

/// Messages of all commits reachable from HEAD, the newest first; empty while the branch of
/// HEAD has no commit. (`Repository::is_empty` would compare HEAD with `init.defaultBranch`
/// of the hidden configuration and miss `main`.)
fn history(repository: &Repository) -> Vec<String> {
    let head = match repository.head() {
        Ok(head) => head.peel_to_commit().unwrap(),
        Err(error) if error.code() == ErrorCode::UnbornBranch => return Vec::new(),
        Err(error) => panic!("HEAD should be readable: {error}"),
    };
    let mut walk = repository.revwalk().unwrap();
    walk.push(head.id()).unwrap();
    walk.map(|id| {
        repository
            .find_commit(id.unwrap())
            .unwrap()
            .message()
            .unwrap()
            .to_string()
    })
    .collect()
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
