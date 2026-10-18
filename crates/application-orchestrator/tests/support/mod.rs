//! Seam B (ADR 0001): an Application Orchestrator with the real Project Kernel, real Git
//! through `version-control-git` and a temporary user-local folder. The geometry engine is
//! a fake, so these test programs do not link OpenCascade.

// Not every test program uses every helper.
#![allow(dead_code)]

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use application_orchestrator::Orchestrator;
use geometry::{DisplayMesh, GeometryEngine, GeometryError, StraightWall};
use version_control_git::GitVersionControl;

#[path = "../../../../tests/support/project_fixture.rs"]
mod project_fixture;
pub use project_fixture::ProjectFixture;

/// An orchestrator over real Git that keeps its user-local data in `user_data`.
pub fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    Orchestrator::new(
        Box::new(NoMeshEngine),
        Box::new(GitVersionControl),
        user_data.path(),
    )
}

/// Geometry engine for tests that never ask for a display mesh.
pub struct NoMeshEngine;

impl GeometryEngine for NoMeshEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        Err(GeometryError::Engine {
            entity_id: wall.entity_id.clone(),
            message: "the test engine builds no display meshes".to_string(),
        })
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
