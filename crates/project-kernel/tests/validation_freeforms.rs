//! The Freeform (`freeform`, #552) at Seam A (ADR 0001): a kind of its own beside the Object
//! (`genericObject`), valid with its box, whose bounding box and quantities are derived; what
//! is wrong with its record is a Validation Error.

use std::path::Path;

use project_kernel::{
    ComponentKind, ProjectSnapshot, ValidationSeverity, component_module, derive_project_outputs,
    load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FREEFORM: &str =
    include_str!("../../../fixtures/valid-freeform/objects/freeform-001/object.json");

/// The Validation Errors of `snapshot`, each with the ID of its entity.
fn errors(snapshot: &ProjectSnapshot) -> Vec<(Option<String>, String)> {
    validate_project(snapshot)
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic.project_entity_id().map(str::to_string),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

/// The project of `freeform-001`, whose record `change` has changed.
fn with_freeform(change: impl FnOnce(&mut Value)) -> ProjectSnapshot {
    let mut record: Value = serde_json::from_str(FREEFORM).expect("the fixture is JSON");
    change(&mut record);
    let fixture = ProjectFixture::empty_project();
    fixture.write("objects/freeform-001/object.json", record.to_string());
    load_project(fixture.path()).expect("the project loads")
}

#[test]
fn a_freeform_is_valid_with_the_bounding_box_and_the_volume_of_its_box() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-freeform");
    let snapshot = load_project(folder).expect("fixture should load");

    let object = snapshot.first_object("freeform-001").expect("the freeform");
    assert_eq!(object.kind(), &ComponentKind::Freeform);
    assert_eq!(object.kind().display_name(), "Freiform");
    let errors = errors(&snapshot);
    assert!(errors.is_empty(), "{errors:?}");

    let outputs = derive_project_outputs(&snapshot);
    let [bounds] = outputs.bounding_geometry() else {
        panic!("one bounding box: {:?}", outputs.bounding_geometry());
    };
    assert_eq!(
        (bounds.entity_id(), bounds.object_type()),
        ("freeform-001", "freeform")
    );
    assert_eq!(bounds.bounding_box().min(), &[0.0, 0.0, 0.0]);
    assert_eq!(bounds.bounding_box().max(), &[2.0, 0.5, 0.75]);
    let [quantities] = outputs.quantity_summaries() else {
        panic!("one summary: {:?}", outputs.quantity_summaries());
    };
    assert_eq!(quantities.quantity("count"), Some(1.0));
    assert_eq!(quantities.quantity("volume"), Some(0.75));
}

#[test]
fn a_freeform_without_a_readable_size_is_a_validation_error_and_has_no_bounding_box() {
    let entity = Some("freeform-001".to_string());
    let without_parameters = with_freeform(|record| {
        record.as_object_mut().unwrap().remove("parameters");
    });
    assert_eq!(
        errors(&without_parameters),
        [(
            entity.clone(),
            "freeform freeform-001 must declare parameters".to_string()
        )]
    );

    for parameters in [
        json!({}),
        json!({ "size": [2.0, 0.5] }),
        json!({ "size": [2.0, "deep", 0.75] }),
        json!({ "size": [2.0, 0.0, 0.75] }),
        json!({ "size": [2.0, 0.5, -0.75] }),
    ] {
        let snapshot = with_freeform(|record| record["parameters"] = parameters.clone());
        assert_eq!(
            errors(&snapshot),
            [(
                entity.clone(),
                "freeform freeform-001 must declare parameters.size as width, depth and height \
                 greater than 0"
                    .to_string()
            )],
            "{parameters}"
        );
        assert!(
            derive_project_outputs(&snapshot)
                .bounding_geometry()
                .is_empty(),
            "{parameters}"
        );
    }
}

#[test]
fn a_freeform_needs_the_prefix_of_its_kind_and_a_host_as_subblock_or_a_base_storey_as_block() {
    let errors = errors(&with_freeform(|record| {
        record["id"] = json!("generic-001");
        record["role"] = json!("subblock");
    }));
    let messages: Vec<&str> = errors.iter().map(|(_, message)| message.as_str()).collect();
    assert!(
        messages.iter().any(|message| message.contains("freeform-")),
        "{messages:?}"
    );
    assert!(
        messages.contains(&"subblock generic-001 must declare references.hostRef"),
        "{messages:?}"
    );

    let without_storey = with_freeform(|record| record["references"] = json!({}));
    let messages = self::errors(&without_storey);
    assert!(
        messages
            .iter()
            .any(|(_, message)| message.contains("references.baseStorey")),
        "{messages:?}"
    );
}

/// Its nodes, and with them a parameter list, come with M11.
#[test]
fn the_module_of_the_freeform_has_only_what_a_kind_without_a_tool_needs() {
    let module = component_module(&ComponentKind::Freeform).expect("a known kind has a module");
    assert_eq!(module.id_prefix(), "freeform");
    assert_eq!(module.parameter_list(), None);
    assert!(!module.has_connections());
    assert!(module.surface_sides().is_empty());
    assert!(module.types().is_none());
}
