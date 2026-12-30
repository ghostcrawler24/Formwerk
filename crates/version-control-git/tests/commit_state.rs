//! The last commit and the state of a commit (#357), with temporary repositories and real
//! libgit2: what the Working Changes compare the project folder with.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use git2::{ConfigLevel, Repository};
use version_control::VersionControl;
use version_control_git::GitVersionControl;

#[test]
fn the_last_commit_is_none_before_the_first_commit_and_then_the_new_one() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    set_author(folder.path());

    assert_eq!(git.head_commit(folder.path()).unwrap(), None);

    fs::write(folder.path().join("project.json"), "{}\n").unwrap();
    let first = git.commit(folder.path(), "Erster Stand\n").unwrap();
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(first.clone()));

    fs::write(folder.path().join("project.json"), "{\"name\":\"Haus\"}\n").unwrap();
    let second = git.commit(folder.path(), "Zweiter Stand\n").unwrap();
    assert_ne!(first, second);
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(second));
}

#[test]
fn the_state_of_a_commit_is_written_to_a_folder_without_touching_the_project_folder() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    set_author(folder.path());
    fs::create_dir_all(folder.path().join("objects/wall-001")).unwrap();
    fs::write(folder.path().join("project.json"), "{}\n").unwrap();
    fs::write(
        folder.path().join("objects/wall-001/object.json"),
        "{\"id\":\"wall-001\"}\n",
    )
    .unwrap();
    let commit = git.commit(folder.path(), "Erste Wand\n").unwrap();
    // Working Changes after the commit stay out of its state and stay in the folder.
    fs::write(
        folder.path().join("objects/wall-001/object.json"),
        "{\"id\":\"wall-001\",\"name\":\"Neu\"}\n",
    )
    .unwrap();
    let target = folder.path().join(".cache/commits").join(&commit);

    git.write_commit_to(folder.path(), &commit, &target)
        .unwrap();

    assert_eq!(
        files(&target),
        [
            (".gitignore".to_string(), ".cache/\n".to_string()),
            (
                "objects/wall-001/object.json".to_string(),
                "{\"id\":\"wall-001\"}\n".to_string()
            ),
            ("project.json".to_string(), "{}\n".to_string()),
        ]
    );
    assert_eq!(
        fs::read_to_string(folder.path().join("objects/wall-001/object.json")).unwrap(),
        "{\"id\":\"wall-001\",\"name\":\"Neu\"}\n"
    );
    assert!(git.has_working_changes(folder.path()).unwrap());
    assert_eq!(git.head_commit(folder.path()).unwrap(), Some(commit));
}

/// The files of the commit that differ from `files`, each with its bytes in the commit, without
/// the text files.
fn differences(
    folder: &TemporaryFolder,
    commit: &str,
    files: &[(&str, &str)],
) -> Vec<(String, Option<String>)> {
    let files: Vec<(String, &[u8])> = files
        .iter()
        .map(|(path, text)| (path.to_string(), text.as_bytes()))
        .collect();
    GitVersionControl
        .differences_of_commit(folder.path(), commit, &files, &|path| {
            !path.ends_with(".txt") && path != ".gitignore"
        })
        .unwrap()
        .into_iter()
        .map(|file| {
            let text = file.content.map(|bytes| String::from_utf8(bytes).unwrap());
            (file.path, text)
        })
        .collect()
}

#[test]
fn a_commit_differs_from_files_where_one_is_changed_new_or_missing() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    set_author(folder.path());
    // Git sorts a folder as if its name ended in `/`: `a.json` comes before the folder `a`.
    let files = [
        ("a.json", "1"),
        ("a/b.json", "2"),
        ("a/c/d.json", "3"),
        ("a0.json", "4"),
        ("only/text.json", "5"),
    ];
    for (path, text) in files
        .iter()
        .chain(&[("notiz.txt", "x"), ("only/notiz.txt", "x")])
    {
        let path = folder.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let commit = git.commit(folder.path(), "Stand\n").unwrap();
    // The project folder does not count.
    fs::write(folder.path().join("a.json"), "neu").unwrap();

    assert_eq!(differences(&folder, &commit, &files), []);

    let text = |path: &str, text: &str| (path.to_string(), Some(text.to_string()));
    let missing = |path: &str| (path.to_string(), None);
    let others = [
        ("a.json", "1"),
        ("a/b.json", "geändert"),
        ("a/x/y.json", "nicht im Commit"),
        ("a0.json/z.json", "ein Ordner statt der Datei"),
        ("only/text.json", "5"),
        ("z.json", "nicht im Commit"),
    ];
    assert_eq!(
        differences(&folder, &commit, &others),
        [
            text("a/b.json", "2"),
            text("a/c/d.json", "3"),
            missing("a/x/y.json"),
            text("a0.json", "4"),
            missing("a0.json/z.json"),
            missing("z.json"),
        ]
    );
    assert_eq!(differences(&folder, &commit, &[]).len(), files.len());
}

#[test]
fn a_commit_has_the_line_ends_git_recorded_not_those_of_the_file() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    set_author(folder.path());
    let repository = Repository::open(folder.path()).unwrap();
    let mut config = repository.config().unwrap();
    config.set_str("core.autocrlf", "true").unwrap();
    fs::write(folder.path().join("project.json"), "{}\r\n").unwrap();
    let commit = git.commit(folder.path(), "Stand\n").unwrap();

    assert_eq!(
        differences(&folder, &commit, &[("project.json", "{}\r\n")]),
        [("project.json".to_string(), Some("{}\n".to_string()))]
    );
    assert_eq!(
        differences(&folder, &commit, &[("project.json", "{}\n")]),
        []
    );
}

#[test]
fn an_unknown_commit_is_an_error_that_names_it() {
    let folder = TemporaryFolder::new();
    let git = GitVersionControl;
    git.ensure_repository(folder.path()).unwrap();
    let unknown = "0123456789abcdef0123456789abcdef01234567";

    let error = git
        .write_commit_to(folder.path(), unknown, &folder.path().join(".cache/x"))
        .unwrap_err();

    assert!(error.to_string().contains(unknown), "{error}");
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

/// Every file below `root` with its text, by path joined with `/`, sorted.
fn files(root: &Path) -> Vec<(String, String)> {
    fn collect(root: &Path, current: &Path, files: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(current).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                collect(root, &path, files);
            } else {
                let relative = path
                    .strip_prefix(root)
                    .unwrap()
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                files.push((relative, fs::read_to_string(&path).unwrap()));
            }
        }
    }
    let mut found = Vec::new();
    collect(root, root, &mut found);
    found.sort();
    found
}

/// A new empty folder in the system's temporary folder, removed on drop.
struct TemporaryFolder(PathBuf);

impl TemporaryFolder {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "formwerk-version-control-git-{}-{}",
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
