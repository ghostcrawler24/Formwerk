//! A commit of one file and the text of a file in a commit (#455), with temporary
//! repositories and real libgit2: the commit that records a new Branch Code takes the one
//! file only, so the Working Changes that come along into a new branch stay Working Changes.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Repository};
use version_control::VersionControl;
use version_control_git::GitVersionControl;

#[test]
fn committing_one_file_leaves_the_other_working_changes_in_the_folder() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    fs::write(folder.path().join("project.json"), "{\"name\":\"Haus\"}\n").unwrap();
    fs::write(folder.path().join("branch-codes.json"), "{\"codes\":{}}\n").unwrap();

    let second = git
        .commit_file(folder.path(), "Branch x angelegt", "branch-codes.json")
        .unwrap();

    assert_eq!(
        git.head_commit(folder.path()).unwrap(),
        Some(second.clone())
    );
    assert_eq!(
        git.file_at_commit(folder.path(), &second, "branch-codes.json")
            .unwrap(),
        Some("{\"codes\":{}}\n".to_string())
    );
    // The other change is no part of the commit and still a Working Change.
    assert_eq!(
        git.file_at_commit(folder.path(), &second, "project.json")
            .unwrap(),
        Some("{}\n".to_string())
    );
    assert_eq!(
        git.changed_files(folder.path())
            .unwrap()
            .iter()
            .map(|file| file.path.as_str())
            .collect::<Vec<_>>(),
        ["project.json"]
    );
    assert_eq!(
        git.history(folder.path(), 0, 10).unwrap()[0].parents,
        [first]
    );
}

#[test]
fn the_text_of_a_file_in_a_commit_is_none_if_the_commit_has_no_such_file() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;

    assert_eq!(
        git.file_at_commit(folder.path(), &first, "project.json")
            .unwrap(),
        Some("{}\n".to_string())
    );
    assert_eq!(
        git.file_at_commit(folder.path(), &first, "branch-codes.json")
            .unwrap(),
        None
    );
}

#[test]
fn the_files_in_folders_come_from_every_commit_once() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    let commit = |id: &str, text: &str| {
        let path = format!("objects/{id}/object.json");
        fs::create_dir_all(folder.path().join(&path).parent().unwrap()).unwrap();
        fs::write(folder.path().join(&path), text).unwrap();
        git.commit_file(folder.path(), id, &path).unwrap()
    };
    let wall = commit("wall-001", "wall");
    let object = commit("generic-001", "old");
    let changed = commit("generic-001", "new");
    let files = |commits: &[&String]| {
        let commits: Vec<String> = commits.iter().map(|commit| commit.to_string()).collect();
        git.files_in_folders(folder.path(), &commits, "objects", "generic")
            .unwrap()
    };

    assert!(files(&[&first, &wall]).is_empty(), "no folder, no Object");
    assert_eq!(files(&[&object, &changed, &object]), [b"old", b"new"]);

    // The folder may lie deeper, as the View Overrides of a View do.
    let path = "views/view-001/overrides/override-001.json";
    fs::create_dir_all(folder.path().join(path).parent().unwrap()).unwrap();
    fs::write(folder.path().join(path), "override").unwrap();
    let last = git.commit_file(folder.path(), "override", path).unwrap();
    let overrides = |view: &str| {
        git.files_in_folders(
            folder.path(),
            std::slice::from_ref(&last),
            &format!("views/{view}"),
            "overrides",
        )
        .unwrap()
    };
    assert_eq!(overrides("view-001"), [b"override"]);
    assert!(overrides("view-002").is_empty());
}

fn committed_repository() -> (TemporaryFolder, String) {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    let mut config = Repository::open(folder.path())
        .unwrap()
        .config()
        .unwrap()
        .open_level(ConfigLevel::Local)
        .unwrap();
    config.set_str("user.name", "Erika Mustermann").unwrap();
    config
        .set_str("user.email", "erika@example.invalid")
        .unwrap();
    fs::write(folder.path().join("project.json"), "{}\n").unwrap();
    let first = git.commit(folder.path(), "Erster Stand\n").unwrap();
    (folder, first)
}

/// A new empty folder in the system's temporary folder, removed on drop.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "formwerk-version-control-git-commit-file-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TemporaryFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
