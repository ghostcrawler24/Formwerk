use std::path::Path;

use project_kernel::{ValidationSeverity, load_project, validate_project};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn identity_mismatch_fixture() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write(
        "assets/stable-asset-folder/asset.json",
        r#"{"id":"asset-record-id","recordSchemaVersion":1,"type":"importedAsset","name":"Identity fixture asset"}"#,
    );
    fixture.write(
        "objects/stable-block-folder/object.json",
        r#"{"id":"block-record-id","recordSchemaVersion":1,"type":"wall","role":"block","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"axis":[[0,1,0],[4,1,0]]},"parameters":{"height":2.8,"thickness":0.24}}"#,
    );
    fixture.write(
        "objects/wall-001/stable-subblock-filename.json",
        r#"{"id":"subblock-record-id","recordSchemaVersion":1,"type":"window","role":"subblock","layerRef":"layer-001","references":{"hostRef":"wall-001"},"placement":{"coordinateFrame":"host"},"parameters":{"opening":{"centerDistanceAlongHost":2,"width":1,"height":1},"sillHeight":1}}"#,
    );
    fixture.write(
        "views/stable-view-folder/view.json",
        r#"{"id":"view-record-id","recordSchemaVersion":1,"type":"view","viewType":"plan","dependencies":{"objectRefs":["wall-001"]}}"#,
    );
    fixture.write(
        "views/stable-view-folder/annotations/stable-annotation-filename.json",
        r#"{"id":"annotation-record-id","recordSchemaVersion":1,"type":"annotationObject","annotationType":"dimension","references":{"viewRef":"view-record-id","relatedObjectRef":"wall-001"},"status":{"state":"current"}}"#,
    );
    fixture.write(
        "views/stable-view-folder/overrides/stable-override-filename.json",
        r#"{"id":"override-record-id","recordSchemaVersion":1,"type":"viewOverride","overrideType":"graphical","references":{"viewRef":"view-record-id","targetObjectRef":"wall-001"},"status":{"state":"current"}}"#,
    );
    fixture
}

#[test]
fn validation_preserves_project_record_identity_diagnostics() {
    let fixture = identity_mismatch_fixture();
    let snapshot = load_project(fixture.path()).expect("identity fixture should load");
    let report = validate_project(&snapshot);

    use ValidationSeverity::Error;
    assert_eq!(
        report
            .diagnostics()
            .iter()
            .map(|diagnostic| (
                diagnostic.severity(),
                diagnostic.path(),
                diagnostic.project_entity_id(),
                diagnostic.message(),
            ))
            .collect::<Vec<_>>(),
        [
            (
                Error,
                Some(Path::new("assets/stable-asset-folder/asset.json")),
                Some("asset-record-id"),
                "Asset id asset-record-id must match its stable asset folder",
            ),
            (
                Error,
                Some(Path::new("objects/stable-block-folder/object.json")),
                Some("block-record-id"),
                "3D Object id block-record-id must match its stable object folder",
            ),
            (
                Error,
                Some(Path::new("objects/wall-001/stable-subblock-filename.json")),
                Some("subblock-record-id"),
                "3D Object id subblock-record-id must match its stable object record filename",
            ),
            (
                Error,
                Some(Path::new("views/stable-view-folder/view.json")),
                Some("view-record-id"),
                "View id view-record-id must match its stable view folder",
            ),
            (
                Error,
                Some(Path::new(
                    "views/stable-view-folder/annotations/stable-annotation-filename.json",
                )),
                Some("annotation-record-id"),
                "Annotation Object id annotation-record-id must match its stable record filename",
            ),
            (
                Error,
                Some(Path::new(
                    "views/stable-view-folder/overrides/stable-override-filename.json",
                )),
                Some("override-record-id"),
                "View Override id override-record-id must match its stable record filename",
            ),
        ]
    );
}
