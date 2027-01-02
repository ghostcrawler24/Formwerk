//! Seam B (ADR 0001): an Application Orchestrator with the real Project Kernel, real Git
//! through `version-control-git` and a temporary user-local folder. The geometry engine is
//! [`FakeEngine`], so the test programs using only this module do not link OpenCascade;
//! a test program with the real engine names `geometry_occt` itself.

// Not every test program uses every helper.
#![allow(dead_code)]

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, Once};

use application_orchestrator::{
    CadAttributeKind, ChangeResult, ChangeStatus, MeshGeometry, MeshStore, NewWall, Orchestrator,
    OrchestratorError, ParameterSetting, ProjectState, SavedViewSetting, SceneMesh, WorkingChange,
    WorkingChanges,
};
use geometry::{DisplayMesh, FaceGroup, GeometryEngine, GeometryError, Solid};
use git2::{
    ConfigLevel, ErrorCode, ObjectType, Repository, TreeEntry, TreeWalkMode, TreeWalkResult,
};
use project_kernel::{
    DerivedModel, IdRandom, IdScheme, ProjectRecord, ProjectSnapshot, ValidationReport,
    ValidationSeverity, branch_code_of, has_old_freeforms, load_project, migrate_views_in_folder,
    summarize_project_change, validate_project, with_migrated_freeforms,
};
use version_control::VersionControl;
use version_control_git::GitVersionControl;

#[path = "../../../../tests/support/project_fixture.rs"]
mod project_fixture;
pub use project_fixture::ProjectFixture;

pub mod display_ui;
pub mod parity;
pub mod unreadable_branch;

/// An orchestrator over real Git and [`FakeEngine`] that keeps its user-local data in
/// `user_data`.
pub fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    orchestrator_with(FakeEngine::new(), user_data)
}

/// An orchestrator over real Git and `engine` that keeps its user-local data in
/// `user_data`. The random parts of its Branch IDs are the fixed sequence with seed 1
/// (`m23ynw`, `02smkj`, `gw3c9t`, `zck2fz`, …), like the mock's. After every change it checks
/// that the state in memory is the one on disk ([`assert_as_on_disk`], #499), and each time
/// the Working Changes are asked for, that they are those of the folder and the last commit
/// loaded anew ([`assert_fresh_working_changes`], #500).
pub fn orchestrator_with(
    engine: impl GeometryEngine + Send + 'static,
    user_data: &UserDataFolder,
) -> Orchestrator {
    orchestrator_over(engine, GitVersionControl, user_data)
}

/// [`orchestrator_with`], over `version_control` instead of real Git.
pub fn orchestrator_over(
    engine: impl GeometryEngine + Send + 'static,
    version_control: impl VersionControl + Send + Sync + 'static,
    user_data: &UserDataFolder,
) -> Orchestrator {
    let mut orchestrator = Orchestrator::new(
        Box::new(engine),
        Box::new(version_control),
        user_data.path(),
    );
    orchestrator.set_id_random(IdRandom::seeded(1));
    orchestrator.set_after_change(Arc::new(assert_as_on_disk));
    orchestrator.set_after_working_changes(Arc::new(assert_fresh_working_changes));
    orchestrator
}

/// The settings of the views with the whole state of the project after them. The operations
/// themselves answer with what is drawn otherwise only (#666); what the UI makes of that is in
/// `display_change.rs`.
pub trait WholeState {
    /// [`Orchestrator::change_saved_view`].
    fn show_view(
        &mut self,
        id: &str,
        settings: &[SavedViewSetting],
    ) -> Result<ProjectState, OrchestratorError>;

    /// [`Orchestrator::reset_saved_view`].
    fn show_view_as_saved(&mut self, id: &str) -> Result<ProjectState, OrchestratorError>;

    /// [`Orchestrator::choose_renovation_filter`].
    fn show_in_model(&mut self, filter_id: &str) -> Result<ProjectState, OrchestratorError>;
}

impl WholeState for Orchestrator {
    fn show_view(
        &mut self,
        id: &str,
        settings: &[SavedViewSetting],
    ) -> Result<ProjectState, OrchestratorError> {
        self.change_saved_view(id, settings)?;
        self.project_state()
    }

    fn show_view_as_saved(&mut self, id: &str) -> Result<ProjectState, OrchestratorError> {
        self.reset_saved_view(id)?;
        self.project_state()
    }

    fn show_in_model(&mut self, filter_id: &str) -> Result<ProjectState, OrchestratorError> {
        self.choose_renovation_filter(filter_id)?;
        self.project_state()
    }
}

/// The open state `snapshot` with its validation `report` is what a fresh load of its folder
/// gives (#499): the same records with their texts in the same order, what the kernel reads
/// from them, the Project Index, the ID-Schema of the branch that is checked out, the
/// diagnostics, and the derived model `derived` of the state before and the change (#631).
#[track_caller]
pub fn assert_as_on_disk(
    snapshot: &ProjectSnapshot,
    report: &ValidationReport,
    derived: &DerivedModel,
) {
    let loaded = load_with_id_scheme(snapshot.root());

    let paths = |snapshot: &ProjectSnapshot| {
        let path = |record: &ProjectRecord| record.relative_path().display().to_string();
        snapshot.records().iter().map(path).collect::<Vec<_>>()
    };
    assert_eq!(paths(snapshot), paths(&loaded), "the records in memory");
    for (record, on_disk) in snapshot.records().iter().zip(loaded.records()) {
        let path = record.relative_path().display();
        assert_eq!(record.text(), on_disk.text(), "the text of {path}");
    }
    assert_eq!(projections(snapshot), projections(&loaded));
    assert_eq!(snapshot.index(), loaded.index(), "the Project Index");
    assert_eq!(scheme_view(snapshot), scheme_view(&loaded), "the ID-Schema");
    assert_eq!(report, &validate_project(&loaded), "the diagnostics");
    assert!(derived == &DerivedModel::of(&loaded), "the derived model");
}

/// The Working Changes `changes` of the project in `folder` are what the kernel gives for the
/// folder and the commit at `HEAD`, both loaded and validated anew (#500), the folder with the
/// ID-Schema of its branch (#544): the same entries in the same order, and `commit_blocked` as
/// long as the folder has Validation Errors besides old Freeforms.
#[track_caller]
pub fn assert_fresh_working_changes(folder: &Path, changes: &WorkingChanges) {
    let current = load_with_id_scheme(folder);
    let commit = ProjectFixture::empty_folder("commit");
    let repository = Repository::open(folder).unwrap();
    if let Ok(head) = repository.head() {
        let write = |parent: &str, entry: &TreeEntry<'_>| {
            if entry.kind() == Some(ObjectType::Blob) {
                let blob = entry
                    .to_object(&repository)
                    .unwrap()
                    .peel_to_blob()
                    .unwrap();
                let path = format!("{parent}{}", entry.name().unwrap());
                commit.write(&path, blob.content());
            }
            TreeWalkResult::Ok
        };
        let tree = head.peel_to_tree().unwrap();
        tree.walk(TreeWalkMode::PreOrder, write).unwrap();
    }
    let committed = load_project(commit.path()).expect("the commit should load");

    let entries: Vec<_> = summarize_project_change(&committed, &current)
        .entries()
        .iter()
        .map(WorkingChange::from)
        .collect();
    assert_eq!(changes.entries, entries, "the Working Changes");
    // An old Freeform waits for its migration (#553) and does not block a commit before it.
    let committed_next = if has_old_freeforms(&current) {
        with_migrated_freeforms(&current)
    } else {
        current
    };
    let errors = validate_project(&committed_next)
        .diagnostics_of(ValidationSeverity::Error)
        .count();
    let blocked = (errors > 0)
        .then(|| format!("Kein Model Commit möglich: Das Projekt hat {errors} Fehler."));
    assert_eq!(changes.commit_blocked, blocked, "commit_blocked");
}

/// The lists the kernel reads from the records of `snapshot`, in their order.
fn projections(snapshot: &ProjectSnapshot) -> [String; 11] {
    [
        format!("{:?}", snapshot.project_metadata()),
        format!("{:?}", snapshot.storeys()),
        format!("{:?}", snapshot.assets()),
        format!("{:?}", snapshot.objects()),
        format!("{:?}", snapshot.views()),
        format!("{:?}", snapshot.annotation_objects()),
        format!("{:?}", snapshot.view_overrides()),
        format!("{:?}", snapshot.provenance_logs()),
        format!("{:?}", snapshot.cad_attributes()),
        format!("{:?}", snapshot.comment_threads()),
        format!("{:?}", snapshot.notes()),
    ]
}

/// The project in `folder` loaded anew, with the ID-Schema of the branch that is checked out.
fn load_with_id_scheme(folder: &Path) -> ProjectSnapshot {
    let loaded = load_project(folder).expect("the project folder should load");
    let scheme = id_scheme_on_disk(&loaded);
    loaded.with_optional_id_scheme(scheme)
}

/// The ID-Schema of the project `loaded`: *Main* on `main`, *Branch mit Code* in a branch with
/// a code in its `branch-codes.json`, else none. A repository that cannot be read ends the test
/// with the reason (#678).
#[track_caller]
fn id_scheme_on_disk(loaded: &ProjectSnapshot) -> Option<IdScheme> {
    let repository = Repository::open(loaded.root()).expect("the repository should open");
    let head = repository
        .find_reference("HEAD")
        .expect("HEAD should be readable");
    let branch = head.symbolic_target()?.strip_prefix("refs/heads/")?;
    if branch == "main" {
        return Some(IdScheme::Main);
    }
    IdScheme::branch(branch_code_of(loaded, branch)?, IdRandom::system())
}

/// Whether `snapshot` is explicitly *Main*, and its Branch Code.
fn scheme_view(snapshot: &ProjectSnapshot) -> (bool, Option<&str>) {
    let code = match snapshot.id_scheme() {
        IdScheme::Main => None,
        IdScheme::Branch { code, .. } => Some(code.as_str()),
    };
    (snapshot.is_explicitly_main(), code)
}

/// Geometry engine without OpenCascade. It turns every solid into a display mesh of one
/// triangle and records every solid it is asked for, except the 3D Objects it rejects. A
/// wall's solid is its footprint extruded upwards; the triangle stands on the line through
/// the middle of the footprint (from the middle of its last side to the middle of its
/// second side, the axis of a centred wall) and is as high as the extrusion. The triangle
/// lies on no face of the solid; the mesh draws it once per face name of the solid, in the
/// order of [`Solid::face_names`], so every name has a group of one triangle. A union,
/// difference or trim is drawn like its first extrusion, with the names of all its faces, the
/// cut faces among them (a slab with cut-outs, #307, a wall meeting a slab, #316); it builds nothing of the operation itself. Clones share the
/// record, so a test keeps a clone of the engine it gives to the orchestrator.
#[derive(Clone, Default)]
pub struct FakeEngine {
    built: Arc<Mutex<Vec<(String, Solid)>>>,
    rejected_walls: Vec<String>,
}

impl FakeEngine {
    /// An engine that builds every wall.
    pub fn new() -> Self {
        Self::default()
    }

    /// An engine that builds every wall but the one with the ID `entity_id`.
    pub fn rejecting(entity_id: &str) -> Self {
        Self {
            rejected_walls: vec![entity_id.to_string()],
            ..Self::default()
        }
    }

    /// The IDs of the walls the engine was asked for, in order, rejected ones included.
    pub fn built_walls(&self) -> Vec<String> {
        self.built
            .lock()
            .unwrap()
            .iter()
            .map(|(entity_id, _)| entity_id.clone())
            .collect()
    }

    /// The solids the engine was asked for for the 3D Object `entity_id`, in order.
    pub fn built_solids(&self, entity_id: &str) -> Vec<Solid> {
        self.built
            .lock()
            .unwrap()
            .iter()
            .filter(|(built, _)| built == entity_id)
            .map(|(_, solid)| solid.clone())
            .collect()
    }

    /// Smallest and largest corner in plan of the profile of the solid the engine was
    /// asked for last: where the last wall's footprint lies.
    pub fn last_built_footprint(&self) -> Option<[[f64; 2]; 2]> {
        let built = self.built.lock().unwrap();
        let Solid::Extrude { profile, .. } = first_extrusion(&built.last()?.1) else {
            return None;
        };
        Some(profile.edges().fold(
            [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]],
            |[min, max], ([x, y], _)| {
                [
                    [min[0].min(x), min[1].min(y)],
                    [max[0].max(x), max[1].max(y)],
                ]
            },
        ))
    }
}

/// The footprint lies from `min` to `max` in plan, up to rounding.
#[track_caller]
pub fn assert_footprint(footprint: Option<[[f64; 2]; 2]>, min: [f64; 2], max: [f64; 2]) {
    let footprint = footprint.expect("the engine should have built a wall");
    let close = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
    assert!(
        close(footprint[0], min) && close(footprint[1], max),
        "the footprint should lie from {min:?} to {max:?}, lies from {:?} to {:?}",
        footprint[0],
        footprint[1]
    );
}

/// What [`FakeEngine`] reports for a wall it rejects.
pub const REJECTION: &str = "the fake engine rejects this wall";

impl GeometryEngine for FakeEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        self.built
            .lock()
            .unwrap()
            .push((entity_id.to_string(), solid.clone()));
        if self
            .rejected_walls
            .iter()
            .any(|rejected| rejected == entity_id)
        {
            return Err(GeometryError::Engine {
                entity_id: entity_id.to_string(),
                message: REJECTION.to_string(),
            });
        }
        let Solid::Extrude {
            profile, vector, ..
        } = first_extrusion(solid)
        else {
            unreachable!("the first extrusion of a solid is an extrusion");
        };
        let corners: Vec<[f64; 2]> = profile.edges().map(|(from, _)| from).collect();
        let middle = |side: usize| {
            let [a, b] = [corners[side], corners[(side + 1) % corners.len()]];
            [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0, profile.z]
        };
        let [start, end] = [middle(corners.len() - 1), middle(1)];
        let top = [end[0] + vector[0], end[1] + vector[1], end[2] + vector[2]];
        // The triangle faces to the right of its base: (end - start) × Z, unit length.
        let (dx, dy) = (end[0] - start[0], end[1] - start[1]);
        let length = dx.hypot(dy);
        let normal = [dy / length, -dx / length, 0.0];
        let groups: Vec<FaceGroup> = solid
            .face_names()
            .into_iter()
            .zip(0u32..)
            .map(|(name, index)| FaceGroup {
                name: name.to_string(),
                start: index * 3,
                count: 3,
            })
            .collect();
        Ok(DisplayMesh {
            entity_id: entity_id.to_string(),
            positions: [start, end, top]
                .concat()
                .iter()
                .map(|&value| value as f32)
                .collect(),
            normals: [normal; 3]
                .concat()
                .iter()
                .map(|&value| value as f32)
                .collect(),
            indices: [0, 1, 2].repeat(groups.len()),
            groups,
            // The three sides of the triangle.
            edges: [start, end, end, top, top, start]
                .concat()
                .iter()
                .map(|&value| value as f32)
                .collect(),
        })
    }

    fn geometry_version(&self) -> u32 {
        1
    }
}

/// The extrusion `solid` starts with: itself, or the first one of the first solid of a union
/// or difference, or of the trimmed or placed solid.
fn first_extrusion(solid: &Solid) -> &Solid {
    match solid {
        Solid::Extrude { .. } => solid,
        Solid::Union(first, _) | Solid::Difference(first, _) => first_extrusion(first),
        Solid::Trim { solid, .. } | Solid::Placed { solid, .. } => first_extrusion(solid),
    }
}

/// A copy of the fixture project `fixtures/<name>` in a temporary folder named like its last
/// part (`ai-tasks/project`: `project`), so opening it (which sets up a repository) leaves
/// the fixture unchanged. The fixtures are from before the Views, so the copy gets them first
/// (#579), and opening it makes no commit of its own; [`fixture_as_it_is`] leaves them out.
pub fn fixture_project(name: &str) -> ProjectFixture {
    let project = fixture_as_it_is(name);
    // One that cannot be loaded is for a test of just that.
    if let Ok(snapshot) = load_project(project.path()) {
        migrate_views_in_folder(&snapshot).expect("the Views should be written");
    }
    project
}

/// The copy of [`fixture_project`] as the fixture is, from before the Views.
pub fn fixture_as_it_is(name: &str) -> ProjectFixture {
    fn copy(source: &Path, target: &Path, project: &ProjectFixture) {
        for entry in fs::read_dir(source).expect("fixture folder should be readable") {
            let path = entry.expect("fixture entry should be readable").path();
            let target = target.join(path.file_name().expect("entry has a name"));
            if path.is_dir() {
                copy(&path, &target, project);
            } else {
                let relative_path = target
                    .strip_prefix(project.path())
                    .expect("copy lies below the project folder");
                project.write(
                    &project_kernel::format_project_record_path(relative_path),
                    fs::read(&path).expect("fixture file should be readable"),
                );
            }
        }
    }

    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    let folder_name = Path::new(name)
        .file_name()
        .expect("the fixture has a name")
        .to_string_lossy();
    let project = ProjectFixture::empty_folder(&folder_name);
    copy(&source, project.path(), &project);
    project
}

/// A project as M2 wrote it, without `cad/`: a wall for each of `walls`, the text of its
/// `parameters`, as `wall-001`, `wall-002` … without `layerRef`.
pub fn project_from_m2(walls: &[&str]) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Altbau");
    folder.write(
        "project.json",
        include_str!("../../../../fixtures/minimal-valid-project/project.json"),
    );
    folder.write(
        "storeys.json",
        include_str!("../../../../fixtures/minimal-valid-project/storeys.json"),
    );
    for (index, parameters) in walls.iter().enumerate() {
        let (number, y) = (index + 1, index * 3);
        folder.write(
            &format!("objects/wall-{number:03}/object.json"),
            format!(
                r#"{{
  "id": "wall-{number:03}",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Wand",
  "references": {{ "baseStorey": "storey-ground" }},
  "placement": {{ "coordinateFrame": "project", "axis": [[0.0, {y}.0, 0.0], [4.0, {y}.0, 0.0]] }},
  "parameters": {parameters}
}}
"#
            ),
        );
    }
    folder
}

/// The parameters of a valid wall of [`project_from_m2`].
pub const M2_WALL: &str = r#"{ "height": 2.8, "thickness": 0.24, "referenceSide": "center" }"#;

/// Keeps a file from being removed or replaced while it lives, but not from being read: on Windows an open handle that shares no
/// deletion, elsewhere its folder without the right to write.
pub struct RemovalLock {
    #[cfg(windows)]
    _file: fs::File,
    #[cfg(not(windows))]
    folder: PathBuf,
}

impl RemovalLock {
    #[cfg(windows)]
    pub fn new(file: &Path) -> Self {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let file = fs::OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(file)
            .unwrap();
        Self { _file: file }
    }

    #[cfg(not(windows))]
    pub fn new(file: &Path) -> Self {
        use std::os::unix::fs::PermissionsExt;
        let folder = file.parent().unwrap().to_path_buf();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        Self { folder }
    }
}

#[cfg(not(windows))]
impl Drop for RemovalLock {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.folder, fs::Permissions::from_mode(0o755));
    }
}

/// Temporary user-local folder like the app data folder of Tauri: it does not exist
/// before the orchestrator first writes to it, and it is removed on drop.
pub struct UserDataFolder {
    temporary: PathBuf,
}

impl UserDataFolder {
    pub fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let temporary = std::env::temp_dir()
                .join(format!("formwerk-user-data-{}-{id}", std::process::id()));
            match fs::create_dir(&temporary) {
                Ok(()) => break Self { temporary },
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create temporary user data folder: {error}"),
            }
        }
    }

    pub fn path(&self) -> PathBuf {
        self.temporary.join("Formwerk")
    }
}

impl Drop for UserDataFolder {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.temporary) {
            if !std::thread::panicking() {
                panic!("could not clean up temporary user data folder: {error}");
            }
        }
    }
}

/// Makes libgit2 find no system, XDG, global or ProgramData configuration (and no global
/// ignore file) for the rest of the test program, so only the configuration of each
/// temporary repository counts and no test depends on the machine's Git configuration.
/// libgit2 honours `GIT_CONFIG_GLOBAL` and `GIT_CONFIG_NOSYSTEM` only for repositories
/// opened from the environment, which `GitVersionControl` does not do, and changing `HOME`
/// would affect the whole process as well; the search paths of libgit2 are the switch that
/// fits. In a test program that calls it, every test must call it before its first Git
/// operation.
pub fn hide_machine_git_configuration() {
    static HIDDEN: Once = Once::new();
    HIDDEN.call_once(|| {
        for level in [
            ConfigLevel::ProgramData,
            ConfigLevel::System,
            ConfigLevel::XDG,
            ConfigLevel::Global,
        ] {
            // SAFETY: Changing the search paths is not synchronized with other libgit2 calls
            // in the process. Each test of a program that hides the configuration calls this
            // function before its first Git operation, and `Once` holds back every other
            // caller until the paths are set, so no thread uses libgit2 meanwhile. Other test
            // programs run in processes of their own and keep the machine's configuration.
            unsafe { git2::opts::set_search_path(level, "") }
                .expect("the search path of a configuration level should be settable");
        }
    });
}

/// Names [`AUTHOR_NAME`] and [`AUTHOR_EMAIL`] as the author in the configuration of the
/// project's repository.
pub fn set_test_author(project_folder: &Path) {
    set_author(project_folder, Some(AUTHOR_NAME), Some(AUTHOR_EMAIL));
}

pub const AUTHOR_NAME: &str = "Erika Mustermann";
pub const AUTHOR_EMAIL: &str = "erika@example.invalid";

/// Sets `user.name` and `user.email` in the configuration of the project's repository; a
/// `None` leaves the setting out.
pub fn set_author(project_folder: &Path, name: Option<&str>, email: Option<&str>) {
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
pub fn history(repository: &Repository) -> Vec<String> {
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

/// Every file below `folder` with its bytes, as paths relative to `folder` joined with
/// `/`, sorted.
pub fn folder_contents(folder: &Path) -> Vec<(String, Vec<u8>)> {
    fn collect(root: &Path, current: &Path, contents: &mut Vec<(String, Vec<u8>)>) {
        for entry in fs::read_dir(current).expect("folder should be readable") {
            let path = entry.expect("folder entry should be readable").path();
            if path.is_dir() {
                collect(root, &path, contents);
            } else {
                let relative_path = project_kernel::format_project_record_path(
                    path.strip_prefix(root)
                        .expect("entry lies below the folder"),
                );
                contents.push((
                    relative_path,
                    fs::read(&path).expect("file should be readable"),
                ));
            }
        }
    }

    let mut contents = Vec::new();
    collect(folder, folder, &mut contents);
    contents.sort();
    contents
}

/// A wall on the ground Storey of a new project with the wall tool's start values, connected
/// to nothing.
pub fn wall_from(start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: Default::default(),
    }
}

/// `result` is an accepted change without a notice.
pub fn assert_accepted(result: &ChangeResult) {
    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    assert_eq!(result.message, None);
}

/// The geometry of `mesh` in `store`, the Mesh-Store of the orchestrator that answered it: a
/// scene only names it (#623).
#[track_caller]
pub fn geometry_of(store: &MeshStore, mesh: &SceneMesh) -> Arc<MeshGeometry> {
    let mut found = store.meshes(std::slice::from_ref(&mesh.mesh_key));
    let (_, geometry) = found
        .meshes
        .pop()
        .unwrap_or_else(|| panic!("no geometry of {}", mesh.entity_id));
    geometry
}

/// `state` to compare with that of another orchestrator: without its `scene_revision`, as each
/// counts its own drawings (#666).
pub fn without_revision(state: ProjectState) -> ProjectState {
    ProjectState {
        scene_revision: 0,
        ..state
    }
}

/// The display mesh of `entity_id` in the scenes of `state`.
#[track_caller]
pub fn mesh_of<'a>(state: &'a ProjectState, entity_id: &str) -> &'a SceneMesh {
    state
        .scenes
        .iter()
        .flat_map(|scene| &scene.meshes)
        .find(|mesh| mesh.entity_id == entity_id)
        .unwrap_or_else(|| panic!("no mesh of {entity_id}"))
}

/// The vertex positions of the mesh of `entity_id` in `state`, which `orchestrator` answered.
#[track_caller]
pub fn positions_of(
    orchestrator: &Orchestrator,
    state: &ProjectState,
    entity_id: &str,
) -> Vec<f32> {
    let geometry = geometry_of(&orchestrator.mesh_store(), mesh_of(state, entity_id));
    geometry.positions.clone()
}

/// Each scene of `state` as its Storey's ID and the IDs of its meshes, in order.
pub fn scene_walls(state: &ProjectState) -> Vec<(&str, Vec<&str>)> {
    state
        .scenes
        .iter()
        .map(|scene| {
            (
                scene.storey_id.as_str(),
                scene
                    .meshes
                    .iter()
                    .map(|mesh| mesh.entity_id.as_str())
                    .collect(),
            )
        })
        .collect()
}

/// IDs of the walls in the scene of the Storey `storey_id`.
pub fn walls_on(state: &ProjectState, storey_id: &str) -> Vec<String> {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == storey_id)
        .unwrap_or_else(|| panic!("no scene of {storey_id}"))
        .walls
        .iter()
        .map(|wall| wall.entity_id.clone())
        .collect()
}

/// The setting that draws a view with the Pen Set `id` (#583).
pub fn pen_set(id: &str) -> SavedViewSetting {
    combination(CadAttributeKind::PenSet, id)
}

/// The setting that draws a view with the combination `id` of `kind`, e.g. an Umbau-Filter
/// (#593).
pub fn combination(kind: CadAttributeKind, id: &str) -> SavedViewSetting {
    SavedViewSetting::Combination {
        kind,
        id: Some(id.to_string()),
    }
}
