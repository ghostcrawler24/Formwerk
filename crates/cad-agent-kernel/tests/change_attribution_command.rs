use std::process::Command;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn summarize_command_prints_only_the_header_for_identical_snapshots() {
    let fixture = ProjectFixture::new();
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("summarize")
        .arg(fixture.path())
        .arg(fixture.path())
        .output()
        .expect("summarize command should run");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&output.stdout), "Change Summary\n");
    assert!(output.stderr.is_empty());
}

#[test]
fn summarize_command_succeeds_and_prints_invalid_storeys_and_warning_references() {
    let before = ProjectFixture::new();
    let after = ProjectFixture::new();
    let storeys = r#"{
        "recordSchemaVersion": 1, "type": "storeyCollection",
        "storeys": [
            {"id":"storey-ground", "name":"Ground", "elevation":0},
            {"id":"storey-upper", "name":"Upper", "elevation":3}
        ]
    }"#;
    before.write("storeys.json", storeys);
    after.write(
        "storeys.json",
        storeys
            .replace("\"recordSchemaVersion\": 1", "\"recordSchemaVersion\": 2")
            .replace("Upper", "Upper Revised")
            .replace("Ground", "Ground Revised"),
    );
    for fixture in [&before, &after] {
        fixture.write(
            "views/view-ground-plan/view.json",
            include_str!(
                "../../../fixtures/valid-view-documentation/views/view-ground-plan/view.json"
            ),
        );
        fixture.write(
            "views/view-upper/view.json",
            r#"{"id":"view-upper","recordSchemaVersion":1,"type":"view","viewType":"floorPlan","name":"Upper","storeyRef":"storey-upper"}"#,
        );
    }
    after.write(
        "views/view-ground-plan/annotations/annotation-stale-wall-note.json",
        include_str!("../../../fixtures/stale-documentation-warning/views/view-ground-plan/annotations/annotation-stale-wall-note.json"),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("summarize")
        .arg(before.path())
        .arg(after.path())
        .output()
        .expect("summarize command should run");

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!(
            "Change Summary\n",
            "- Updated Storey storey-ground\n",
            "  status: invalid\n",
            "  parameter: name: \"Ground\" -> \"Ground Revised\"\n",
            "  records: storeys.json -> storeys.json\n",
            "- Updated Storey storey-upper\n",
            "  status: invalid\n",
            "  parameter: name: \"Upper\" -> \"Upper Revised\"\n",
            "  records: storeys.json -> storeys.json\n",
            "- Created Annotation Object annotation-stale-wall-note in View view-ground-plan\n",
            "  status: valid\n",
            "  warning: views/view-ground-plan/annotations/annotation-stale-wall-note.json: annotation annotation-stale-wall-note is stale: related 3D Object wall-001 changed\n",
            "  records: <none> -> views/view-ground-plan/annotations/annotation-stale-wall-note.json\n",
        )
    );
    assert!(output.stderr.is_empty());
}
