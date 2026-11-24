//! The history of the project folder (#362), with temporary repositories and real libgit2:
//! commits in topological order with their parents, the title, description and warnings read
//! from the message, the names of the branches at their commits, and pages. The merge commit
//! with two parents is made by hand with libgit2, as Merge (#363) comes later.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Repository};
use version_control::{CommitInfo, VersionControl};
use version_control_git::GitVersionControl;

#[test]
fn before_the_first_commit_the_history_is_empty() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();

    assert_eq!(git.history(folder.path(), 0, 10).unwrap(), []);
}

#[test]
fn a_linear_history_lists_the_newest_commit_first_with_its_parent_and_author() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    let second = commit_file(&folder, "Zweiter Stand\n");

    let history = git.history(folder.path(), 0, 10).unwrap();

    assert_eq!(
        history
            .iter()
            .map(|commit| (commit.id.clone(), commit.parents.clone()))
            .collect::<Vec<_>>(),
        [
            (second.clone(), vec![first.clone()]),
            (first.clone(), vec![])
        ]
    );
    assert_eq!(history[0].title, "Zweiter Stand");
    assert_eq!(history[0].author, "Erika Mustermann");
    assert!(history[0].time > 1_600_000_000);
    assert_eq!(history[0].branches, ["main"]);
    assert!(history[1].branches.is_empty());
}

#[test]
fn title_description_and_warnings_come_from_the_message() {
    let (folder, _) = committed_repository();
    let with_everything = commit_file(
        &folder,
        "Wand gezeichnet\n\nErste Fassung.\n\nMit zwei Absätzen.\n\nWarnungen:\n- wall-001: zu niedrig\n- Hinweis ohne Bauteil\n",
    );
    let only_warnings = commit_file(&folder, "Nur Warnung\n\nWarnungen:\n- wall-002: schmal\n");
    let only_title = commit_file(&folder, "Nur Titel");

    let history = GitVersionControl.history(folder.path(), 0, 10).unwrap();
    let find = |id: &str| history.iter().find(|commit| commit.id == id).unwrap();

    let commit = find(&with_everything);
    assert_eq!(commit.title, "Wand gezeichnet");
    assert_eq!(commit.description, "Erste Fassung.\n\nMit zwei Absätzen.");
    assert_eq!(
        commit.warnings,
        ["wall-001: zu niedrig", "Hinweis ohne Bauteil"]
    );
    let commit = find(&only_warnings);
    assert_eq!(commit.description, "");
    assert_eq!(commit.warnings, ["wall-002: schmal"]);
    let commit = find(&only_title);
    assert_eq!(
        (commit.title.as_str(), commit.description.as_str()),
        ("Nur Titel", "")
    );
    assert!(commit.warnings.is_empty());
}

#[test]
fn a_fork_lists_the_commits_of_both_branches_before_their_common_parent() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    let on_main = commit_file(&folder, "Auf main\n");
    git.switch_branch(folder.path(), "variante").unwrap();
    let on_variante = commit_file(&folder, "Auf variante\n");

    let history = git.history(folder.path(), 0, 10).unwrap();

    let position = |id: &str| history.iter().position(|commit| commit.id == id).unwrap();
    assert_eq!(history.len(), 3);
    assert_eq!(position(&first), 2);
    assert_eq!(history[position(&on_main)].branches, ["main"]);
    assert_eq!(history[position(&on_variante)].branches, ["variante"]);
    assert_eq!(history[position(&on_variante)].parents, [first]);
}

#[test]
fn a_merge_commit_has_two_parents_and_comes_before_both() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    let on_main = commit_file(&folder, "Auf main\n");
    git.switch_branch(folder.path(), "variante").unwrap();
    let on_variante = commit_file(&folder, "Auf variante\n");
    git.switch_branch(folder.path(), "main").unwrap();
    let merge = merge_commit(&folder, &on_main, &on_variante, "Merge variante in main\n");

    let history = git.history(folder.path(), 0, 10).unwrap();

    assert_eq!(history.len(), 4);
    assert_eq!(history[0].id, merge);
    assert_eq!(history[0].parents, [on_main, on_variante.clone()]);
    assert_eq!(history[0].branches, ["main"]);
    assert_eq!(history[3].id, first);
    let on_variante_row = history
        .iter()
        .find(|commit| commit.id == on_variante)
        .unwrap();
    assert_eq!(on_variante_row.branches, ["variante"]);
}

#[test]
fn pages_continue_where_the_previous_one_ended() {
    let (folder, first) = committed_repository();
    let mut expected = vec![first];
    for number in 2..=5 {
        expected.insert(0, commit_file(&folder, &format!("Stand {number}\n")));
    }
    let git = GitVersionControl;
    let ids = |commits: Vec<CommitInfo>| {
        commits
            .into_iter()
            .map(|commit| commit.id)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        ids(git.history(folder.path(), 0, 2).unwrap()),
        expected[0..2]
    );
    assert_eq!(
        ids(git.history(folder.path(), 2, 2).unwrap()),
        expected[2..4]
    );
    assert_eq!(
        ids(git.history(folder.path(), 4, 2).unwrap()),
        expected[4..]
    );
    assert_eq!(git.history(folder.path(), 5, 2).unwrap(), []);
}

#[test]
fn a_branch_can_start_at_a_commit_of_the_history() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    commit_file(&folder, "Zweiter Stand\n");

    git.create_branch(folder.path(), "frueher", Some(&first))
        .unwrap();

    let history = git.history(folder.path(), 0, 10).unwrap();
    assert_eq!(history[1].id, first);
    assert_eq!(history[1].branches, ["frueher"]);
}

/// Git keeps the time of a commit in whole seconds: commits on branches of their own made in
/// the same second still come in one order, the same at every call (#453).
#[test]
fn commits_of_the_same_second_on_several_branches_keep_one_order() {
    let (folder, first) = committed_repository();
    for name in ["dach", "keller", "garage", "anbau", "erker", "wintergarten"] {
        commit_on_branch_at(&folder, &first, name, 2_000_000_000);
    }
    let git = GitVersionControl;
    let ids = || {
        git.history(folder.path(), 0, 10)
            .unwrap()
            .into_iter()
            .map(|commit| commit.id)
            .collect::<Vec<_>>()
    };

    let order = ids();

    assert_eq!(order.len(), 7);
    assert_eq!(order[6], first);
    for _ in 0..20 {
        assert_eq!(ids(), order);
    }
}

/// Makes a commit with the tree of `parent` on top of it as the new branch `name`, made by
/// hand with libgit2, its author and committer signing at `seconds` since 1970.
fn commit_on_branch_at(folder: &TemporaryFolder, parent: &str, name: &str, seconds: i64) {
    let repository = Repository::open(folder.path()).unwrap();
    let parent = repository
        .find_commit(git2::Oid::from_str(parent).unwrap())
        .unwrap();
    let signature = git2::Signature::new(
        "Erika Mustermann",
        "erika@example.invalid",
        &git2::Time::new(seconds, 0),
    )
    .unwrap();
    repository
        .commit(
            Some(&format!("refs/heads/{name}")),
            &signature,
            &signature,
            &format!("Auf {name}\n"),
            &parent.tree().unwrap(),
            &[&parent],
        )
        .unwrap();
}

/// Makes a commit on the current branch with a changed `project.json`.
fn commit_file(folder: &TemporaryFolder, message: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    fs::write(
        folder.path().join("project.json"),
        format!("{{\"n\":{}}}\n", NEXT.fetch_add(1, Ordering::Relaxed)),
    )
    .unwrap();
    GitVersionControl.commit(folder.path(), message).unwrap()
}

/// A merge commit with two parents on the current branch, made by hand with libgit2: the
/// tree of the first parent, the second parent as the second one.
fn merge_commit(folder: &TemporaryFolder, first: &str, second: &str, message: &str) -> String {
    let repository = Repository::open(folder.path()).unwrap();
    let first = repository
        .find_commit(git2::Oid::from_str(first).unwrap())
        .unwrap();
    let second = repository
        .find_commit(git2::Oid::from_str(second).unwrap())
        .unwrap();
    let author = repository.signature().unwrap();
    repository
        .commit(
            Some("HEAD"),
            &author,
            &author,
            message,
            &first.tree().unwrap(),
            &[&first, &second],
        )
        .unwrap()
        .to_string()
}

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
            "formwerk-version-control-git-history-{}-{}",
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
