use std::process::Command;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

#[test]
fn duplicate_ids_exit_one_and_print_ordered_predecessors_with_entity_context() {
    let fixture = ProjectFixture::new();
    let first = r#"{"id":"wall-001","recordSchemaVersion":1,"type":"wall","role":"block","name":"First","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"axis":[[0,0,0],[4,0,0]]},"parameters":{"height":2.8,"thickness":0.24}}"#;
    fixture.write(
        "objects/wall-001/object.json",
        first.replace("First", "Last"),
    );
    fixture.write("objects/m/wall-001.json", first.replace("First", "Middle"));
    fixture.write("objects/a/wall-001.json", first);

    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("validate")
        .arg(fixture.path())
        .output()
        .expect("CLI should run");
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        concat!(
            "Validation failed.\n",
            "objects/m/wall-001.json: error: Project Entity wall-001: Project Entity ID wall-001 is already used by objects/a/wall-001.json\n",
            "objects/wall-001/object.json: error: Project Entity wall-001: Project Entity ID wall-001 is already used by objects/m/wall-001.json\n",
        )
    );
}
