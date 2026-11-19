//! The common state of two branches and the merge commit (#363), with temporary repositories
//! and real libgit2: what the merge of a Model Branch into the current one asks of Git.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Oid, Repository};
use version_control::VersionControl;
use version_control_git::GitVersionControl;

#[test]
fn the_merge_base_of_two_branches_is_the_commit_they_started_from() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    git.switch_branch(folder.path(), "variante").unwrap();
    fs::write(folder.path().join("variante.json"), "{}\n").unwrap();
    let variante = git.commit(folder.path(), "Variante\n").unwrap();
    git.switch_branch(folder.path(), "main").unwrap();
    fs::write(folder.path().join("main.json"), "{}\n").unwrap();
    let main = git.commit(folder.path(), "Main\n").unwrap();

    assert_eq!(
        git.merge_base(folder.path(), &main, &variante).unwrap(),
        Some(first.clone())
    );
    // A commit and one after it: the older one.
    assert_eq!(
        git.merge_base(folder.path(), &first, &main).unwrap(),
        Some(first)
    );
}

#[test]
fn two_histories_without_a_common_commit_have_no_merge_base() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    // A second history in the same repository: a commit without parents on its own branch.
    let repository = Repository::open(folder.path()).unwrap();
    let signature = repository.signature().unwrap();
    let tree = repository
        .find_tree(repository.index().unwrap().write_tree().unwrap())
        .unwrap();
    let other = repository
        .commit(
            None,
            &signature,
            &signature,
            "Anderes Projekt\n",
            &tree,
            &[],
        )
        .unwrap()
        .to_string();

    assert_eq!(git.merge_base(folder.path(), &first, &other).unwrap(), None);
}

#[test]
fn the_merge_commit_records_the_folder_with_the_current_branch_and_the_other_commit_as_parents() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    git.switch_branch(folder.path(), "variante").unwrap();
    fs::write(folder.path().join("variante.json"), "{}\n").unwrap();
    let variante = git.commit(folder.path(), "Variante\n").unwrap();
    git.switch_branch(folder.path(), "main").unwrap();
    fs::write(folder.path().join("main.json"), "{}\n").unwrap();
    let main = git.commit(folder.path(), "Main\n").unwrap();
    // The merged state, as the orchestrator writes it before the merge commit.
    fs::write(folder.path().join("variante.json"), "{}\n").unwrap();

    let merge = git
        .merge_commit(folder.path(), "Merge variante in main\n", &variante)
        .unwrap();

    let repository = Repository::open(folder.path()).unwrap();
    let commit = repository
        .find_commit(Oid::from_str(&merge).unwrap())
        .unwrap();
    assert_eq!(
        commit
            .parent_ids()
            .map(|id| id.to_string())
            .collect::<Vec<_>>(),
        [main, variante.clone()]
    );
    assert_eq!(commit.message(), Some("Merge variante in main\n"));
    let mut names = Vec::new();
    commit
        .tree()
        .unwrap()
        .walk(git2::TreeWalkMode::PreOrder, |_, entry| {
            names.push(entry.name().unwrap().to_string());
            git2::TreeWalkResult::Ok
        })
        .unwrap();
    names.sort();
    assert_eq!(
        names,
        [".gitignore", "main.json", "project.json", "variante.json"]
    );
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(merge));
    assert!(!git.has_working_changes(folder.path()).unwrap());
    // The other branch stays where it was.
    let variante_branch = git
        .branches(folder.path())
        .unwrap()
        .into_iter()
        .find(|branch| branch.name == "variante")
        .unwrap();
    assert_eq!(variante_branch.commit_id, Some(variante));
}

/// A new repository with an author and the first commit holding `project.json` with `{}`,
/// and the ID of that commit.
fn committed_repository() -> (TemporaryFolder, String) {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    set_author(folder.path());
    fs::write(folder.path().join("project.json"), "{}\n").unwrap();
    let first = git.commit(folder.path(), "Erster Stand\n").unwrap();
    (folder, first)
}

/// Names an author in the configuration of the repository in `folder`.
fn set_author(folder: &Path) {
    let mut config = Repository::open(folder)
        .unwrap()
        .config()
        .unwrap()
        .open_level(ConfigLevel::Local)
        .unwrap();
    config.set_str("user.name", "Erika Mustermann").unwrap();
    config
        .set_str("user.email", "erika@example.invalid")
        .unwrap();
}

/// A new empty folder in the system's temporary folder, removed on drop.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "formwerk-version-control-git-merge-{}-{}",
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
