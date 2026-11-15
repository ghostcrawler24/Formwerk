//! „Polygon addieren“ und „Polygon abziehen“ (#310) at Seam A (ADR 0001, ADR 0013): two more
//! operations of „Umriss bearbeiten“. A polygon drawn over a slab is united with its outline or
//! taken from it, arcs included. Taken from the inside it makes a cut-out; added over a cut-out
//! it closes it in part; on a cut-out it makes it bigger or smaller. A result that would cut
//! the slab in two pieces is an invalid change.

use project_kernel::{
    ChangeOutcome, ChangeStatus, OutlineOperation, OutlinePoint, OutlineRing, ProjectChange,
    SlabOutlineEdit, apply_change, load_project, validate_project,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A slab of 6 × 4 m from the origin with the cut-outs `cutouts` (JSON, `[]` for none).
fn project_with_a_slab(cutouts: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        SLAB_001,
        format!(
            r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","name":"Decke","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","outline":[{{"point":[0.0,0.0],"bulge":0.0}},{{"point":[6.0,0.0],"bulge":0.0}},{{"point":[6.0,4.0],"bulge":0.0}},{{"point":[0.0,4.0],"bulge":0.0}}],"cutouts":{cutouts}}},"parameters":{{"thickness":0.25}}}}"#
        ),
    );
    fixture
}

/// A square cut-out from (1, 1) to (3, 3).
const SQUARE_CUTOUT: &str = r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,3.0],"bulge":0.0},{"point":[1.0,3.0],"bulge":0.0}]]"#;

/// The corners `corners` as a straight polygon.
fn polygon(corners: &[[f64; 2]]) -> Vec<OutlinePoint> {
    corners
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

fn add(ring: OutlineRing, polygon: Vec<OutlinePoint>) -> ProjectChange {
    edit(ring, OutlineOperation::AddPolygon { ring: polygon })
}

fn subtract(ring: OutlineRing, polygon: Vec<OutlinePoint>) -> ProjectChange {
    edit(ring, OutlineOperation::SubtractPolygon { ring: polygon })
}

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
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
    outcome
}

/// The reason why `change` is refused; the project stays as it was.
#[track_caller]
fn refuse(fixture: &ProjectFixture, change: &ProjectChange) -> String {
    let files = fixture.files();
    let error = apply_change(fixture.path(), change)
        .unwrap_err()
        .to_string();
    assert_eq!(fixture.files(), files);
    error
}

fn slab(fixture: &ProjectFixture) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(SLAB_001)).unwrap()).unwrap()
}

/// The points of the ring `ring` as `[x, y, bulge]`, rounded to 1e-9.
#[track_caller]
fn entries(ring: &Value) -> Vec<[f64; 3]> {
    let round = |value: &Value| (value.as_f64().unwrap() * 1e9).round() / 1e9;
    ring.as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            [
                round(&entry["point"][0]),
                round(&entry["point"][1]),
                round(&entry["bulge"]),
            ]
        })
        .collect()
}

fn straight(corners: &[[f64; 2]]) -> Vec<[f64; 3]> {
    corners.iter().map(|c| [c[0], c[1], 0.0]).collect()
}

#[test]
fn a_polygon_added_to_the_outline_makes_an_annex() {
    let fixture = project_with_a_slab("[]");

    let outcome = accept(
        &fixture,
        &add(
            OutlineRing::Outline,
            polygon(&[[5.0, 1.0], [8.0, 1.0], [8.0, 3.0], [5.0, 3.0]]),
        ),
    );

    let paths: Vec<String> = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_string_lossy().replace('\\', "/"))
        .collect();
    assert_eq!(paths, [SLAB_001]);
    assert_eq!(
        entries(&slab(&fixture)["placement"]["outline"]),
        straight(&[
            [0.0, 0.0],
            [6.0, 0.0],
            [6.0, 1.0],
            [8.0, 1.0],
            [8.0, 3.0],
            [6.0, 3.0],
            [6.0, 4.0],
            [0.0, 4.0]
        ])
    );
}

#[test]
fn a_polygon_with_an_arc_added_to_the_outline_keeps_the_arc() {
    let fixture = project_with_a_slab("[]");
    // A half disc on the right edge, from (6, 1) up to (6, 3) round (7, 2).
    let half_disc = vec![
        OutlinePoint {
            point: [6.0, 1.0],
            bulge: 1.0,
            edge_angle: None,
        },
        OutlinePoint {
            point: [6.0, 3.0],
            bulge: 0.0,
            edge_angle: None,
        },
    ];

    accept(&fixture, &add(OutlineRing::Outline, half_disc));

    assert_eq!(
        entries(&slab(&fixture)["placement"]["outline"]),
        [
            [0.0, 0.0, 0.0],
            [6.0, 0.0, 0.0],
            [6.0, 1.0, 1.0],
            [6.0, 3.0, 0.0],
            [6.0, 4.0, 0.0],
            [0.0, 4.0, 0.0],
        ]
    );
}

#[test]
fn a_polygon_subtracted_at_the_border_makes_a_recess() {
    let fixture = project_with_a_slab("[]");

    accept(
        &fixture,
        &subtract(
            OutlineRing::Outline,
            polygon(&[[4.0, -1.0], [7.0, -1.0], [7.0, 1.0], [4.0, 1.0]]),
        ),
    );

    let slab = slab(&fixture);
    assert_eq!(
        entries(&slab["placement"]["outline"]),
        straight(&[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.0],
            [6.0, 1.0],
            [6.0, 4.0],
            [0.0, 4.0]
        ])
    );
    assert!(slab["placement"].get("cutouts").is_none());
}

#[test]
fn a_polygon_subtracted_wholly_inside_makes_a_cut_out() {
    let fixture = project_with_a_slab("[]");

    accept(
        &fixture,
        &subtract(
            OutlineRing::Outline,
            polygon(&[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]),
        ),
    );

    let slab = slab(&fixture);
    assert_eq!(slab["placement"]["outline"].as_array().unwrap().len(), 4);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(
        entries(&cutouts[0]),
        straight(&[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]])
    );
}

#[test]
fn a_circle_subtracted_wholly_inside_makes_a_round_cut_out() {
    let fixture = project_with_a_slab("[]");
    let circle = vec![
        OutlinePoint {
            point: [2.0, 2.0],
            bulge: 1.0,
            edge_angle: None,
        },
        OutlinePoint {
            point: [3.0, 2.0],
            bulge: 1.0,
            edge_angle: None,
        },
    ];

    accept(&fixture, &subtract(OutlineRing::Outline, circle));

    let slab = slab(&fixture);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(entries(&cutouts[0]), [[2.0, 2.0, 1.0], [3.0, 2.0, 1.0]]);
}

#[test]
fn a_polygon_added_over_a_cut_out_closes_it_in_part() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &add(
            OutlineRing::Outline,
            polygon(&[[2.0, 1.5], [4.0, 1.5], [4.0, 2.5], [2.0, 2.5]]),
        ),
    );

    let slab = slab(&fixture);
    assert_eq!(slab["placement"]["outline"].as_array().unwrap().len(), 4);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(
        entries(&cutouts[0]),
        straight(&[
            [1.0, 1.0],
            [3.0, 1.0],
            [3.0, 1.5],
            [2.0, 1.5],
            [2.0, 2.5],
            [3.0, 2.5],
            [3.0, 3.0],
            [1.0, 3.0]
        ])
    );
}

#[test]
fn a_polygon_added_over_a_whole_cut_out_closes_it() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &add(
            OutlineRing::Outline,
            polygon(&[[0.5, 0.5], [3.5, 0.5], [3.5, 3.5], [0.5, 3.5]]),
        ),
    );

    assert!(slab(&fixture)["placement"].get("cutouts").is_none());
}

#[test]
fn a_polygon_subtracted_over_a_cut_out_merges_with_it() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &subtract(
            OutlineRing::Outline,
            polygon(&[[2.0, 2.0], [4.0, 2.0], [4.0, 3.5], [2.0, 3.5]]),
        ),
    );

    let slab = slab(&fixture);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(
        entries(&cutouts[0]),
        straight(&[
            [1.0, 1.0],
            [3.0, 1.0],
            [3.0, 2.0],
            [4.0, 2.0],
            [4.0, 3.5],
            [2.0, 3.5],
            [2.0, 3.0],
            [1.0, 3.0]
        ])
    );
}

#[test]
fn a_polygon_added_to_a_cut_out_makes_it_bigger() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &add(
            OutlineRing::Cutout(0),
            polygon(&[[2.0, 2.0], [4.0, 2.0], [4.0, 3.5], [2.0, 3.5]]),
        ),
    );

    let slab = slab(&fixture);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(
        entries(&cutouts[0]),
        straight(&[
            [1.0, 1.0],
            [3.0, 1.0],
            [3.0, 2.0],
            [4.0, 2.0],
            [4.0, 3.5],
            [2.0, 3.5],
            [2.0, 3.0],
            [1.0, 3.0]
        ])
    );
}

#[test]
fn a_polygon_subtracted_from_a_cut_out_makes_it_smaller() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &subtract(
            OutlineRing::Cutout(0),
            polygon(&[[2.0, 0.0], [4.0, 0.0], [4.0, 4.0], [2.0, 4.0]]),
        ),
    );

    let slab = slab(&fixture);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 1);
    assert_eq!(
        entries(&cutouts[0]),
        straight(&[[1.0, 1.0], [2.0, 1.0], [2.0, 3.0], [1.0, 3.0]])
    );
}

#[test]
fn a_polygon_added_to_a_cut_out_beyond_the_outline_makes_an_indentation() {
    let fixture = project_with_a_slab(SQUARE_CUTOUT);

    accept(
        &fixture,
        &add(
            OutlineRing::Cutout(0),
            polygon(&[[2.0, 2.0], [7.0, 2.0], [7.0, 2.5], [2.0, 2.5]]),
        ),
    );

    let slab = slab(&fixture);
    assert!(slab["placement"].get("cutouts").is_none());
    assert!(slab["placement"]["outline"].as_array().unwrap().len() > 4);
}

#[test]
fn a_result_that_cuts_the_slab_in_two_pieces_or_takes_it_away_is_an_invalid_change() {
    for (change, reason) in [
        (
            subtract(
                OutlineRing::Outline,
                polygon(&[[2.0, -1.0], [3.0, -1.0], [3.0, 5.0], [2.0, 5.0]]),
            ),
            "would cut slab-001 in pieces",
        ),
        (
            add(
                OutlineRing::Outline,
                polygon(&[[7.0, 0.0], [9.0, 0.0], [9.0, 2.0], [7.0, 2.0]]),
            ),
            "would not join the outline of slab-001",
        ),
        (
            subtract(
                OutlineRing::Outline,
                polygon(&[[-1.0, -1.0], [7.0, -1.0], [7.0, 5.0], [-1.0, 5.0]]),
            ),
            "would take away all of slab-001",
        ),
    ] {
        let fixture = project_with_a_slab("[]");
        let error = refuse(&fixture, &change);
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn a_polygon_that_leaves_an_island_in_a_cut_out_or_nothing_of_it_is_an_invalid_change() {
    for (change, reason) in [
        (
            // A U round part of the slab beside the cut-out: the slab would keep an island.
            add(
                OutlineRing::Cutout(0),
                polygon(&[
                    [2.5, 1.2],
                    [5.0, 1.2],
                    [5.0, 2.8],
                    [2.5, 2.8],
                    [2.5, 2.4],
                    [4.5, 2.4],
                    [4.5, 1.6],
                    [2.5, 1.6],
                ]),
            ),
            "would leave an island of slab-001 inside cut-out 1",
        ),
        (
            subtract(
                OutlineRing::Cutout(0),
                polygon(&[[0.5, 0.5], [3.5, 0.5], [3.5, 3.5], [0.5, 3.5]]),
            ),
            "would take away all of cut-out 1 of slab-001",
        ),
        (
            // Apart from the cut-out.
            add(
                OutlineRing::Cutout(0),
                polygon(&[[4.0, 1.0], [5.0, 1.0], [5.0, 2.0], [4.0, 2.0]]),
            ),
            "would not join cut-out 1 of slab-001",
        ),
    ] {
        let fixture = project_with_a_slab(SQUARE_CUTOUT);
        let error = refuse(&fixture, &change);
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn a_polygon_without_area_or_crossing_itself_or_a_ring_the_slab_lacks_is_an_invalid_change() {
    for (change, reason) in [
        (
            add(OutlineRing::Outline, polygon(&[[5.0, 1.0], [8.0, 1.0]])),
            "the polygon must have at least 3 points",
        ),
        (
            add(
                OutlineRing::Outline,
                polygon(&[[5.0, 1.0], [8.0, 1.0], [11.0, 1.0]]),
            ),
            "the polygon must enclose an area",
        ),
        (
            add(
                OutlineRing::Outline,
                polygon(&[[5.0, 1.0], [8.0, 3.0], [8.0, 1.0], [5.0, 3.0]]),
            ),
            "the polygon crosses itself",
        ),
        (
            add(
                OutlineRing::Outline,
                polygon(&[[5.0, 1.0], [f64::NAN, 1.0], [8.0, 3.0]]),
            ),
            "the points of the polygon must be finite",
        ),
        (
            add(
                OutlineRing::Cutout(3),
                polygon(&[[5.0, 1.0], [8.0, 1.0], [8.0, 3.0]]),
            ),
            "slab-001 has no cut-out 4",
        ),
    ] {
        let fixture = project_with_a_slab(SQUARE_CUTOUT);
        let error = refuse(&fixture, &change);
        assert!(error.contains(reason), "{error}");
    }
}
