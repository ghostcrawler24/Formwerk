//! Creating, opening and closing a project and its project state, at Seam B (ADR 0001).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use application_orchestrator::{
    DiagnosticSeverity, ErrorMessage, Orchestrator, OrchestratorError, ProjectDiagnostic,
    ProjectStorey,
};

mod support;
use project_kernel::{IdScheme, load_project, validate_project};
use support::{
    M2_WALL, ProjectFixture, RemovalLock, UserDataFolder, orchestrator, project_from_m2, wall_from,
};

#[test]
fn creating_a_project_writes_its_records_sets_up_a_repository_on_main_and_remembers_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .create_project(folder.path())
        .expect("project should be created in an empty folder");

    assert_eq!(state.name, "Musterhaus");
    assert_eq!(state.storeys, [ground_storey()]);
    assert_eq!(state.diagnostics, []);
    assert!(folder.path().join("project.json").is_file());
    assert!(folder.path().join("storeys.json").is_file());
    assert_new_repository(folder.path());

    let recent_projects = support::orchestrator(&user_data).recent_projects();
    assert_eq!(
        recent_projects
            .iter()
            .map(|entry| (entry.folder.as_path(), entry.name.as_str()))
            .collect::<Vec<_>>(),
        [(folder.path(), "Musterhaus")]
    );
}

#[test]
fn a_folder_without_project_json_or_storeys_json_is_no_formwerk_project_and_stays_unchanged() {
    let cases: [(&[&str], &[&str]); 3] = [
        (&["storeys.json"], &["project.json"]),
        (&["project.json"], &["storeys.json"]),
        (&[], &["project.json", "storeys.json"]),
    ];
    for (present, missing) in cases {
        let user_data = UserDataFolder::new();
        let folder = ProjectFixture::empty_folder("Notizen");
        folder.write("notizen.txt", "Keine Projektdaten\n");
        for record in present {
            folder.write(record, minimal_record(record));
        }
        let contents_before = support::folder_contents(folder.path());
        let mut orchestrator = orchestrator(&user_data);

        let error = orchestrator
            .open_project(folder.path())
            .expect_err("a folder without required records is no project");

        assert_eq!(
            error,
            OrchestratorError::NotAFormwerkProject {
                folder: folder.path().to_path_buf(),
                missing_records: missing.iter().map(|record| record.to_string()).collect(),
            }
        );
        assert_eq!(support::folder_contents(folder.path()), contents_before);
        assert!(
            !folder.path().join(".git").exists(),
            "no repository may appear"
        );
        assert_eq!(
            orchestrator.project_state(),
            Err(OrchestratorError::NoOpenProject)
        );
        assert_eq!(orchestrator.recent_projects(), []);
    }
}

#[test]
fn the_message_for_a_folder_that_is_no_formwerk_project_names_the_missing_records() {
    let folder = Path::new("C:/Notizen").to_path_buf();
    let message = |missing: &[&str]| {
        OrchestratorError::NotAFormwerkProject {
            folder: folder.clone(),
            missing_records: missing.iter().map(|record| record.to_string()).collect(),
        }
        .to_string()
    };

    assert_eq!(
        message(&["project.json"]),
        "„C:/Notizen“ ist kein Formwerk-Projekt: project.json fehlt."
    );
    assert_eq!(
        message(&["project.json", "storeys.json"]),
        "„C:/Notizen“ ist kein Formwerk-Projekt: project.json und storeys.json fehlen."
    );
}

#[test]
fn an_error_crosses_to_the_ui_as_its_message() {
    let error = OrchestratorError::FolderNotEmpty {
        folder: PathBuf::from("C:/Notizen"),
    };

    let json =
        serde_json::to_value(ErrorMessage::from(error)).expect("an error message should serialize");

    assert_eq!(
        json,
        serde_json::json!({
            "message": "Der Ordner „C:/Notizen“ ist nicht leer. Ein neues Projekt braucht einen leeren Ordner."
        })
    );
}

#[test]
fn opening_a_valid_project_without_repository_sets_one_up_and_remembers_the_project() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::empty_project();
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .open_project(fixture.path())
        .expect("a valid project should open");

    assert_eq!(state.name, "Minimal Valid Project");
    assert_eq!(state.diagnostics, []);
    assert_new_repository(fixture.path());
    assert_eq!(
        recent_folders(&orchestrator),
        [fixture.path().to_path_buf()]
    );
}

#[test]
fn opening_a_project_from_m2_completes_cad_attributes_and_layers_as_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Altbau");
    folder.write("project.json", minimal_record("project.json"));
    folder.write("storeys.json", minimal_record("storeys.json"));
    // A wall as M2 wrote it, without cad/ and without layerRef.
    folder.write(
        "objects/wall-001/object.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
  "parameters": { "height": 2.8, "thickness": 0.24, "referenceSide": "center" }
}
"#,
    );
    let repository = git2::Repository::init(folder.path()).unwrap();
    commit_everything(&repository);
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .open_project(folder.path())
        .expect("a project from M2 should open");

    assert_eq!(state.diagnostics, []);
    assert_eq!(state.undo, None, "the completion is no Undo Step");
    let wall = fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap();
    assert!(wall.contains("\"layerRef\": \"layer-001\""), "{wall}");
    let mut changed = repository
        .statuses(Some(
            git2::StatusOptions::new()
                .include_untracked(true)
                .recurse_untracked_dirs(true),
        ))
        .unwrap()
        .iter()
        .map(|entry| entry.path().unwrap().to_string())
        .collect::<Vec<_>>();
    changed.sort();
    assert_eq!(
        changed,
        [
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/hatch-patterns.json",
            "cad/layers.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "id-counters.json",
            "objects/wall-001/object.json",
        ],
        "the completion shows as Working Changes"
    );
}

#[test]
fn opening_a_project_from_m3_writes_the_layer_kinds_in_place_of_core_as_working_changes() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    // The Assemblies as M3 wrote them, with `core` instead of `kind`.
    let path = project.path().join("cad/assemblies.json");
    let m3 = fs::read_to_string(&path)
        .unwrap()
        .replace(r#""kind": "core""#, r#""core": true"#)
        .replace(r#""kind": "finish""#, r#""core": false"#);
    fs::write(&path, m3).unwrap();
    let repository = git2::Repository::init(project.path()).unwrap();
    commit_everything(&repository);
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .open_project(project.path())
        .expect("a project from M3 should open");

    assert_eq!(state.diagnostics, []);
    assert_eq!(state.undo, None, "the completion is no Undo Step");
    let assemblies: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    let layers = assemblies["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|assembly| {
            assembly["layers"]
                .as_array()
                .unwrap()
                .iter()
                .map(|layer| layer.as_object().unwrap().keys().cloned().collect())
                .collect::<Vec<Vec<String>>>()
        })
        .collect::<Vec<_>>();
    let fields = || {
        ["materialRef", "thickness", "kind"]
            .map(String::from)
            .to_vec()
    };
    assert_eq!(layers, [vec![fields(), fields(), fields()], vec![fields()]]);
    let kinds = |assembly: usize| {
        assemblies["entries"][assembly]["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|layer| layer["kind"].as_str().unwrap().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(kinds(0), ["other", "core", "other"]);
    assert_eq!(kinds(1), ["core"]);
    let changed = repository
        .statuses(None)
        .unwrap()
        .iter()
        .map(|entry| entry.path().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        changed,
        // With the Line Types of the standard set (#178), „Allgemein“ (#214) and the Pen Set
        // „Umbau“ (#327), and their IDs.
        [
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/hatch-patterns.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "id-counters.json"
        ],
        "the completion shows as Working Changes"
    );
}

#[test]
fn opening_a_project_from_m3_fills_its_pen_sets_up_to_255_pens_as_working_changes() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    // „Standard“ as M3 wrote it, with ten pens.
    let m3_pens = (1..=10)
        .map(|number| serde_json::json!({ "number": number, "color": "#000000", "width": 0.25 }))
        .collect::<Vec<_>>();
    project.write(
        "cad/pen-sets.json",
        serde_json::to_string_pretty(&serde_json::json!({
            "recordSchemaVersion": 1,
            "entries": [{ "id": "pen-set-001", "name": "Standard", "pens": m3_pens }]
        }))
        .unwrap()
            + "\n",
    );
    let repository = git2::Repository::init(project.path()).unwrap();
    commit_everything(&repository);
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .open_project(project.path())
        .expect("a project from M3 should open");

    assert_eq!(state.diagnostics, []);
    let pen_sets: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(project.path().join("cad/pen-sets.json")).unwrap(),
    )
    .unwrap();
    let pens = pen_sets["entries"][0]["pens"].as_array().unwrap();
    assert_eq!(
        pens.iter()
            .map(|pen| pen["number"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        (1..=255).collect::<Vec<_>>()
    );
    assert_eq!(pens[..10], m3_pens[..], "the pens it had stay");
    let changed = repository
        .statuses(None)
        .unwrap()
        .iter()
        .map(|entry| entry.path().unwrap().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        changed,
        // With the Line Types of the standard set (#178) and „Allgemein“ (#214), and their IDs.
        [
            "cad/building-materials.json",
            "cad/hatch-patterns.json",
            "cad/line-types.json",
            "cad/pen-sets.json",
            "cad/surfaces.json",
            "id-counters.json"
        ],
        "a Working Change"
    );
}

#[test]
fn opening_a_project_from_m2_with_another_validation_error_still_completes_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Altbau");
    folder.write("project.json", minimal_record("project.json"));
    folder.write("storeys.json", minimal_record("storeys.json"));
    // A wall as M2 wrote it, edited by hand: it lost its height.
    folder.write(
        "objects/wall-001/object.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
  "parameters": { "thickness": 0.24 }
}
"#,
    );
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .open_project(folder.path())
        .expect("a project from M2 with an error should open");

    assert!(folder.path().join("cad/layers.json").is_file());
    let wall = fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap();
    assert!(wall.contains("\"layerRef\": \"layer-001\""), "{wall}");
    assert_eq!(
        state
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.message.as_str())
            .collect::<Vec<_>>(),
        ["wall wall-001 must declare parameters.height"],
        "only the error the completion does not mend is left"
    );
}

/// What opening keeps in memory is what is on disk after it: a second opening, which finds
/// nothing to complete, gives the same state, and its Validation Errors are those of the folder
/// in the kernel's order.
#[test]
fn a_completed_project_with_errors_is_in_memory_as_it_loads_from_the_folder() {
    let user_data = UserDataFolder::new();
    let folder = project_from_m2(&[
        r#"{ "thickness": 0.24 }"#,
        M2_WALL,
        r#"{ "height": 2.8, "thickness": 0.0 }"#,
        r#"{ "height": 2.8 }"#,
    ]);
    let mut first = orchestrator(&user_data);

    let state = first.open_project(folder.path()).unwrap();

    assert!(state.diagnostics.len() >= 3, "{:?}", state.diagnostics);
    assert_eq!(state.diagnostics, diagnostics_of(folder.path()));
    let files = project_files(folder.path());
    let loaded = orchestrator(&user_data)
        .open_project(folder.path())
        .unwrap();
    assert_eq!(state, loaded);
    assert_eq!(project_files(folder.path()), files);
}

/// A completion that would add a Validation Error is blocked: nothing is written, and the
/// project opens as it is, with the errors it has.
#[test]
fn a_completion_that_would_add_an_error_leaves_the_project_as_it_is() {
    let user_data = UserDataFolder::new();
    let folder = project_from_m2(&[M2_WALL]);
    // A slab in the old format whose rectangle has no area: as an outline it is an error.
    folder.write(
        "objects/slab-001/object.json",
        r#"{
  "id": "slab-001",
  "recordSchemaVersion": 1,
  "type": "slab",
  "role": "block",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "origin": [0.0, 0.0, 0.0] },
  "parameters": { "size": [0.0, 2.0], "thickness": 0.2 }
}
"#,
    );
    let wall = fs::read(folder.path().join("objects/wall-001/object.json")).unwrap();

    let state = orchestrator(&user_data)
        .open_project(folder.path())
        .expect("the project should open without its completion");

    assert!(!folder.path().join("cad").exists());
    assert_eq!(
        fs::read(folder.path().join("objects/wall-001/object.json")).unwrap(),
        wall
    );
    assert!(!state.diagnostics.is_empty());
    assert_eq!(state.diagnostics, diagnostics_of(folder.path()));
}

/// A record of the completion that cannot be written takes the whole completion back, and the
/// project opens as it is on disk.
#[test]
fn a_completion_that_cannot_be_written_leaves_the_project_as_it_is() {
    let user_data = UserDataFolder::new();
    let folder = project_from_m2(&[M2_WALL]);
    let wall = folder.path().join("objects/wall-001/object.json");
    let before = fs::read(&wall).unwrap();
    let lock = RemovalLock::new(&wall);

    let state = orchestrator(&user_data)
        .open_project(folder.path())
        .expect("the project should open without its completion");
    drop(lock);

    assert!(!folder.path().join("cad").exists());
    assert!(!folder.path().join("id-counters.json").exists());
    assert_eq!(fs::read(&wall).unwrap(), before);
    assert!(!state.diagnostics.is_empty(), "the wall lacks its Layer");
    assert_eq!(state.diagnostics, diagnostics_of(folder.path()));

    // The next opening completes it.
    let state = orchestrator(&user_data)
        .open_project(folder.path())
        .unwrap();
    assert_eq!(state.diagnostics, []);
    assert!(folder.path().join("cad/layers.json").is_file());
}

#[test]
fn opening_a_project_that_lacks_nothing_writes_no_file_and_makes_no_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    support::set_test_author(folder.path());
    support::assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator.close_project();
    let files = project_files(folder.path());

    orchestrator.open_project(folder.path()).unwrap();

    assert_eq!(project_files(folder.path()), files);
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
}

#[test]
fn a_new_repository_keeps_the_lines_of_an_existing_gitignore_and_adds_the_cache() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::empty_project();
    fixture.write(".gitignore", "*.bak");

    orchestrator(&user_data)
        .open_project(fixture.path())
        .expect("a valid project should open");

    assert_eq!(
        fs::read_to_string(fixture.path().join(".gitignore")).unwrap(),
        "*.bak\n.cache/\n"
    );
}

#[test]
fn a_project_inside_another_repository_gets_its_own_and_leaves_the_other_unchanged() {
    let user_data = UserDataFolder::new();
    let outer = ProjectFixture::empty_folder("Ablage");
    let project_folder = outer.path().join("Musterhaus");
    outer.write("liesmich.txt", "Ablage mit Git\n");
    outer.write("Musterhaus/project.json", minimal_record("project.json"));
    outer.write("Musterhaus/storeys.json", minimal_record("storeys.json"));
    commit_everything(&git2::Repository::init(outer.path()).unwrap());
    let outer_repository_before = support::folder_contents(&outer.path().join(".git"));

    orchestrator(&user_data)
        .open_project(&project_folder)
        .expect("a valid project inside another repository should open");

    assert_eq!(
        support::folder_contents(&outer.path().join(".git")),
        outer_repository_before,
        "the outer repository should stay unchanged"
    );
    assert!(!outer.path().join(".gitignore").exists());
    assert_new_repository(&project_folder);
}

#[test]
fn opening_a_project_that_is_a_repository_leaves_the_repository_unchanged() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::empty_project();
    // A project of M3.4 with its Line Types, so opening completes nothing.
    fixture.write(
        "cad/line-types.json",
        "{
  \"recordSchemaVersion\": 1,
  \"entries\": []
}
",
    );
    // Opening writes the Agent-Doku (#288) once; the opening after leaves everything.
    orchestrator(&user_data)
        .open_project(fixture.path())
        .expect("a valid project should open");
    fs::remove_dir_all(fixture.path().join(".git")).unwrap();
    commit_everything(&git2::Repository::init(fixture.path()).unwrap());
    let contents_before = support::folder_contents(fixture.path());

    orchestrator(&user_data)
        .open_project(fixture.path())
        .expect("a valid project in a repository should open");

    assert_eq!(support::folder_contents(fixture.path()), contents_before);
}

#[test]
fn a_project_with_a_validation_error_opens_and_its_state_holds_the_error() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::new();
    // Edited by hand: the wall lost its height.
    fixture.write(
        "objects/wall-001/object.json",
        r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "layerRef": "layer-001",
  "references": { "baseStorey": "storey-ground" },
  "placement": { "coordinateFrame": "project", "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
  "parameters": { "thickness": 0.24 }
}
"#,
    );
    let mut orchestrator = orchestrator(&user_data);

    let state = orchestrator
        .open_project(fixture.path())
        .expect("a project with a Validation Error should still open");

    assert_eq!(
        state.diagnostics,
        [ProjectDiagnostic {
            severity: DiagnosticSeverity::Error,
            entity_id: Some("wall-001".to_string()),
            record_path: Some("objects/wall-001/object.json".to_string()),
            message: "wall wall-001 must declare parameters.height".to_string(),
            code: None,
        }]
    );
    assert_eq!(orchestrator.project_state(), Ok(state));
    assert_eq!(
        recent_folders(&orchestrator),
        [fixture.path().to_path_buf()]
    );
}

#[test]
fn the_project_state_names_the_project_and_its_storeys_until_the_project_is_closed() {
    let user_data = UserDataFolder::new();
    let fixture = ProjectFixture::empty_project();
    let mut orchestrator = orchestrator(&user_data);
    assert_eq!(
        orchestrator.project_state(),
        Err(OrchestratorError::NoOpenProject)
    );

    orchestrator.open_project(fixture.path()).unwrap();
    let state = orchestrator.project_state().expect("a project is open");
    assert_eq!(state.folder, fixture.path());
    assert_eq!(state.name, "Minimal Valid Project");
    assert_eq!(
        state.storeys,
        [ProjectStorey {
            id: "storey-ground".to_string(),
            name: "Ground Storey".to_string(),
            elevation: 0.0,
            height: 3.0,
            shown: None,
        }]
    );

    orchestrator.close_project();
    assert_eq!(
        orchestrator.project_state(),
        Err(OrchestratorError::NoOpenProject)
    );
    assert_eq!(
        OrchestratorError::NoOpenProject.to_string(),
        "Es ist kein Projekt geöffnet."
    );
    assert_eq!(
        recent_folders(&orchestrator),
        [fixture.path().to_path_buf()],
        "closing keeps the project among the recently used"
    );
}

#[test]
fn creating_a_project_in_a_folder_that_is_not_empty_writes_nothing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    folder.write("notizen.txt", "Schon da\n");
    let mut orchestrator = orchestrator(&user_data);

    let error = orchestrator
        .create_project(folder.path())
        .expect_err("a folder with files is no place for a new project");

    assert_eq!(
        error,
        OrchestratorError::FolderNotEmpty {
            folder: folder.path().to_path_buf()
        }
    );
    assert_eq!(
        support::folder_contents(folder.path()),
        [("notizen.txt".to_string(), b"Schon da\n".to_vec())]
    );
    assert_eq!(orchestrator.recent_projects(), []);
}

#[test]
fn the_orchestrator_can_move_to_another_thread() {
    // The app keeps the orchestrator behind a mutex shared between threads.
    fn require_send<T: Send>() {}
    require_send::<Orchestrator>();
}

/// The diagnostics of the project in `folder` on `main`, as the kernel gives them for the files.
fn diagnostics_of(folder: &Path) -> Vec<ProjectDiagnostic> {
    let snapshot = load_project(folder).unwrap().with_id_scheme(IdScheme::Main);
    validate_project(&snapshot)
        .diagnostics()
        .iter()
        .map(ProjectDiagnostic::from)
        .collect()
}

/// Every file of the project in `folder` outside `.git/`, with its bytes and when it was last
/// written.
fn project_files(folder: &Path) -> Vec<(String, Vec<u8>, SystemTime)> {
    support::folder_contents(folder)
        .into_iter()
        .filter(|(path, _)| !path.starts_with(".git/"))
        .map(|(path, bytes)| {
            let written = fs::metadata(folder.join(&path))
                .unwrap()
                .modified()
                .unwrap();
            (path, bytes, written)
        })
        .collect()
}

/// `project.json` or `storeys.json` of the minimal valid project.
fn minimal_record(record: &str) -> &'static str {
    match record {
        "project.json" => include_str!("../../../fixtures/minimal-valid-project/project.json"),
        "storeys.json" => include_str!("../../../fixtures/minimal-valid-project/storeys.json"),
        _ => panic!("the minimal valid project has no {record}"),
    }
}

fn recent_folders(orchestrator: &Orchestrator) -> Vec<PathBuf> {
    orchestrator
        .recent_projects()
        .into_iter()
        .map(|entry| entry.folder)
        .collect()
}

/// Commits every file of the repository's work tree, with an author of its own so the
/// test does not depend on the machine's Git configuration.
fn commit_everything(repository: &git2::Repository) {
    let mut index = repository.index().unwrap();
    index
        .add_all(["*"], git2::IndexAddOption::DEFAULT, None)
        .unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let author =
        git2::Signature::new("Test", "test@example.invalid", &git2::Time::new(0, 0)).unwrap();
    repository
        .commit(Some("HEAD"), &author, &author, "Ablage", &tree, &[])
        .unwrap();
}

/// The one Storey of every new project.
fn ground_storey() -> ProjectStorey {
    ProjectStorey {
        id: "storey-ground".to_string(),
        name: "Erdgeschoss".to_string(),
        elevation: 0.0,
        height: 3.0,
        shown: None,
    }
}

/// `folder` is a repository of its own, without commits, whose HEAD points at `main`, and
/// whose `.gitignore` excludes `.cache/`.
fn assert_new_repository(folder: &Path) {
    let repository = git2::Repository::open(folder).expect("folder should be a repository");
    assert_eq!(
        fs::canonicalize(repository.workdir().expect("repository has a work tree")).unwrap(),
        fs::canonicalize(folder).unwrap(),
        "the project folder itself should be the repository"
    );
    assert_eq!(
        repository
            .find_reference("HEAD")
            .expect("repository has a HEAD")
            .symbolic_target(),
        Some("refs/heads/main")
    );
    // Not `Repository::is_empty`: libgit2 compares HEAD with `init.defaultBranch` from the
    // machine's Git config there, so the check would depend on the machine.
    assert_eq!(
        repository.head().err().map(|error| error.code()),
        Some(git2::ErrorCode::UnbornBranch),
        "setting up the repository should not commit"
    );
    assert_eq!(
        fs::read_to_string(folder.join(".gitignore")).expect(".gitignore should be written"),
        ".cache/\n"
    );
    assert!(
        repository
            .status_should_ignore(Path::new(".cache/derived/wall-001.json"))
            .unwrap(),
        "Git should ignore everything below .cache/"
    );
}
