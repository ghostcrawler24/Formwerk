//! Das alte Format der Decke (US 78, ADR 0013) at Seam A (ADR 0001): a slab with the old
//! rectangle `parameters.size` and no `placement.outline` reads as an outline from the origin;
//! every change that edits it writes it as `placement.outline` and drops `size`, and
//! „CAD-Attribute ergänzen“ does so for every such slab at once.

use project_kernel::{
    ChangeStatus, NewSlabCutout, ObjectTransform, OutlineOperation, OutlinePoint, OutlineRing,
    ProjectChange, SlabOutlineEdit, Transformation, ValidationSeverity, apply_change,
    load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A project with the slab `slab-001` of 0.25 m in the old format, 5 × 2 m from the origin.
fn project_with_an_old_slab() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    write_old_slab(&fixture, "slab-001");
    fixture
}

/// The slab `id` of 0.25 m in the old format, 5 × 2 m from the origin.
fn write_old_slab(fixture: &ProjectFixture, id: &str) {
    fixture.write(
        &format!("objects/{id}/object.json"),
        format!(
            r#"{{"id":"{id}","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project"}},"parameters":{{"thickness":0.25,"size":[5.0,2.0]}}}}"#
        ),
    );
}

#[track_caller]
fn accept(fixture: &ProjectFixture, change: &ProjectChange) {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

fn record(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

/// The points of `placement.outline` of the record `json` as `[x, y]`.
#[track_caller]
fn outline_points(json: &Value) -> Vec<[f64; 2]> {
    json["placement"]["outline"]
        .as_array()
        .expect("the slab has an outline")
        .iter()
        .map(|entry| {
            assert_eq!(entry["bulge"], json!(0.0));
            [
                entry["point"][0].as_f64().unwrap(),
                entry["point"][1].as_f64().unwrap(),
            ]
        })
        .collect()
}

/// The messages of the Validation Errors of `fixture`.
fn errors(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[track_caller]
fn assert_written_as_outline(fixture: &ProjectFixture, path: &str, points: &[[f64; 2]]) {
    let slab = record(fixture, path);
    assert_eq!(outline_points(&slab), points);
    assert_eq!(slab["parameters"].get("size"), None, "{slab}");
    assert_eq!(errors(fixture), Vec::<String>::new());
}

#[test]
fn moving_an_old_slab_writes_its_rectangle_as_the_outline_without_size() {
    let fixture = project_with_an_old_slab();

    accept(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["slab-001".to_string()],
            offset: [1.0, 0.5],
        },
    );

    assert_written_as_outline(
        &fixture,
        SLAB_001,
        &[[1.0, 0.5], [6.0, 0.5], [6.0, 2.5], [1.0, 2.5]],
    );
}

#[test]
fn rotating_an_old_slab_writes_its_rectangle_as_the_outline_without_size() {
    let fixture = project_with_an_old_slab();

    accept(
        &fixture,
        &ProjectChange::TransformObjects(ObjectTransform {
            entity_ids: vec!["slab-001".to_string()],
            transformation: Transformation::Rotate {
                centre: [0.0, 0.0],
                angle: 90.0,
            },
            copies: 0,
        }),
    );

    assert_written_as_outline(
        &fixture,
        SLAB_001,
        &[[0.0, 0.0], [0.0, 5.0], [-2.0, 5.0], [-2.0, 0.0]],
    );
}

#[test]
fn moving_a_point_of_an_old_slab_writes_its_rectangle_as_the_outline_without_size() {
    let fixture = project_with_an_old_slab();

    accept(
        &fixture,
        &ProjectChange::EditSlabOutline(SlabOutlineEdit {
            slab_id: "slab-001".to_string(),
            ring: OutlineRing::Outline,
            operation: OutlineOperation::MovePoint {
                index: 2,
                to: [6.0, 3.0],
            },
        }),
    );

    assert_written_as_outline(
        &fixture,
        SLAB_001,
        &[[0.0, 0.0], [5.0, 0.0], [6.0, 3.0], [0.0, 2.0]],
    );
}

#[test]
fn a_cutout_in_an_old_slab_writes_its_rectangle_as_the_outline_without_size() {
    let fixture = project_with_an_old_slab();

    accept(
        &fixture,
        &ProjectChange::CreateSlabCutout(NewSlabCutout {
            slab_id: "slab-001".to_string(),
            ring: [[1.0, 0.5], [2.0, 0.5], [2.0, 1.5]]
                .map(|point| OutlinePoint {
                    point,
                    bulge: 0.0,
                    edge_angle: None,
                })
                .to_vec(),
        }),
    );

    assert_written_as_outline(
        &fixture,
        SLAB_001,
        &[[0.0, 0.0], [5.0, 0.0], [5.0, 2.0], [0.0, 2.0]],
    );
    assert_eq!(
        record(&fixture, SLAB_001)["placement"]["cutouts"]
            .as_array()
            .map(Vec::len),
        Some(1)
    );
}

#[test]
fn completing_the_cad_attributes_writes_every_old_slab_as_an_outline_and_leaves_the_rest() {
    let fixture = project_with_an_old_slab();
    write_old_slab(&fixture, "slab-002");
    fixture.write(
        "objects/slab-003/object.json",
        r#"{"id":"slab-003","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[1.0,0.0],"bulge":0.0},{"point":[1.0,1.0],"bulge":0.0}]},"parameters":{"thickness":0.25}}"#,
    );
    let untouched = std::fs::read_to_string(fixture.path().join("objects/slab-003/object.json"))
        .unwrap();

    accept(&fixture, &ProjectChange::CompleteCadAttributes);

    let rectangle = [[0.0, 0.0], [5.0, 0.0], [5.0, 2.0], [0.0, 2.0]];
    assert_written_as_outline(&fixture, SLAB_001, &rectangle);
    assert_written_as_outline(&fixture, "objects/slab-002/object.json", &rectangle);
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("objects/slab-003/object.json")).unwrap(),
        untouched
    );
}
