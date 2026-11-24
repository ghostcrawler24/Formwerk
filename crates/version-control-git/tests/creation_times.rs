//! When a record was created on a branch (#458, ADR 0019), with temporary repositories and
//! real libgit2: the time of the oldest commit after the common state whose file at the path
//! holds the ID. The merge into `main` gives the Main IDs in this order.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{Oid, Repository, Signature, Time};
use version_control::VersionControl;
use version_control_git::GitVersionControl;

#[test]
fn a_record_was_created_with_the_oldest_commit_after_the_common_state_that_has_it() {
    let folder = TemporaryFolder::new();
    let repository = Repository::init(folder.path()).unwrap();
    let base = commit_at(&repository, &[("project.json", "{}\n")], 1_000);
    let wall = "objects/wall~DV-7f3k9q/object.json";
    let window = "objects/wall~DV-7f3k9q/window~DV-2m8x4p.json";
    let first = commit_at(
        &repository,
        &[(wall, "{\"id\": \"wall~DV-7f3k9q\"}\n")],
        2_000,
    );
    commit_at(
        &repository,
        &[
            (window, "{\"id\": \"window~DV-2m8x4p\"}\n"),
            (
                "storeys.json",
                "{\"storeys\": [{\"id\": \"storey~DV-q4r8st\"}]}\n",
            ),
        ],
        3_000,
    );
    // The wall changes later: it was still created with the first commit.
    let tip = commit_at(
        &repository,
        &[(wall, "{\"id\": \"wall~DV-7f3k9q\", \"name\": \"Ost\"}\n")],
        4_000,
    );

    let times = GitVersionControl
        .creation_times(
            folder.path(),
            &base.to_string(),
            &tip.to_string(),
            &[
                (window.to_string(), "window~DV-2m8x4p".to_string()),
                (wall.to_string(), "wall~DV-7f3k9q".to_string()),
                ("storeys.json".to_string(), "storey~DV-q4r8st".to_string()),
                ("storeys.json".to_string(), "storey~DV-zzzzzz".to_string()),
                ("project.json".to_string(), "project-1".to_string()),
            ],
        )
        .unwrap();

    assert_eq!(
        times,
        [Some(3_000), Some(2_000), Some(3_000), None, None],
        "the entry of a file of many by its ID; nothing before the common state"
    );
    // From a commit in between.
    assert_eq!(
        GitVersionControl
            .creation_times(
                folder.path(),
                &base.to_string(),
                &first.to_string(),
                &[(window.to_string(), "window~DV-2m8x4p".to_string())],
            )
            .unwrap(),
        [None]
    );
}

/// A commit on the current branch with the files `files` written, its author and committer
/// signing at `seconds` since 1970.
fn commit_at(repository: &Repository, files: &[(&str, &str)], seconds: i64) -> Oid {
    let root = repository.workdir().unwrap();
    let mut index = repository.index().unwrap();
    for (path, text) in files {
        let file = root.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, text).unwrap();
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let signature = Signature::new(
        "Erika Mustermann",
        "erika@example.invalid",
        &Time::new(seconds, 0),
    )
    .unwrap();
    let parents: Vec<git2::Commit> = repository
        .head()
        .ok()
        .and_then(|head| head.peel_to_commit().ok())
        .into_iter()
        .collect();
    let parents: Vec<&git2::Commit> = parents.iter().collect();
    repository
        .commit(
            Some("HEAD"),
            &signature,
            &signature,
            "Stand",
            &tree,
            &parents,
        )
        .unwrap()
}

/// A new empty folder in the system's temporary folder, removed on drop.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "formwerk-version-control-git-creation-times-{}-{}",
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
