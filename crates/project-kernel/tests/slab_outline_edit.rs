//! „Umriss bearbeiten“ (#309) at Seam A (ADR 0001, ADR 0013): one change with the operation
//! as data, on the outline of a slab or on one of its cut-outs: insert a point into an edge,
//! move a point, delete a point. Only the slab's record changes, the Undo Step is named after
//! the operation, a point goes only while three stay, and the result is normalised like a new
//! cut-out: a cut-out moved onto the outline becomes an indentation of it.

use project_kernel::{
    ChangeOutcome, ChangeStatus, OutlineOperation, OutlineRing, ProjectChange, SlabOutlineEdit,
    apply_change, load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A slab of 6 × 4 m from the origin with the cut-outs `cutouts` (JSON, `[]` for none).
fn project_with_a_slab(cutouts: &str) -> ProjectFixture {
    project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        cutouts,
    )
}

/// A slab with the outline `outline` and the cut-outs `cutouts` (both JSON).
fn project_with_outline(outline: &str, cutouts: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        SLAB_001,
        format!(
            r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","name":"Decke","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","outline":{outline},"cutouts":{cutouts}}},"parameters":{{"thickness":0.25}}}}"#
        ),
    );
    fixture
}

/// A square cut-out from (1, 1) to (2, 2).
const SQUARE_CUTOUT: &str = r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[2.0,1.0],"bulge":0.0},{"point":[2.0,2.0],"bulge":0.0},{"point":[1.0,2.0],"bulge":0.0}]]"#;

/// „Umriss bearbeiten“ of slab-001 with `operation` on `ring`.
fn edit(ring: OutlineRing, operation: OutlineOperation) -> ProjectChange {
    ProjectChange::EditSlabOutline(SlabOutlineEdit {
        slab_id: "slab-001".to_string(),
        ring,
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

fn changed_paths(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect()
}

fn slab(fixture: &ProjectFixture) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(SLAB_001)).unwrap()).unwrap()
}

/// The points of the ring `ring` (`[{ point, bulge }]`) as `[x, y]`, rounded to 1e-9, each
/// with bulge 0.
#[track_caller]
fn points(ring: &Value) -> Vec<[f64; 2]> {
    ring.as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            assert_eq!(entry["bulge"], json!(0.0), "{entry}");
            let round = |value: &Value| (value.as_f64().unwrap() * 1e9).round() / 1e9;
            [round(&entry["point"][0]), round(&entry["point"][1])]
        })
        .collect()
}

#[test]
fn a_point_inserted_into_an_edge_of_the_outline_goes_into_the_slab_record_only() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::InsertPoint {
                edge: 1,
                point: [7.0, 2.0],
            },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let slab = slab(&fixture);
    assert_eq!(
        points(&slab["placement"]["outline"]),
        [[0.0, 0.0], [6.0, 0.0], [7.0, 2.0], [6.0, 4.0], [0.0, 4.0]]
    );
    assert_eq!(
        points(&slab["placement"]["cutouts"][0]),
        [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn a_point_inserted_into_the_last_edge_goes_at_the_end() {
    let fixture = project_with_a_slab("[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::InsertPoint {
                edge: 3,
                point: [0.0, 2.0],
            },
        ),
    );

    assert_eq!(
        points(&slab(&fixture)["placement"]["outline"]),
        [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0], [0.0, 2.0]]
    );
}

#[test]
fn a_point_inserted_into_an_arc_splits_it_into_two_arcs_through_the_point() {
    // A half circle bulging out to the right from (6, 0) to (6, 4).
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":1.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        "[]",
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::InsertPoint {
                edge: 1,
                point: [8.0, 2.0],
            },
        ),
    );

    let outline = slab(&fixture)["placement"]["outline"].clone();
    let quarter = (std::f64::consts::FRAC_PI_2 / 4.0).tan();
    let entries: Vec<(f64, f64, f64)> = outline
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["point"][0].as_f64().unwrap(),
                entry["point"][1].as_f64().unwrap(),
                entry["bulge"].as_f64().unwrap(),
            )
        })
        .collect();
    let expected = [
        (0.0, 0.0, 0.0),
        (6.0, 0.0, quarter),
        (8.0, 2.0, quarter),
        (6.0, 4.0, 0.0),
        (0.0, 4.0, 0.0),
    ];
    assert_eq!(entries.len(), expected.len(), "{outline}");
    for (entry, expected) in entries.iter().zip(expected) {
        assert!(
            (entry.0 - expected.0).abs() < 1e-9
                && (entry.1 - expected.1).abs() < 1e-9
                && (entry.2 - expected.2).abs() < 1e-9,
            "{outline}"
        );
    }
}

#[test]
fn a_point_of_a_cut_out_moves_and_the_outline_stays() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Cutout(0),
            OutlineOperation::MovePoint {
                index: 2,
                to: [3.0, 2.5],
            },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let slab = slab(&fixture);
    assert_eq!(
        points(&slab["placement"]["cutouts"][0]),
        [[1.0, 1.0], [2.0, 1.0], [3.0, 2.5], [1.0, 2.0]]
    );
    assert_eq!(
        points(&slab["placement"]["outline"]),
        [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]
    );
}

#[test]
fn a_point_of_the_outline_is_deleted_while_three_stay() {
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[7.0,2.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        "[]",
    );

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::DeletePoint { index: 2 },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    assert_eq!(
        points(&slab(&fixture)["placement"]["outline"]),
        [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]
    );
}

#[test]
fn a_point_of_a_cut_out_is_deleted_and_the_ring_still_runs_from_its_first_point() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &edit(
            OutlineRing::Cutout(0),
            OutlineOperation::DeletePoint { index: 0 },
        ),
    );

    assert_eq!(
        points(&slab(&fixture)["placement"]["cutouts"][0]),
        [[2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
    );
}

#[test]
fn the_last_three_points_of_a_ring_cannot_be_deleted() {
    for (cutouts, ring) in [
        ("[]", OutlineRing::Outline),
        (
            r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[2.0,1.0],"bulge":0.0},{"point":[1.0,2.0],"bulge":0.0}]]"#,
            OutlineRing::Cutout(0),
        ),
    ] {
        let fixture = if ring == OutlineRing::Outline {
            project_with_outline(
                r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
                cutouts,
            )
        } else {
            project_with_a_slab(cutouts)
        };
        let files = fixture.files();

        let error = apply_change(
            fixture.path(),
            &edit(ring, OutlineOperation::DeletePoint { index: 1 }),
        )
        .unwrap_err();

        assert!(
            error.to_string().contains("at least 3 points must stay"),
            "{error}"
        );
        assert_eq!(fixture.files(), files);
    }
}

#[test]
fn moving_a_point_of_a_cut_out_beyond_the_outline_makes_an_indentation() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[4.0,1.0],"bulge":0.0},{"point":[5.0,1.0],"bulge":0.0},{"point":[5.0,3.0],"bulge":0.0},{"point":[4.0,3.0],"bulge":0.0}]]"#,
    );

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Cutout(0),
            OutlineOperation::MovePoint {
                index: 1,
                to: [7.0, 1.0],
            },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let slab = slab(&fixture);
    assert_eq!(
        points(&slab["placement"]["outline"]),
        [
            [0.0, 0.0],
            [6.0, 0.0],
            [6.0, 1.0],
            [4.0, 1.0],
            [4.0, 3.0],
            [5.0, 3.0],
            [6.0, 2.0],
            [6.0, 4.0],
            [0.0, 4.0]
        ]
    );
    assert_eq!(slab["placement"].get("cutouts"), None);
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn moving_a_point_of_a_circle_beyond_the_outline_makes_an_indentation_with_an_arc() {
    // A circle round (4.5, 2) with radius 0.5; its second point moved to (6.5, 2) makes the
    // circle through (4, 2) and (6.5, 2), which reaches beyond the edge at x = 6 (#308).
    let fixture = project_with_a_slab(
        r#"[[{"point":[4.0,2.0],"bulge":1.0},{"point":[5.0,2.0],"bulge":1.0}]]"#,
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Cutout(0),
            OutlineOperation::MovePoint {
                index: 1,
                to: [6.5, 2.0],
            },
        ),
    );

    let slab = slab(&fixture);
    assert_eq!(slab["placement"].get("cutouts"), None);
    let outline = slab["placement"]["outline"].as_array().unwrap();
    assert!(
        outline
            .iter()
            .any(|entry| entry["bulge"].as_f64().unwrap() != 0.0),
        "{outline:?}"
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn moving_a_point_of_the_outline_across_a_cut_out_makes_an_indentation() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[3.0,1.0],"bulge":0.0},{"point":[5.0,1.0],"bulge":0.0},{"point":[5.0,3.0],"bulge":0.0},{"point":[3.0,3.0],"bulge":0.0}],
            [{"point":[1.0,1.0],"bulge":0.0},{"point":[2.0,1.0],"bulge":0.0},{"point":[2.0,2.0],"bulge":0.0},{"point":[1.0,2.0],"bulge":0.0}]]"#,
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::MovePoint {
                index: 2,
                to: [4.0, 4.0],
            },
        ),
    );

    let slab = slab(&fixture);
    assert_eq!(
        points(&slab["placement"]["outline"]),
        [
            [0.0, 0.0],
            [6.0, 0.0],
            [5.0, 2.0],
            [5.0, 1.0],
            [3.0, 1.0],
            [3.0, 3.0],
            [4.5, 3.0],
            [4.0, 4.0],
            [0.0, 4.0]
        ]
    );
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(
        points(&cutouts[0]),
        [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn a_ring_that_would_cross_itself_or_a_point_or_cut_out_that_is_not_there_is_an_invalid_change() {
    for (ring, operation, reason) in [
        (
            OutlineRing::Outline,
            OutlineOperation::MovePoint {
                index: 2,
                to: [3.0, -2.0],
            },
            "the outline of slab-001 would cross itself",
        ),
        (
            OutlineRing::Outline,
            OutlineOperation::MovePoint {
                index: 4,
                to: [1.0, 1.0],
            },
            "slab-001 has no point 4 in its outline",
        ),
        (
            OutlineRing::Outline,
            OutlineOperation::InsertPoint {
                edge: 4,
                point: [1.0, 1.0],
            },
            "slab-001 has no edge 4 in its outline",
        ),
        (
            OutlineRing::Cutout(1),
            OutlineOperation::DeletePoint { index: 0 },
            "slab-001 has no cut-out 2",
        ),
        (
            OutlineRing::Cutout(0),
            OutlineOperation::MovePoint {
                index: 1,
                to: [2.0, 0.0],
            },
            "the cut-out touches the outline of slab-001 in a point only",
        ),
    ] {
        let fixture = project_with_a_slab(SQUARE_CUTOUT);
        let files = fixture.files();

        let error = apply_change(fixture.path(), &edit(ring, operation)).unwrap_err();

        assert!(error.to_string().contains(reason), "{error}");
        assert_eq!(fixture.files(), files);
    }
}
