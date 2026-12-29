use project_kernel::{
    ProjectKernelError, ValidationStatus, create_project, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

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
      "elevation": 0.0,
      "height": 3.0
    }
  ]
}
"#;

/// The floor plan View of the Storey (#577).
const NEW_VIEW_RECORD: &str = r#"{
  "id": "view-001",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Erdgeschoss",
  "storeyRef": "storey-ground"
}
"#;

#[test]
fn creating_a_project_in_an_empty_folder_writes_project_and_storeys_byte_for_byte() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");

    create_project(fixture.path()).expect("project should be created in an empty folder");

    // The standard set under cad/ and id-counters.json: see cad_attributes.rs; branch-codes.json:
    // see branch_codes.rs.
    assert_eq!(
        fixture
            .files()
            .into_iter()
            .filter(|(path, _)| {
                !path.starts_with("cad/")
                    && path != "id-counters.json"
                    && path != "branch-codes.json"
            })
            .collect::<Vec<_>>(),
        [
            ("project.json", MUSTERHAUS_PROJECT_RECORD),
            ("storeys.json", NEW_STOREYS_RECORD),
            ("views/view-001/view.json", NEW_VIEW_RECORD),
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
        let before = fixture.files();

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
        assert_eq!(fixture.files(), before, "{relative_path}");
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
