//! „Nach Kriterien auswählen“ along the chain of hosts (ADR 0022, #640) at Seam A (ADR 0001):
//! a component at any depth stands on the Storey of its topmost Block, `block` names that
//! Block and `host` the one it sits in directly.

use std::path::Path;

use project_kernel::{Criterion, HostChain, ProjectSnapshot, load_project, select_by_criteria};
use serde_json::{Value, json};

/// The wall `wall-001` on `storey-ground` with the window `window-001`, in that the Freiform
/// `freeform-001` and in that `freeform-002`.
fn nested() -> ProjectSnapshot {
    let folder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-wall-nested-subblocks");
    load_project(folder).expect("fixture should load")
}

fn selected(field: &str, operator: &str, value: Value) -> Vec<String> {
    let criterion = Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    };
    select_by_criteria(&nested(), &[criterion], None).expect("the criterion should be valid")
}

const ALL: [&str; 4] = ["freeform-001", "freeform-002", "wall-001", "window-001"];

#[test]
fn a_component_at_any_depth_stands_on_the_storey_of_its_topmost_block() {
    assert_eq!(selected("storey", "is", json!("storey-ground")), ALL);
    assert_eq!(
        select_by_criteria(&nested(), &[], Some("storey-ground")).unwrap(),
        ALL
    );

    let snapshot = nested();
    for object in snapshot.objects() {
        assert_eq!(
            HostChain::of(&snapshot, object).base_storey(),
            Some("storey-ground"),
            "{}",
            object.id()
        );
    }
}

#[test]
fn the_block_selects_the_block_and_all_that_sits_in_it_at_any_depth() {
    assert_eq!(selected("block", "is", json!("wall-001")), ALL);
    assert_eq!(
        selected("block", "isNot", json!("wall-001")),
        Vec::<String>::new()
    );
    // A Subblock is nobody's Block, and an ID that does not exist hits nothing.
    for id in ["window-001", "wall-009"] {
        assert_eq!(selected("block", "is", json!(id)), Vec::<String>::new());
    }
    assert_eq!(selected("block", "is", json!(null)), Vec::<String>::new());
}

#[test]
fn the_host_is_the_component_it_sits_in_directly() {
    assert_eq!(selected("host", "is", json!("wall-001")), ["window-001"]);
    assert_eq!(
        selected("host", "is", json!("window-001")),
        ["freeform-001"]
    );
    assert_eq!(selected("host", "is", json!(null)), ["wall-001"]);
}

#[test]
fn the_block_has_only_is_and_is_not_and_an_id_or_null_as_its_value() {
    let reason = |operator: &str, value: Value| {
        let criterion = Criterion {
            field: "block".to_string(),
            operator: operator.to_string(),
            value,
        };
        select_by_criteria(&nested(), &[criterion], None)
            .expect_err("the criterion should be invalid")
            .to_string()
    };
    assert!(
        reason("contains", json!("wall"))
            .contains("the field \"block\" has no operator \"contains\"; it has is, isNot")
    );
    assert!(
        reason("is", json!(1)).contains("the value of \"block\" needs to be an ID or null, not 1")
    );
}
