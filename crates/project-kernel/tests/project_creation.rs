use std::fs;
use std::path::Path;

use project_kernel::{
    ProjectKernelError, ValidationStatus, create_project, format_project_record_path, load_project,
    validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Every file below `folder` with its contents, as paths relative to `folder` joined with `/`.
fn folder_contents(folder: &Path) -> Vec<(String, String)> {
    fn collect(root: &Path, current: &Path, contents: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(current).expect("folder should be readable") {
            let path = entry.expect("folder entry should be readable").path();
            if path.is_dir() {
                collect(root, &path, contents);
            } else {
                let relative_path = format_project_record_path(
                    path.strip_prefix(root)
                        .expect("entry lies below the folder"),
                );
                let text = fs::read_to_string(&path).expect("file should be readable as UTF-8");
                contents.push((relative_path, text));
            }
        }
    }

    let mut contents = Vec::new();
    collect(folder, folder, &mut contents);
    contents.sort();
    contents
}

/// `project.json` of a new project in the folder `Musterhaus`.
const MUSTERHAUS_PROJECT_RECORD: &str = r#"{
  "id": "project-musterhaus",
  "recordSchemaVersion": 1,
  "type": "formwerkProject",
  "name": "Musterhaus"
}
"#;

/// `storeys.json` of every new project.
const NEW_STOREYS_RECORD: &str = r#"{
  "recordSchemaVersion": 1,
  "type": "storeyCollection",
  "storeys": [
    {
      "id": "storey-ground",
      "name": "Erdgeschoss",
      "elevation": 0.0
    }
  ]
}
"#;

#[test]
fn creating_a_project_in_an_empty_folder_writes_exactly_the_two_records_byte_for_byte() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");

    create_project(fixture.path()).expect("project should be created in an empty folder");

    assert_eq!(
        folder_contents(fixture.path()),
        [
            ("project.json", MUSTERHAUS_PROJECT_RECORD),
            ("storeys.json", NEW_STOREYS_RECORD),
        ]
        .map(|(path, text)| (path.to_string(), text.to_string()))
    );

    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
    assert_eq!(report.status(), ValidationStatus::Valid);
}

#[test]
fn creating_a_project_in_a_folder_that_is_not_empty_fails_and_leaves_the_folder_unchanged() {
    let cases = [
        (
            "notizen.txt",
            "Formwerk must not mix a project with foreign files.\n",
        ),
        (
            "project.json",
            r#"{"id":"project-other","recordSchemaVersion":1,"type":"formwerkProject"}"#,
        ),
        (".git/HEAD", "ref: refs/heads/main\n"),
    ];

    for (relative_path, text) in cases {
        let fixture = ProjectFixture::empty_folder("Musterhaus");
        fixture.write(relative_path, text);
        let before = folder_contents(fixture.path());

        let error = create_project(fixture.path())
            .expect_err("a folder that is not empty should be rejected");

        assert!(
            matches!(&error, ProjectKernelError::DirectoryNotEmpty { path } if path == fixture.path()),
            "{relative_path}: {error:?}"
        );
        assert_eq!(
            error.to_string(),
            format!("{} is not an empty directory", fixture.path().display())
        );
        assert_eq!(folder_contents(fixture.path()), before, "{relative_path}");
    }
}

#[test]
fn project_id_is_the_lower_case_folder_name_with_transliterated_umlauts_and_hyphens() {
    let cases = [
        ("Haus Müller", "project-haus-mueller"),
        ("Straße 12", "project-strasse-12"),
        ("ÄÖÜ-Büro", "project-aeoeue-buero"),
        ("Büro (alt) – 2. OG", "project-buero-alt-2-og"),
        // Decomposed umlaut, as macOS may store folder names.
        ("Mu\u{308}ller", "project-mueller"),
    ];

    for (folder_name, expected_id) in cases {
        let fixture = ProjectFixture::empty_folder(folder_name);

        let snapshot = create_project(fixture.path()).expect("project should be created");

        let project = snapshot.project_metadata().expect("project.json is loaded");
        assert_eq!(
            (project.id(), project.name()),
            (expected_id, folder_name),
            "{folder_name}"
        );
        assert_eq!(
            validate_project(&snapshot).status(),
            ValidationStatus::Valid,
            "{folder_name}"
        );
    }
}
