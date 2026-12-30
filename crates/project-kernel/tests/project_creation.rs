use project_kernel::{
    ProjectKernelError, ValidationStatus, create_project, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// `project.json` of a new project in the folder `Musterhaus` with the ID `id`.
fn musterhaus_project_record(id: &str) -> String {
    format!(
        r#"{{
  "id": "{id}",
  "recordSchemaVersion": 1,
  "type": "formwerkProject",
  "name": "Musterhaus"
}}
"#
    )
}

/// The part of a project ID before its random ending; panics if the ending is not `-` and six
/// lower-case hex digits.
fn without_ending(id: &str) -> &str {
    let (name, ending) = id.rsplit_once('-').expect("an ID with an ending");
    let is_hex = |digit: u8| matches!(digit, b'0'..=b'9' | b'a'..=b'f');
    assert!(ending.len() == 6 && ending.bytes().all(is_hex), "{id}");
    name
}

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

    let snapshot =
        create_project(fixture.path()).expect("project should be created in an empty folder");

    let id = snapshot.project_metadata().unwrap().id().to_string();
    assert_eq!(without_ending(&id), "project-musterhaus");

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
            ("project.json", musterhaus_project_record(&id)),
            ("storeys.json", NEW_STOREYS_RECORD.to_string()),
            ("views/view-001/view.json", NEW_VIEW_RECORD.to_string()),
        ]
        .map(|(path, text)| (path.to_string(), text))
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
fn project_id_is_the_lower_case_folder_name_with_transliterated_umlauts_and_a_random_ending() {
    let cases = [
        ("Haus Müller", "project-haus-mueller"),
        ("Straße 12", "project-strasse-12"),
        ("ÄÖÜ-Büro", "project-aeoeue-buero"),
        ("Büro (alt) – 2. OG", "project-buero-alt-2-og"),
        // Decomposed umlaut, as macOS may store folder names.
        ("Mu\u{308}ller", "project-mueller"),
        // Without a character an ID can take.
        ("家 (–)", "project"),
    ];

    for (folder_name, expected_name) in cases {
        let fixture = ProjectFixture::empty_folder(folder_name);

        let snapshot = create_project(fixture.path()).expect("project should be created");

        let project = snapshot.project_metadata().expect("project.json is loaded");
        assert_eq!(
            (without_ending(project.id()), project.name()),
            (expected_name, folder_name),
            "{folder_name}"
        );
        assert_eq!(
            validate_project(&snapshot).status(),
            ValidationStatus::Valid,
            "{folder_name}"
        );
    }
}

#[test]
fn two_new_projects_in_folders_of_the_same_name_have_different_ids() {
    let ids = [(); 2].map(|()| {
        let fixture = ProjectFixture::empty_folder("Haus");
        let snapshot = create_project(fixture.path()).expect("project should be created");
        snapshot.project_metadata().unwrap().id().to_string()
    });

    assert_eq!(
        ids.each_ref().map(|id| without_ending(id)),
        ["project-haus"; 2]
    );
    assert_ne!(ids[0], ids[1]);
}
