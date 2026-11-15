//! „Umriss bearbeiten“ at the edges (#311) at Seam A (ADR 0001, ADR 0013): „Kante versetzen“
//! moves one edge of the outline or of a cut-out across itself, straight in parallel and an
//! arc concentrically, and its neighbours follow along their own line or circle; „Alle Kanten
//! versetzen“ does so with the whole ring, arcs included; „Kante krümmen“ bends an edge
//! through a point. A positive distance goes away from the area the ring encloses. Only the
//! slab's record changes, and an offset that would let the ring cross itself is an invalid
//! change.

use project_kernel::{
    ChangeOutcome, ChangeStatus, OutlineOperation, OutlineRing, ProjectChange, SlabOutlineEdit,
    apply_change, load_project, validate_project,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// The outline of 6 × 4 m from the origin, counter-clockwise.
const RECTANGLE: &str = r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#;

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

/// The ring `ring` (`[{ point, bulge }]`) as `(x, y, bulge)`.
fn entries(ring: &Value) -> Vec<(f64, f64, f64)> {
    ring.as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                entry["point"][0].as_f64().unwrap(),
                entry["point"][1].as_f64().unwrap(),
                entry["bulge"].as_f64().unwrap(),
            )
        })
        .collect()
}

/// `ring` holds the points and bulges `expected`, each within 1e-9.
#[track_caller]
fn assert_ring(ring: &Value, expected: &[(f64, f64, f64)]) {
    let actual = entries(ring);
    assert_eq!(actual.len(), expected.len(), "{ring}");
    for (entry, expected) in actual.iter().zip(expected) {
        assert!(
            (entry.0 - expected.0).abs() < 1e-9
                && (entry.1 - expected.1).abs() < 1e-9
                && (entry.2 - expected.2).abs() < 1e-9,
            "{ring}"
        );
    }
}

#[test]
fn an_edge_of_the_outline_offset_outwards_takes_its_neighbours_along() {
    let fixture = project_with_outline(RECTANGLE, "[]");

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 1,
                distance: 1.0,
            },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    assert_ring(
        &slab(&fixture)["placement"]["outline"],
        &[
            (0.0, 0.0, 0.0),
            (7.0, 0.0, 0.0),
            (7.0, 4.0, 0.0),
            (0.0, 4.0, 0.0),
        ],
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

/// The outline of 6 × 4 m with an oriel: the edge from (6, 0) to (6, 4) an arc of radius 2.5
/// round (4.5, 2), bulge 0.5.
const ORIEL: &str = r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.5},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#;

#[test]
fn an_arc_offset_outwards_stays_on_its_centre_and_its_neighbours_reach_it_along_their_lines() {
    let fixture = project_with_outline(ORIEL, "[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 1,
                distance: 1.0,
            },
        ),
    );

    // Radius 3.5 round (4.5, 2): y = 0 and y = 4 cross it at x = 4.5 + √(3.5² − 2²); the
    // bulge is the tangent of half the angle under which the centre sees half the arc.
    let x = 4.5 + 8.25_f64.sqrt();
    let bulge = (2.0 / 3.5) / (1.0 + 8.25_f64.sqrt() / 3.5);
    assert_ring(
        &slab(&fixture)["placement"]["outline"],
        &[
            (0.0, 0.0, 0.0),
            (x, 0.0, bulge),
            (x, 4.0, 0.0),
            (0.0, 4.0, 0.0),
        ],
    );
}

#[test]
fn an_edge_offset_from_a_neighbour_going_on_along_its_line_is_joined_by_a_straight_piece() {
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[3.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        "[]",
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 1,
                distance: 1.0,
            },
        ),
    );

    assert_ring(
        &slab(&fixture)["placement"]["outline"],
        &[
            (0.0, 0.0, 0.0),
            (3.0, 0.0, 0.0),
            (3.0, -1.0, 0.0),
            (6.0, -1.0, 0.0),
            (6.0, 4.0, 0.0),
            (0.0, 4.0, 0.0),
        ],
    );
}

#[test]
fn all_edges_offset_outwards_take_the_arc_along() {
    let fixture = project_with_outline(ORIEL, "[]");

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetAll { distance: 1.0 },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    // Radius 3.5 round (4.5, 2): y = −1 and y = 5 cross it at x = 4.5 + √(3.5² − 3²).
    let x = 4.5 + 3.25_f64.sqrt();
    let bulge = (3.0 / 3.5) / (1.0 + 3.25_f64.sqrt() / 3.5);
    assert_ring(
        &slab(&fixture)["placement"]["outline"],
        &[
            (-1.0, -1.0, 0.0),
            (x, -1.0, bulge),
            (x, 5.0, 0.0),
            (-1.0, 5.0, 0.0),
        ],
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn all_edges_of_the_outline_offset_inwards_and_of_a_circular_cut_out_outwards() {
    let fixture = project_with_outline(
        RECTANGLE,
        r#"[[{"point":[3.0,2.0],"bulge":1.0},{"point":[4.0,2.0],"bulge":1.0}]]"#,
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetAll { distance: -1.0 },
        ),
    );
    accept(
        &fixture,
        &edit(
            OutlineRing::Cutout(0),
            OutlineOperation::OffsetAll { distance: 0.25 },
        ),
    );

    let slab = slab(&fixture);
    assert_ring(
        &slab["placement"]["outline"],
        &[
            (1.0, 1.0, 0.0),
            (5.0, 1.0, 0.0),
            (5.0, 3.0, 0.0),
            (1.0, 3.0, 0.0),
        ],
    );
    assert_ring(
        &slab["placement"]["cutouts"][0],
        &[(2.75, 2.0, 1.0), (4.25, 2.0, 1.0)],
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn an_edge_of_a_cut_out_offset_beyond_the_outline_makes_an_indentation() {
    let fixture = project_with_outline(
        RECTANGLE,
        r#"[[{"point":[4.0,1.0],"bulge":0.0},{"point":[5.0,1.0],"bulge":0.0},{"point":[5.0,3.0],"bulge":0.0},{"point":[4.0,3.0],"bulge":0.0}]]"#,
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Cutout(0),
            OutlineOperation::OffsetEdge {
                edge: 1,
                distance: 2.0,
            },
        ),
    );

    let slab = slab(&fixture);
    assert_ring(
        &slab["placement"]["outline"],
        &[
            (0.0, 0.0, 0.0),
            (6.0, 0.0, 0.0),
            (6.0, 1.0, 0.0),
            (4.0, 1.0, 0.0),
            (4.0, 3.0, 0.0),
            (6.0, 3.0, 0.0),
            (6.0, 4.0, 0.0),
            (0.0, 4.0, 0.0),
        ],
    );
    assert_eq!(slab["placement"].get("cutouts"), None);
}

#[test]
fn a_straight_edge_bent_through_a_point_becomes_an_arc_and_one_on_the_chord_straight_again() {
    let fixture = project_with_outline(RECTANGLE, "[]");

    let outcome = accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::CurveEdge {
                edge: 1,
                through: [8.0, 2.0],
            },
        ),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    // The half circle round (6, 2), counter-clockwise from (6, 0) to (6, 4).
    assert_ring(
        &slab(&fixture)["placement"]["outline"],
        &[
            (0.0, 0.0, 0.0),
            (6.0, 0.0, 1.0),
            (6.0, 4.0, 0.0),
            (0.0, 4.0, 0.0),
        ],
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::CurveEdge {
                edge: 1,
                through: [6.0, 1.0],
            },
        ),
    );

    assert_ring(
        &slab(&fixture)["placement"]["outline"],
        &[
            (0.0, 0.0, 0.0),
            (6.0, 0.0, 0.0),
            (6.0, 4.0, 0.0),
            (0.0, 4.0, 0.0),
        ],
    );
}

#[test]
fn an_offset_that_lets_the_ring_cross_itself_or_an_edge_that_is_not_there_is_an_invalid_change() {
    // A slab in the shape of a U, open at the top between x = 2 and x = 4.
    const U: &str = r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[4.0,4.0],"bulge":0.0},{"point":[4.0,1.0],"bulge":0.0},{"point":[2.0,1.0],"bulge":0.0},{"point":[2.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#;
    for (outline, cutouts, ring, operation, reason) in [
        (
            U,
            "[]",
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 3,
                distance: 3.0,
            },
            "the outline of slab-001 would cross itself",
        ),
        (
            RECTANGLE,
            "[]",
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 1,
                distance: -7.0,
            },
            "the outline of slab-001 would cross itself",
        ),
        (
            RECTANGLE,
            "[]",
            OutlineRing::Outline,
            OutlineOperation::OffsetAll { distance: -2.5 },
            "the outline of slab-001 would cross itself",
        ),
        (
            RECTANGLE,
            r#"[[{"point":[3.0,2.0],"bulge":1.0},{"point":[4.0,2.0],"bulge":1.0}]]"#,
            OutlineRing::Cutout(0),
            OutlineOperation::OffsetAll { distance: -0.5 },
            "cut-out 1 of slab-001 cannot be offset by -0.5 m: an arc would shrink to nothing",
        ),
        (
            RECTANGLE,
            "[]",
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 4,
                distance: 1.0,
            },
            "slab-001 has no edge 4 in its outline",
        ),
        (
            RECTANGLE,
            "[]",
            OutlineRing::Outline,
            OutlineOperation::CurveEdge {
                edge: 1,
                through: [6.0, 5.0],
            },
            "no arc of edge 1 in the outline of slab-001 runs through (6, 5)",
        ),
    ] {
        let fixture = project_with_outline(outline, cutouts);
        let files = fixture.files();

        let error = apply_change(fixture.path(), &edit(ring, operation)).unwrap_err();

        assert!(error.to_string().contains(reason), "{error}");
        assert_eq!(fixture.files(), files);
    }
}
