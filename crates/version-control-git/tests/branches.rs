//! Model Branches (#360), with temporary repositories and real libgit2: the current branch,
//! the list of branches, creating one with a name checked by the rules of Git, and switching,
//! which Working Changes block; new files come along.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Repository};
use version_control::{BranchInfo, ChangedFile, VersionControl, VersionControlError};
use version_control_git::GitVersionControl;

#[test]
fn before_the_first_commit_main_is_the_current_branch_without_a_commit() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();

    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("main".to_string())
    );
    assert_eq!(
        git.branches(folder.path()).unwrap(),
        [BranchInfo {
            name: "main".to_string(),
            commit_id: None,
            is_current: true,
        }]
    );
}

#[test]
fn a_new_branch_starts_at_the_last_commit_and_the_list_is_sorted_by_name() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;

    git.create_branch(folder.path(), "variante", None).unwrap();
    git.create_branch(folder.path(), "anbau", None).unwrap();

    assert_eq!(
        git.branches(folder.path()).unwrap(),
        [
            branch("anbau", &first, false),
            branch("main", &first, true),
            branch("variante", &first, false),
        ]
    );
    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("main".to_string())
    );
}

#[test]
fn a_new_branch_can_start_at_an_older_commit() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    fs::write(folder.path().join("project.json"), "{\"name\":\"Haus\"}\n").unwrap();
    let second = git.commit(folder.path(), "Zweiter Stand\n").unwrap();

    git.create_branch(folder.path(), "frueher", Some(&first))
        .unwrap();

    assert_eq!(
        git.branches(folder.path()).unwrap(),
        [
            branch("frueher", &first, false),
            branch("main", &second, true)
        ]
    );
}

#[test]
fn switching_to_a_branch_on_the_same_commit_keeps_the_working_changes() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    fs::write(folder.path().join("project.json"), "{\"name\":\"Neu\"}\n").unwrap();

    git.create_branch(folder.path(), "variante", None).unwrap();
    git.switch_branch(folder.path(), "variante").unwrap();

    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("variante".to_string())
    );
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(first));
    assert_eq!(
        fs::read_to_string(folder.path().join("project.json")).unwrap(),
        "{\"name\":\"Neu\"}\n"
    );
    assert!(git.has_working_changes(folder.path()).unwrap());
}

#[test]
fn switching_writes_the_state_of_the_other_branch_into_the_folder() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    git.switch_branch(folder.path(), "variante").unwrap();
    fs::create_dir_all(folder.path().join("objects/wall-001")).unwrap();
    fs::write(
        folder.path().join("objects/wall-001/object.json"),
        "{\"id\":\"wall-001\"}\n",
    )
    .unwrap();
    fs::write(
        folder.path().join("project.json"),
        "{\"name\":\"Variante\"}\n",
    )
    .unwrap();
    let on_variante = git.commit(folder.path(), "Wand\n").unwrap();
    // Ignored files stay as they are.
    fs::create_dir_all(folder.path().join(".cache")).unwrap();
    fs::write(folder.path().join(".cache/mesh.bin"), "x").unwrap();

    git.switch_branch(folder.path(), "main").unwrap();

    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("main".to_string())
    );
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(first.clone()));
    assert_eq!(
        fs::read_to_string(folder.path().join("project.json")).unwrap(),
        "{}\n"
    );
    assert!(!folder.path().join("objects/wall-001/object.json").exists());
    assert!(folder.path().join(".cache/mesh.bin").exists());
    assert!(!git.has_working_changes(folder.path()).unwrap());

    git.switch_branch(folder.path(), "variante").unwrap();

    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(on_variante));
    assert_eq!(
        fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap(),
        "{\"id\":\"wall-001\"}\n"
    );
    assert!(!git.has_working_changes(folder.path()).unwrap());
}

#[test]
fn working_changes_block_switching_to_a_branch_on_another_commit_and_change_nothing() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    fs::write(folder.path().join("project.json"), "{\"name\":\"Haus\"}\n").unwrap();
    git.commit(folder.path(), "Zweiter Stand\n").unwrap();
    fs::write(folder.path().join("project.json"), "{\"name\":\"Offen\"}\n").unwrap();

    let error = git.switch_branch(folder.path(), "variante").unwrap_err();

    assert_eq!(
        error,
        VersionControlError::WorkingChangesBlockSwitch {
            branch: "variante".to_string()
        }
    );
    assert_eq!(
        error.to_string(),
        "Der Branch „variante“ lässt sich nicht wechseln: Es gibt Working Changes, die nicht committet sind."
    );
    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("main".to_string())
    );
    assert_ne!(git.head_commit(folder.path()).unwrap(), Some(first));
    assert_eq!(
        fs::read_to_string(folder.path().join("project.json")).unwrap(),
        "{\"name\":\"Offen\"}\n"
    );
}

#[test]
fn the_files_of_the_working_changes_are_listed_with_whether_they_are_new() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    fs::write(folder.path().join("notes.txt"), "alt\n").unwrap();
    git.commit(folder.path(), "Notizen\n").unwrap();
    fs::write(folder.path().join("project.json"), "{\"name\":\"Offen\"}\n").unwrap();
    fs::remove_file(folder.path().join("notes.txt")).unwrap();
    fs::create_dir_all(folder.path().join("provenance/ai")).unwrap();
    fs::write(folder.path().join("provenance/ai/log.json"), "{}\n").unwrap();
    fs::create_dir_all(folder.path().join(".cache")).unwrap();
    fs::write(folder.path().join(".cache/mesh.bin"), "x").unwrap();

    assert_eq!(
        git.changed_files(folder.path()).unwrap(),
        [
            changed("notes.txt", false),
            changed("project.json", false),
            changed("provenance/ai/log.json", true),
        ]
    );
}

/// New files are no change of the last commit: they stay in the folder and come along, as
/// with `git switch`. The caller decides whether they may.
#[test]
fn a_new_file_comes_along_into_a_branch_on_another_commit() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    fs::write(folder.path().join("project.json"), "{\"name\":\"Haus\"}\n").unwrap();
    git.commit(folder.path(), "Zweiter Stand\n").unwrap();
    fs::create_dir_all(folder.path().join("provenance/ai")).unwrap();
    fs::write(
        folder.path().join("provenance/ai/log.json"),
        "{\"log\":1}\n",
    )
    .unwrap();

    git.switch_branch(folder.path(), "variante").unwrap();

    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("variante".to_string())
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("project.json")).unwrap(),
        "{}\n"
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("provenance/ai/log.json")).unwrap(),
        "{\"log\":1}\n"
    );
    assert_eq!(
        git.changed_files(folder.path()).unwrap(),
        [changed("provenance/ai/log.json", true)]
    );
}

#[test]
fn a_new_file_the_other_branch_has_as_well_blocks_the_switch_and_changes_nothing() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;
    git.create_branch(folder.path(), "variante", None).unwrap();
    git.switch_branch(folder.path(), "variante").unwrap();
    fs::write(folder.path().join("notes.txt"), "variante\n").unwrap();
    git.commit(folder.path(), "Notizen\n").unwrap();
    git.switch_branch(folder.path(), "main").unwrap();
    fs::write(folder.path().join("notes.txt"), "main\n").unwrap();

    let error = git.switch_branch(folder.path(), "variante").unwrap_err();

    assert_eq!(
        error,
        VersionControlError::WorkingChangesBlockSwitch {
            branch: "variante".to_string()
        }
    );
    assert_eq!(
        git.current_branch(folder.path()).unwrap(),
        Some("main".to_string())
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("notes.txt")).unwrap(),
        "main\n"
    );
}

#[test]
fn switching_to_an_unknown_branch_names_it() {
    let (folder, _) = committed_repository();

    let error = GitVersionControl
        .switch_branch(folder.path(), "gibtsnicht")
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "Einen Branch „gibtsnicht“ gibt es nicht."
    );
}

#[test]
fn a_branch_needs_a_first_commit() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();

    let error = git
        .create_branch(folder.path(), "variante", None)
        .unwrap_err();

    assert_eq!(error, VersionControlError::NoCommitYet);
    assert_eq!(
        error.to_string(),
        "Ein neuer Branch braucht einen ersten Model Commit."
    );
}

#[test]
fn an_existing_name_is_refused() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;

    let error = git.create_branch(folder.path(), "main", None).unwrap_err();

    assert_eq!(error.to_string(), "Einen Branch „main“ gibt es schon.");
}

#[test]
fn invalid_names_are_refused_with_a_message_for_the_ui_and_create_nothing() {
    let (folder, first) = committed_repository();
    let git = GitVersionControl;

    for (name, reason) in [
        ("", "Der Name ist leer."),
        (
            "variante ",
            "Der Name darf nicht mit einem Leerzeichen enden.",
        ),
        (
            " variante",
            "Der Name darf nicht mit einem Leerzeichen beginnen.",
        ),
        (
            "neue variante",
            "Der Name darf keine Leerzeichen enthalten.",
        ),
        ("a..b", "Der Name darf nicht „..“ enthalten."),
        ("a~1", "Der Name darf das Zeichen „~“ nicht enthalten."),
        ("a^", "Der Name darf das Zeichen „^“ nicht enthalten."),
        ("a:b", "Der Name darf das Zeichen „:“ nicht enthalten."),
        ("wozu?", "Der Name darf das Zeichen „?“ nicht enthalten."),
        ("a*", "Der Name darf das Zeichen „*“ nicht enthalten."),
        ("a[1]", "Der Name darf das Zeichen „[“ nicht enthalten."),
        ("a\\b", "Der Name darf das Zeichen „\\“ nicht enthalten."),
        ("-variante", "Der Name darf nicht mit „-“ beginnen."),
        ("variante.", "Der Name darf nicht mit „.“ enden."),
        ("variante/", "Der Name darf nicht mit „/“ enden."),
        ("/variante", "Der Name darf nicht mit „/“ beginnen."),
        ("a//b", "Der Name darf nicht „//“ enthalten."),
        (".variante", "Kein Teil des Namens darf mit „.“ beginnen."),
        ("a/.b", "Kein Teil des Namens darf mit „.“ beginnen."),
        (
            "variante.lock",
            "Kein Teil des Namens darf mit „.lock“ enden.",
        ),
        ("a@{1}", "Der Name darf nicht „@{“ enthalten."),
        ("@", "Der Name darf nicht nur „@“ sein."),
        ("HEAD", "„HEAD“ ist als Name eines Branch nicht erlaubt."),
    ] {
        let error = git.create_branch(folder.path(), name, None).unwrap_err();
        assert_eq!(
            error,
            VersionControlError::BranchName {
                name: name.to_string(),
                reason: reason.to_string(),
            },
            "{name:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("„{name}“ ist kein gültiger Name für einen Branch: {reason}")
        );
    }
    assert_eq!(
        git.branches(folder.path()).unwrap(),
        [branch("main", &first, true)]
    );
}

#[test]
fn names_with_slashes_umlauts_and_dashes_are_valid() {
    let (folder, _) = committed_repository();
    let git = GitVersionControl;

    for name in ["feature/küche", "variante-2", "Ä_ü.1"] {
        git.create_branch(folder.path(), name, None).unwrap();
    }

    let names = git
        .branches(folder.path())
        .unwrap()
        .into_iter()
        .map(|branch| branch.name)
        .collect::<Vec<_>>();
    assert_eq!(names, ["feature/küche", "main", "variante-2", "Ä_ü.1"]);
}

fn branch(name: &str, commit_id: &str, is_current: bool) -> BranchInfo {
    BranchInfo {
        name: name.to_string(),
        commit_id: Some(commit_id.to_string()),
        is_current,
    }
}

/// A new repository with an author and the first commit holding `project.json` with `{}`,
/// and the ID of that commit.
fn changed(path: &str, new: bool) -> ChangedFile {
    ChangedFile {
        path: path.to_string(),
        new,
    }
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
            "formwerk-version-control-git-branches-{}-{}",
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
