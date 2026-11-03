//! Mehrere Gefälleflächen mit Teilungslinien (#315) at Seam A (ADR 0001): „Teilungslinie
//! setzen“, „Teilungslinie verschieben“ and „Teilungslinie löschen“ write
//! `parameters.slopeDividers` of the slab and nothing else; the slope dividers divide the
//! outline into slope areas, each with at most one slope arrow; a flat roof with a valley and
//! two arrows is valid, slope areas that do not meet at the same height at their slope divider,
//! two arrows in one slope area, an arrow outside the slab and a slope divider outside the
//! outline or ending in the open are Validation Errors; the slope dividers go along with
//! „Verschieben“, „Drehen“ and „Spiegeln“; the typed slab parameters give each slope its slope
//! area.

use project_kernel::polygon::signed_area;
use project_kernel::{
    ChangeOutcome, ChangeStatus, ObjectTransform, ProjectChange, SlabSlopeEdit, SlopeOperation,
    Transformation, ValidationSeverity, apply_change, derive_project_outputs,
    derive_slab_parameters, load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A project with a slab of 4 × 3 m from the origin on the ground Storey (elevation 0), 0.25 m
/// thick, with `parameters` besides, and the CAD Attributes of the fixture
/// `valid-thickness-rules`.
fn project_with_a_slab(parameters: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "layers",
        "pen-sets",
        "hatch-patterns",
        "surfaces",
        "building-materials",
        "assemblies",
    ] {
        let path = format!("cad/{kind}.json");
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/valid-thickness-rules")
                .join(&path),
        )
        .expect("fixture file should be readable");
        fixture.write(&path, text);
    }
    let mut all = json!({"thickness": 0.25});
    for (key, value) in parameters.as_object().expect("parameters are an object") {
        all[key] = value.clone();
    }
    let slab = json!({
        "id": "slab-001",
        "recordSchemaVersion": 1,
        "type": "slab",
        "role": "block",
        "name": "Decke",
        "layerRef": "layer-001",
        "references": {"baseStorey": "storey-ground"},
        "placement": {
            "coordinateFrame": "project",
            "outline": [
                {"point": [0.0, 0.0], "bulge": 0.0},
                {"point": [4.0, 0.0], "bulge": 0.0},
                {"point": [4.0, 3.0], "bulge": 0.0},
                {"point": [0.0, 3.0], "bulge": 0.0}
            ]
        },
        "parameters": all
    });
    fixture.write(SLAB_001, serde_json::to_string_pretty(&slab).unwrap());
    fixture
}

/// The valley of a flat roof across the slab at x = 2.
fn valley() -> Value {
    json!([{"from": [2.0, 0.0], "to": [2.0, 3.0]}])
}

/// An arrow from `start` along `direction` of `ratio`.
fn arrow(start: [f64; 2], direction: [f64; 2], ratio: f64) -> Value {
    json!({"start": start, "direction": direction, "slope": ratio})
}

fn edit(operation: SlopeOperation) -> ProjectChange {
    ProjectChange::EditSlabSlope(SlabSlopeEdit {
        slab_id: "slab-001".to_string(),
        operation,
    })
}

#[track_caller]
fn accept(fixture: &ProjectFixture, change: &ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    outcome
}

fn slab(fixture: &ProjectFixture) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(SLAB_001)).unwrap()).unwrap()
}

fn dividers(fixture: &ProjectFixture) -> Value {
    slab(fixture)["parameters"]
        .get("slopeDividers")
        .cloned()
        .unwrap_or(Value::Null)
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).unwrap();
    validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[track_caller]
fn assert_close(actual: &[f64], expected: &[f64]) {
    assert_eq!(actual.len(), expected.len(), "{actual:?} vs {expected:?}");
    for (a, e) in actual.iter().zip(expected) {
        assert!((a - e).abs() < 1e-9, "{actual:?} vs {expected:?}");
    }
}

// --- validation ----------------------------------------------------------------------------

#[test]
fn a_flat_roof_with_a_valley_and_two_arrows_is_valid() {
    // Both halves fall 2 % towards the valley: they meet 0.04 m below the top there.
    let fixture = project_with_a_slab(json!({
        "function": "flatRoof",
        "slopeDividers": valley(),
        "slopes": [
            arrow([0.0, 1.5], [1.0, 0.0], 0.02),
            arrow([4.0, 1.5], [-1.0, 0.0], 0.02)
        ]
    }));

    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
}

#[test]
fn slope_areas_that_do_not_meet_at_the_same_height_at_their_divider_are_an_error() {
    let fixture = project_with_a_slab(json!({
        "slopeDividers": valley(),
        "slopes": [
            arrow([0.0, 1.5], [1.0, 0.0], 0.02),
            arrow([4.0, 1.5], [-1.0, 0.0], 0.03)
        ]
    }));

    assert_eq!(
        errors(&fixture),
        [
            "slab slab-001 slope areas of slope 1 and slope 2 do not meet at the same height \
             at slope divider 1 (-0.04 m and -0.06 m at [2, 0])"
        ]
    );
}

#[test]
fn a_slope_area_without_an_arrow_waits_for_its_arrow() {
    // The right half has no arrow yet and lies flat: the left one falling towards it is no
    // error, so that the second arrow can follow.
    let fixture = project_with_a_slab(json!({
        "slopeDividers": valley(),
        "slopes": [arrow([0.0, 1.5], [1.0, 0.0], 0.02)]
    }));

    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
}

#[test]
fn two_arrows_in_one_slope_area_are_an_error() {
    let fixture = project_with_a_slab(json!({
        "slopeDividers": valley(),
        "slopes": [
            arrow([0.0, 1.5], [1.0, 0.0], 0.02),
            arrow([1.0, 1.0], [1.0, 0.0], 0.02),
            arrow([4.0, 1.5], [-1.0, 0.0], 0.02)
        ]
    }));

    assert_eq!(
        errors(&fixture),
        ["slab slab-001 slope 1 and slope 2 lie in one slope area, which may have one slope"]
    );
}

#[test]
fn more_than_one_arrow_without_slope_dividers_stays_an_error() {
    let fixture = project_with_a_slab(json!({
        "slopes": [
            arrow([0.0, 1.5], [1.0, 0.0], 0.02),
            arrow([4.0, 1.5], [-1.0, 0.0], 0.02)
        ]
    }));

    assert_eq!(
        errors(&fixture),
        ["slab slab-001 has 2 slopes, but without slope dividers it may have one"]
    );
}

#[test]
fn an_arrow_outside_the_slab_is_an_error() {
    for dividers in [json!([]), valley()] {
        let fixture = project_with_a_slab(json!({
            "slopeDividers": dividers,
            "slopes": [arrow([5.0, 1.5], [-1.0, 0.0], 0.02)]
        }));

        assert_eq!(
            errors(&fixture),
            ["slab slab-001 slope 1 starts outside the slab"],
            "{dividers}"
        );
    }
}

#[test]
fn a_slope_divider_outside_the_outline_or_ending_in_the_open_is_an_error() {
    for (divider, error) in [
        (
            json!({"from": [2.0, 0.0], "to": [2.0, 4.0]}),
            "slab slab-001 slope divider 1 must lie inside the outline",
        ),
        (
            json!({"from": [5.0, 0.0], "to": [5.0, 3.0]}),
            "slab slab-001 slope divider 1 must lie inside the outline",
        ),
        (
            json!({"from": [0.0, 0.0], "to": [4.0, 0.0]}),
            "slab slab-001 slope divider 1 must lie inside the outline",
        ),
        (
            json!({"from": [2.0, 0.0], "to": [2.0, 2.0]}),
            "slab slab-001 slope divider 1 must end on the outline or on another slope divider",
        ),
        (
            json!({"from": [2.0, 1.0], "to": [2.0, 1.0]}),
            "slab slab-001 slope divider 1 must have some length",
        ),
        (
            json!({"from": [2.0], "to": [2.0, 3.0]}),
            "slab slab-001 parameters.slopeDividers must be a list of slope dividers, each \
             with from [x, y] and to [x, y]",
        ),
    ] {
        let fixture = project_with_a_slab(json!({"slopeDividers": [divider]}));

        assert_eq!(errors(&fixture), [error], "{divider}");
    }
}

#[test]
fn a_slope_divider_may_end_on_another_one() {
    // A valley at x = 2 and, right of it, a ridge at y = 1.5 from the valley to the edge: three
    // slope areas, all falling 2 % towards the valley, so that they meet everywhere.
    let fixture = project_with_a_slab(json!({
        "slopeDividers": [
            {"from": [2.0, 0.0], "to": [2.0, 3.0]},
            {"from": [2.0, 1.5], "to": [4.0, 1.5]}
        ],
        "slopes": [
            arrow([0.0, 1.0], [1.0, 0.0], 0.02),
            arrow([4.0, 1.0], [-1.0, 0.0], 0.02),
            arrow([4.0, 2.0], [-1.0, 0.0], 0.02)
        ]
    }));

    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
    let snapshot = load_project(fixture.path()).unwrap();
    let parameters = derive_slab_parameters(&snapshot);
    let areas: Vec<f64> = parameters[0]
        .slopes()
        .iter()
        .map(|slope| signed_area(slope.area.as_deref().expect("a slope area")))
        .collect();
    assert_close(&areas, &[6.0, 3.0, 3.0]);
}

// --- the typed parameters ------------------------------------------------------------------

#[test]
fn each_slope_has_its_slope_area_and_the_bounding_box_reaches_down_to_the_valley() {
    let fixture = project_with_a_slab(json!({
        "slopeDividers": valley(),
        "slopes": [
            arrow([0.0, 1.5], [1.0, 0.0], 0.02),
            arrow([4.0, 1.5], [-1.0, 0.0], 0.02)
        ]
    }));
    let snapshot = load_project(fixture.path()).unwrap();
    let parameters = derive_slab_parameters(&snapshot);
    let slopes = parameters[0].slopes();

    assert_eq!(slopes.len(), 2);
    for (slope, x) in slopes.iter().zip([1.0, 3.0]) {
        assert_close(
            &[signed_area(slope.area.as_deref().expect("a slope area"))],
            &[6.0],
        );
        // The area lies on the side of its arrow.
        let xs: Vec<f64> = slope
            .area
            .as_deref()
            .unwrap_or_default()
            .iter()
            .map(|vertex| vertex.point[0])
            .collect();
        let middle = xs.iter().sum::<f64>() / xs.len() as f64;
        assert_close(&[middle], &[x]);
    }

    let outputs = derive_project_outputs(&snapshot);
    let geometry = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-001")
        .expect("the slab has a bounding box");
    let bounds = geometry.bounding_box();
    assert_close(&[bounds.min()[2], bounds.max()[2]], &[-0.29, 0.0]);
}

#[test]
fn without_slope_dividers_the_slope_area_is_the_outline() {
    let fixture = project_with_a_slab(json!({
        "slopes": [arrow([2.0, 1.0], [1.0, 0.0], 0.02)]
    }));
    let snapshot = load_project(fixture.path()).unwrap();
    let parameters = derive_slab_parameters(&snapshot);

    assert_close(
        &[signed_area(
            parameters[0].slopes()[0]
                .area
                .as_deref()
                .expect("a slope area"),
        )],
        &[12.0],
    );
    assert!(parameters[0].flat_areas().is_empty());
}

#[test]
fn a_slope_area_without_an_arrow_is_a_flat_area() {
    let fixture = project_with_a_slab(json!({
        "slopeDividers": valley(),
        "slopes": [arrow([2.0, 1.5], [-1.0, 0.0], 0.02)]
    }));
    let snapshot = load_project(fixture.path()).unwrap();
    let parameters = derive_slab_parameters(&snapshot);

    let flat: Vec<f64> = parameters[0]
        .flat_areas()
        .iter()
        .map(|area| signed_area(area))
        .collect();
    assert_close(&flat, &[6.0]);
}

// --- the change ----------------------------------------------------------------------------

#[test]
fn setting_moving_and_deleting_a_slope_divider_write_only_the_slab() {
    let fixture = project_with_a_slab(json!({}));

    let outcome = accept(
        &fixture,
        &edit(SlopeOperation::SetDivider {
            index: None,
            from: [2.0, 0.0],
            to: [2.0, 3.0],
        }),
    );
    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(paths, [SLAB_001]);
    assert_eq!(dividers(&fixture), valley());

    accept(
        &fixture,
        &edit(SlopeOperation::SetDivider {
            index: None,
            from: [0.0, 1.5],
            to: [4.0, 1.5],
        }),
    );
    accept(
        &fixture,
        &edit(SlopeOperation::MoveDivider {
            index: 0,
            offset: [0.5, 0.0],
        }),
    );
    // A divider set at an index replaces that one.
    accept(
        &fixture,
        &edit(SlopeOperation::SetDivider {
            index: Some(1),
            from: [0.0, 1.0],
            to: [4.0, 1.0],
        }),
    );
    assert_eq!(
        dividers(&fixture),
        json!([
            {"from": [2.5, 0.0], "to": [2.5, 3.0]},
            {"from": [0.0, 1.0], "to": [4.0, 1.0]}
        ])
    );

    accept(&fixture, &edit(SlopeOperation::DeleteDivider { index: 0 }));
    accept(&fixture, &edit(SlopeOperation::DeleteDivider { index: 0 }));
    assert_eq!(dividers(&fixture), Value::Null);
}

#[test]
fn turning_a_slope_divider_keeps_the_end_it_turns_about_and_takes_the_other_to_the_new_point() {
    let fixture = project_with_a_slab(json!({"slopeDividers": valley()}));

    let outcome = accept(
        &fixture,
        &edit(SlopeOperation::TurnDivider {
            index: 0,
            centre: [2.0, 0.0],
            to: [3.0, 3.0],
        }),
    );
    assert_eq!(
        outcome
            .changed_records()
            .iter()
            .map(|record| record.path().to_string_lossy().replace('\\', "/"))
            .collect::<Vec<_>>(),
        [SLAB_001]
    );
    assert_eq!(
        dividers(&fixture),
        json!([{"from": [2.0, 0.0], "to": [3.0, 3.0]}])
    );

    accept(
        &fixture,
        &edit(SlopeOperation::TurnDivider {
            index: 0,
            centre: [3.0, 3.0],
            to: [1.0, 0.0],
        }),
    );
    assert_eq!(
        dividers(&fixture),
        json!([{"from": [1.0, 0.0], "to": [3.0, 3.0]}])
    );

    for (operation, reason) in [
        (
            SlopeOperation::TurnDivider {
                index: 1,
                centre: [1.0, 0.0],
                to: [1.0, 3.0],
            },
            "slab-001 has no slope divider 2",
        ),
        (
            SlopeOperation::TurnDivider {
                index: 0,
                centre: [2.0, 1.0],
                to: [1.0, 3.0],
            },
            "the slope divider turns about one of its ends",
        ),
        (
            SlopeOperation::TurnDivider {
                index: 0,
                centre: [1.0, 0.0],
                to: [1.0, 0.0],
            },
            "the slope divider must have some length",
        ),
    ] {
        let error = apply_change(fixture.path(), &edit(operation.clone())).unwrap_err();
        assert!(error.to_string().contains(reason), "{operation:?}: {error}");
    }
}

#[test]
fn the_titles_name_the_slope_divider() {
    let titles: Vec<(&str, &str)> = [
        SlopeOperation::SetDivider {
            index: None,
            from: [2.0, 0.0],
            to: [2.0, 3.0],
        },
        SlopeOperation::MoveDivider {
            index: 0,
            offset: [0.5, 0.0],
        },
        SlopeOperation::DeleteDivider { index: 0 },
        SlopeOperation::TurnDivider {
            index: 0,
            centre: [2.0, 0.0],
            to: [3.0, 3.0],
        },
    ]
    .into_iter()
    .map(|operation| {
        let change = edit(operation);
        let description = change.describe();
        (description.title(), description.failure())
    })
    .collect();

    assert_eq!(
        titles,
        [
            (
                "Teilungslinie setzen",
                "Die Teilungslinie wurde nicht gesetzt"
            ),
            (
                "Teilungslinie verschieben",
                "Die Teilungslinie wurde nicht verschoben"
            ),
            (
                "Teilungslinie löschen",
                "Die Teilungslinie wurde nicht gelöscht"
            ),
            (
                "Teilungslinie drehen",
                "Die Teilungslinie wurde nicht gedreht"
            ),
        ]
    );
}

#[test]
fn a_divider_the_slab_lacks_or_without_length_is_an_invalid_change() {
    let fixture = project_with_a_slab(json!({}));
    for (operation, reason) in [
        (
            SlopeOperation::DeleteDivider { index: 0 },
            "slab-001 has no slope divider 1",
        ),
        (
            SlopeOperation::MoveDivider {
                index: 0,
                offset: [1.0, 0.0],
            },
            "slab-001 has no slope divider 1",
        ),
        (
            SlopeOperation::SetDivider {
                index: None,
                from: [2.0, 1.0],
                to: [2.0, 1.0],
            },
            "the slope divider must have some length",
        ),
    ] {
        let error = apply_change(fixture.path(), &edit(operation.clone())).unwrap_err();
        assert!(error.to_string().contains(reason), "{operation:?}: {error}");
    }
}

#[test]
fn a_divider_outside_the_outline_blocks_setting_it() {
    let fixture = project_with_a_slab(json!({}));
    let outcome = apply_change(
        fixture.path(),
        &edit(SlopeOperation::SetDivider {
            index: None,
            from: [2.0, 0.0],
            to: [2.0, 4.0],
        }),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(dividers(&fixture), Value::Null);
}

#[test]
fn the_slope_dividers_go_along_with_moving_rotating_and_mirroring_the_slab() {
    let fixture = project_with_a_slab(json!({"slopeDividers": valley()}));

    accept(
        &fixture,
        &ProjectChange::MoveObjects {
            entity_ids: vec!["slab-001".to_string()],
            offset: [1.0, 2.0],
        },
    );
    assert_eq!(
        dividers(&fixture),
        json!([{"from": [3.0, 2.0], "to": [3.0, 5.0]}])
    );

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
    assert_eq!(
        dividers(&fixture),
        json!([{"from": [-2.0, 3.0], "to": [-5.0, 3.0]}])
    );

    accept(
        &fixture,
        &ProjectChange::TransformObjects(ObjectTransform {
            entity_ids: vec!["slab-001".to_string()],
            transformation: Transformation::Mirror {
                axis: [[0.0, 0.0], [1.0, 1.0]],
            },
            copies: 0,
        }),
    );
    assert_eq!(
        dividers(&fixture),
        json!([{"from": [3.0, -2.0], "to": [3.0, -5.0]}])
    );
    assert!(errors(&fixture).is_empty(), "{:?}", errors(&fixture));
}
