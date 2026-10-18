use project_kernel::{ProjectKernelError, missing_required_records};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn missing_required_records_names_every_absent_record_in_validation_order() {
    let empty = ProjectFixture::empty_folder("Notizen");
    let only_storeys = ProjectFixture::empty_folder("Notizen");
    only_storeys.write("storeys.json", "{}");
    let only_project = ProjectFixture::empty_folder("Notizen");
    only_project.write("project.json", "{}");

    for (fixture, missing) in [
        (&empty, &["project.json", "storeys.json"][..]),
        (&only_storeys, &["project.json"][..]),
        (&only_project, &["storeys.json"][..]),
    ] {
        assert_eq!(
            missing_required_records(fixture.path()).expect("folder should be readable"),
            missing
        );
    }
}

#[test]
fn required_records_count_as_present_even_if_they_are_invalid() {
    // Whether a record is valid is up to validation; a folder with both records is a
    // Formwerk project with Validation Errors.
    let fixture = ProjectFixture::empty_project();
    fixture.write("project.json", "{ broken");

    assert_eq!(
        missing_required_records(fixture.path()).unwrap(),
        Vec::<&str>::new()
    );
}

#[test]
fn missing_required_records_reports_a_missing_folder() {
    let fixture = ProjectFixture::empty_folder("Notizen");
    let missing_folder = fixture.path().join("gelöscht");

    match missing_required_records(&missing_folder) {
        Err(ProjectKernelError::ReadPath { path, source }) => {
            assert_eq!(path, missing_folder);
            assert_eq!(source.kind(), std::io::ErrorKind::NotFound);
        }
        other => panic!("expected a read error, got {other:?}"),
    }
}
