//! Temporary filesystem fixtures shared by Project Kernel and CLI integration tests.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct ProjectFixture {
    root: PathBuf,
}

impl ProjectFixture {
    pub fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let fixture = loop {
            let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
            let root = std::env::temp_dir().join(format!(
                "cad-agent-record-discovery-{}-{id}",
                std::process::id()
            ));
            match fs::create_dir(&root) {
                Ok(()) => break Self { root },
                Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("could not create temporary project: {error}"),
            }
        };
        for (path, text) in [
            (
                "project.json",
                include_str!("../../fixtures/minimal-valid-project/project.json"),
            ),
            (
                "storeys.json",
                include_str!("../../fixtures/minimal-valid-project/storeys.json"),
            ),
            (
                "objects/wall-001/object.json",
                include_str!("../../fixtures/minimal-valid-project/objects/wall-001/object.json"),
            ),
        ] {
            fixture.write(path, text);
        }
        fixture
    }

    pub fn path(&self) -> &Path {
        &self.root
    }

    pub fn write(&self, relative_path: &str, contents: impl AsRef<[u8]>) {
        let path = self.root.join(relative_path);
        fs::create_dir_all(path.parent().expect("fixture file has a parent"))
            .expect("fixture directory should be created");
        fs::write(path, contents).expect("fixture file should be written");
    }
}

impl Drop for ProjectFixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.root) {
            if !std::thread::panicking() {
                panic!("could not clean up temporary project: {error}");
            }
        }
    }
}
