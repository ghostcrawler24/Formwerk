//! „Nach Kriterien auswählen“ by the promoted detail a component is (`part`, #650, ADR 0022) at
//! Seam A (ADR 0001): `part is frame` hits every promoted frame and nothing else.

use std::path::Path;

use project_kernel::{
    Criterion, PartPromotion, ProjectChange, ProjectSnapshot, apply_change, load_project,
    opening_details, select_by_criteria,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn criterion(field: &str, operator: &str, value: Value) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

/// The wall `wall-001` with `window-001`, whose frame is `part-001` and whose glazing is
/// `part-002`, and `door-001`, whose leaf is `part-003`.
fn with_parts() -> (ProjectFixture, ProjectSnapshot) {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let fixture = ProjectFixture::empty_project();
    for name in ["object", "window-001", "door-001"] {
        let path = format!("objects/wall-001/{name}.json");
        let text = std::fs::read(source.join("valid-wall-hosted-opening").join(&path)).unwrap();
        fixture.write(&path, text);
    }
    for (entity_id, part) in [
        ("window-001", "frame"),
        ("window-001", "glazing"),
        ("door-001", "leaf"),
    ] {
        let promotion = PartPromotion {
            entity_id: entity_id.to_string(),
            part: part.to_string(),
        };
        apply_change(fixture.path(), &ProjectChange::PromotePart(promotion)).unwrap();
    }
    let snapshot = load_project(fixture.path()).unwrap();
    (fixture, snapshot)
}

#[test]
fn the_detail_selects_every_promoted_one_of_that_name_and_nothing_else() {
    let (_fixture, snapshot) = with_parts();
    let selected = |operator: &str, name: &str| {
        let mut ids =
            select_by_criteria(&snapshot, &[criterion("part", operator, json!(name))], None)
                .unwrap();
        ids.sort();
        ids
    };

    assert_eq!(selected("is", "frame"), ["part-001"]);
    assert_eq!(selected("is", "glazing"), ["part-002"]);
    assert_eq!(selected("is", "leaf"), ["part-003"]);
    // The door has a frame, but none of its own ID.
    assert_eq!(selected("is", "door-frame"), Vec::<String>::new());
    assert_eq!(
        selected("isNot", "frame"),
        ["door-001", "part-002", "part-003", "wall-001", "window-001"]
    );
}

#[test]
fn a_name_of_no_detail_is_an_error_that_names_them_all() {
    let (_fixture, snapshot) = with_parts();
    let reason = |operator: &str, value: Value| {
        select_by_criteria(&snapshot, &[criterion("part", operator, value)], None)
            .expect_err("the criterion should be invalid")
            .to_string()
    };

    for value in [json!("Rahmen"), json!(null)] {
        let reason = reason("is", value.clone());
        assert!(
            reason.contains(&format!(
                "the value of \"part\" needs to be frame, glazing, sill-interior, sill-exterior, \
                 door-frame or leaf, not {value}"
            )),
            "{reason}"
        );
    }
    assert!(
        reason("contains", json!("frame"))
            .contains("the field \"part\" has no operator \"contains\"; it has is, isNot")
    );
    for detail in opening_details() {
        select_by_criteria(
            &snapshot,
            &[criterion("part", "is", json!(detail.name()))],
            None,
        )
        .expect("every detail is a value");
    }
}
