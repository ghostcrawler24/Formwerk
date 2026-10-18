//! Temporary filesystem fixtures shared by Project Kernel and CLI integration tests.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct ProjectFixture {
    /// Temporary folder that is removed on drop.
    temporary: PathBuf,
    /// Project folder: the temporary folder itself or a named folder inside it.
    root: PathBuf,
}

impl ProjectFixture {
    /// The minimal valid project: the empty project plus the wall `wall-001`.
    // Not every test program needs a 3D Object.
    #[allow(dead_code)]
    pub fn new() -> Self {
        let fixture = Self::empty_project();
        fixture.write(
            "objects/wall-001/object.json",
            include_str!("../../fixtures/minimal-valid-project/objects/wall-001/object.json"),
        );
        fixture
    }

    /// A project of only `project.json` and `storeys.json`, without any 3D Object,
    /// as a new project starts out.
    pub fn empty_project() -> Self {
        let temporary = create_temporary_folder();
        let fixture = Self {
            root: temporary.clone(),
            temporary,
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
        ] {
            fixture.write(path, text);
        }
        fixture
    }

    /// An empty folder named `folder_name`, in which a new project can be created.
    // Only project creation needs a folder without Project Records.
    #[allow(dead_code)]
    pub fn empty_folder(folder_name: &str) -> Self {
        let temporary = create_temporary_folder();
        let root = temporary.join(folder_name);
        fs::create_dir(&root).expect("empty project folder should be created");
        Self { temporary, root }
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

fn create_temporary_folder() -> PathBuf {
    static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
    loop {
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!(
            "cad-agent-record-discovery-{}-{id}",
            std::process::id()
        ));
        match fs::create_dir(&folder) {
            Ok(()) => break folder,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(error) => panic!("could not create temporary project: {error}"),
        }
    }
}

impl Drop for ProjectFixture {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.temporary) {
            if !std::thread::panicking() {
                panic!("could not clean up temporary project: {error}");
            }
        }
    }
}
