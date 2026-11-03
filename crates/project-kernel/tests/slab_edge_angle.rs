//! Kantenwinkel (#313) at Seam A (ADR 0001, ADR 0013): each edge of the outline and of the
//! cut-outs of a slab is upright or leans by its own angle, `edgeAngle` in degrees at the
//! point the edge starts at (none = upright), from -80° to 80°. „Kantenwinkel setzen“ is an
//! operation of „Umriss bearbeiten“; the other operations keep the angle with its edge.

use project_kernel::{
    ChangeOutcome, ChangeStatus, EdgeAngleSetting, ObjectTransform, OutlineOperation, OutlinePoint,
    OutlineRing, ProjectChange, ProjectKernelError, SlabOutlineEdit, Transformation,
    ValidationSeverity, apply_change, derive_project_outputs, load_project, validate_project,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// The outline of 6 × 4 m from the origin, counter-clockwise.
const RECTANGLE: &str = r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#;

/// A slab 0.25 m thick with the outline `outline` and the cut-outs `cutouts` (both JSON).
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

/// „Kantenwinkel setzen“ at edge `edge` of `ring`.
fn set_angle(ring: OutlineRing, edge: usize, angle: f64) -> ProjectChange {
    edit(ring, OutlineOperation::SetEdgeAngle { edge, angle })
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

/// The `edgeAngle` of each point of `ring`, `None` where it has none.
fn angles(ring: &Value) -> Vec<Option<f64>> {
    ring.as_array()
        .unwrap()
        .iter()
        .map(|entry| entry.get("edgeAngle").map(|angle| angle.as_f64().unwrap()))
        .collect()
}

/// The `[x, y]` of each point of `ring`.
fn points(ring: &Value) -> Vec<[f64; 2]> {
    ring.as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            [
                entry["point"][0].as_f64().unwrap(),
                entry["point"][1].as_f64().unwrap(),
            ]
        })
        .collect()
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn an_edge_angle_is_stored_at_the_point_the_edge_starts_at() {
    let fixture = project_with_outline(RECTANGLE, "[]");

    accept(&fixture, &set_angle(OutlineRing::Outline, 1, 30.0));

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(angles(outline), [None, Some(30.0), None, None]);
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn an_edge_angle_of_0_makes_the_edge_upright_again_without_a_field() {
    let fixture = project_with_outline(RECTANGLE, "[]");
    accept(&fixture, &set_angle(OutlineRing::Outline, 2, -45.0));

    accept(&fixture, &set_angle(OutlineRing::Outline, 2, 0.0));

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(angles(outline), [None, None, None, None]);
}

/// The rectangle with an edge angle of 30° at its edge 1, from (6, 0) to (6, 4), and of -20°
/// at its edge 3.
const LEANING_RECTANGLE: &str = r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0,"edgeAngle":30.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0,"edgeAngle":-20.0}]"#;

#[test]
fn an_edge_angle_stays_with_its_edge_when_the_edge_is_offset() {
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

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

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(points(outline)[1], [7.0, 0.0]);
    assert_eq!(angles(outline), [None, Some(30.0), None, Some(-20.0)]);
}

#[test]
fn all_edge_angles_stay_when_all_edges_are_offset() {
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetAll { distance: -0.5 },
        ),
    );

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(points(outline)[0], [0.5, 0.5]);
    assert_eq!(angles(outline), [None, Some(30.0), None, Some(-20.0)]);
}

#[test]
fn an_edge_angle_stays_with_its_edge_when_the_edge_is_curved() {
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::CurveEdge {
                edge: 1,
                through: [7.0, 2.0],
            },
        ),
    );

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(angles(outline), [None, Some(30.0), None, Some(-20.0)]);
}

#[test]
fn a_point_inserted_into_a_leaning_edge_leaves_both_parts_leaning() {
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::InsertPoint {
                edge: 1,
                point: [6.0, 1.0],
            },
        ),
    );

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(
        angles(outline),
        [None, Some(30.0), Some(30.0), None, Some(-20.0)]
    );
}

#[test]
fn moving_or_deleting_a_point_keeps_the_angles_of_the_edges_that_stay() {
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::MovePoint {
                index: 2,
                to: [7.0, 5.0],
            },
        ),
    );
    assert_eq!(
        angles(&slab(&fixture)["placement"]["outline"]),
        [None, Some(30.0), None, Some(-20.0)]
    );

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::DeletePoint { index: 2 },
        ),
    );
    // The edge before the deleted point runs on to the next one with its angle.
    assert_eq!(
        angles(&slab(&fixture)["placement"]["outline"]),
        [None, Some(30.0), Some(-20.0)]
    );
}

/// A cut-out of 1 × 1 m at (2, 1), its edge 2 (from (3, 2) to (2, 2)) leaning by 15°.
const LEANING_CUTOUT: &str = r#"[[{"point":[2.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,2.0],"bulge":0.0,"edgeAngle":15.0},{"point":[2.0,2.0],"bulge":0.0}]]"#;

/// The rectangle from `[x0, y0]` to `[x1, y1]` as a drawn polygon without edge angles.
fn drawn_rectangle([x0, y0]: [f64; 2], [x1, y1]: [f64; 2]) -> Vec<OutlinePoint> {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec()
}

#[test]
fn edge_angles_stay_with_their_edges_when_a_polygon_is_added_or_subtracted() {
    // #310 with #313: the rings of the result carry no angles of their own, each piece takes
    // that of the piece it lies along; the pieces of the drawn polygon are upright.
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::AddPolygon {
                ring: drawn_rectangle([2.0, 3.0], [4.0, 5.0]),
            },
        ),
    );
    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::SubtractPolygon {
                ring: drawn_rectangle([5.0, 1.0], [7.0, 2.0]),
            },
        ),
    );

    let outline = &slab(&fixture)["placement"]["outline"];
    let mut leaning: Vec<([f64; 2], f64)> = points(outline)
        .into_iter()
        .zip(angles(outline))
        .filter_map(|(point, angle)| Some((point, angle?)))
        .collect();
    leaning.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    // The right edge, cut in two by the notch, leans 30° on both parts, the left -20°.
    assert_eq!(
        leaning,
        [([0.0, 4.0], -20.0), ([6.0, 0.0], 30.0), ([6.0, 2.0], 30.0)]
    );
}

#[test]
fn an_edge_of_a_cut_out_leans_and_keeps_its_angle_when_the_outline_changes() {
    let fixture = project_with_outline(RECTANGLE, "[]");
    fixture.write(
        SLAB_001,
        slab(&fixture)
            .to_string()
            .replace(r#""cutouts":[]"#, &format!(r#""cutouts":{LEANING_CUTOUT}"#)),
    );

    accept(&fixture, &set_angle(OutlineRing::Cutout(0), 0, -10.0));
    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 0,
                distance: 1.0,
            },
        ),
    );

    let cutout = &slab(&fixture)["placement"]["cutouts"][0];
    assert_eq!(angles(cutout), [Some(-10.0), None, Some(15.0), None]);
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn a_leaning_cut_out_that_becomes_an_indentation_keeps_its_angles_in_the_outline() {
    let fixture = project_with_outline(LEANING_RECTANGLE, LEANING_CUTOUT);

    // The edge from (0, 4) to (0, 0) goes in to x = 2.5, through the cut-out.
    accept(
        &fixture,
        &edit(
            OutlineRing::Outline,
            OutlineOperation::OffsetEdge {
                edge: 3,
                distance: -2.5,
            },
        ),
    );

    let placement = &slab(&fixture)["placement"];
    assert!(placement.get("cutouts").is_none(), "{placement}");
    let outline = &placement["outline"];
    let leaning: Vec<([f64; 2], f64)> = points(outline)
        .into_iter()
        .zip(angles(outline))
        .filter_map(|(point, angle)| angle.map(|angle| (point, angle)))
        .collect();
    // The edge of the cut-out runs the other way round in the outline, from (2.5, 2) to
    // (3, 2); the edge offset in is cut in two by the indentation.
    assert_eq!(
        leaning,
        [
            ([6.0, 0.0], 30.0),
            ([2.5, 4.0], -20.0),
            ([2.5, 2.0], 15.0),
            ([2.5, 1.0], -20.0),
        ],
        "{outline}"
    );
}

#[test]
fn mirroring_or_rotating_a_slab_keeps_its_edge_angles() {
    let fixture = project_with_outline(LEANING_RECTANGLE, LEANING_CUTOUT);

    for transformation in [
        Transformation::Mirror {
            axis: [[0.0, 0.0], [0.0, 1.0]],
        },
        Transformation::Rotate {
            centre: [0.0, 0.0],
            angle: 90.0,
        },
    ] {
        accept(
            &fixture,
            &ProjectChange::TransformObjects(ObjectTransform {
                entity_ids: vec!["slab-001".to_string()],
                transformation,
                copies: 0,
            }),
        );
    }

    let placement = &slab(&fixture)["placement"];
    assert_eq!(
        angles(&placement["outline"]),
        [None, Some(30.0), None, Some(-20.0)]
    );
    assert_eq!(
        angles(&placement["cutouts"][0]),
        [None, None, Some(15.0), None]
    );
}

#[test]
fn an_edge_angle_beyond_80_degrees_is_a_validation_error_and_an_invalid_change() {
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0,"edgeAngle":80.5},{"point":[6.0,0.0],"bulge":0.0,"edgeAngle":80.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        r#"[[{"point":[2.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0,"edgeAngle":-90.0},{"point":[3.0,2.0],"bulge":0.0},{"point":[2.0,2.0],"bulge":0.0}]]"#,
    );

    assert_eq!(
        errors(&fixture),
        [
            "slab slab-001 placement.outline edge 1 edgeAngle must lie between -80° and 80°, not 80.5°",
            "slab slab-001 cut-out 1 edge 2 edgeAngle must lie between -80° and 80°, not -90°",
        ]
    );
    let refused = apply_change(fixture.path(), &set_angle(OutlineRing::Outline, 2, -81.0));
    assert!(
        matches!(refused, Err(ProjectKernelError::InvalidChange { .. })),
        "{refused:?}"
    );
}

#[test]
fn an_arc_has_no_edge_angle_of_its_own() {
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.5},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        "[]",
    );

    let refused = apply_change(fixture.path(), &set_angle(OutlineRing::Outline, 1, 20.0));

    assert!(
        refused
            .as_ref()
            .is_err_and(|error| error.to_string().contains("only a straight edge leans")),
        "{refused:?}"
    );
}

#[test]
fn edges_that_lean_so_far_that_the_bottom_face_crosses_itself_are_a_validation_error() {
    // 0.25 m thick, a strip 0.2 m wide: both long edges lean 45° in, and meet 0.1 m down.
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0,"edgeAngle":45.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,0.2],"bulge":0.0,"edgeAngle":45.0},{"point":[0.0,0.2],"bulge":0.0}]"#,
        "[]",
    );

    assert_eq!(
        errors(&fixture),
        [
            "slab slab-001 placement.outline leans so far at its edge angles that it would cross itself at the bottom face"
        ]
    );
}

#[test]
fn the_volume_and_bounding_box_of_a_slab_follow_its_leaning_edges() {
    // Edge 1 (x = 6) leans 30° in at the bottom, 0.25 m down; edge 3 (x = 0) 20° out.
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    let outputs = derive_project_outputs(&load_project(fixture.path()).unwrap());

    let inward = 0.25 * 30.0_f64.to_radians().tan();
    let outward = 0.25 * 20.0_f64.to_radians().tan();
    let volume = outputs.quantity_summaries()[0].quantities()["volume"];
    // A prism of 4 m depth whose width runs from 6 m at the top to 6 - in + out at the bottom.
    let expected = 4.0 * 0.25 * (6.0 + (outward - inward) / 2.0);
    assert!((volume - expected).abs() < 1e-6, "{volume} {expected}");
    let bounds = outputs.bounding_geometry()[0].bounding_box();
    assert!((bounds.min()[0] + outward).abs() < 1e-9, "{bounds:?}");
    assert_eq!(bounds.max(), &[6.0, 4.0, 0.0]);
    assert_eq!(bounds.min()[2], -0.25);
}

/// „Kantenwinkel setzen“ for all of `settings` at once (the ring of the edit is not read).
fn set_angles(settings: &[(OutlineRing, usize, Option<f64>)]) -> ProjectChange {
    edit(
        OutlineRing::Outline,
        OutlineOperation::SetEdgeAngles {
            angles: settings
                .iter()
                .map(|&(ring, edge, angle)| EdgeAngleSetting { ring, edge, angle })
                .collect(),
        },
    )
}

#[test]
fn several_edge_angles_of_the_outline_and_a_cut_out_are_set_in_one_change() {
    let fixture = project_with_outline(
        RECTANGLE,
        r#"[[{"point":[2.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,2.0],"bulge":0.0},{"point":[2.0,2.0],"bulge":0.0}]]"#,
    );

    accept(
        &fixture,
        &set_angles(&[
            (OutlineRing::Outline, 1, Some(30.0)),
            (OutlineRing::Outline, 3, Some(-20.0)),
            (OutlineRing::Cutout(0), 2, Some(15.0)),
        ]),
    );

    let record = slab(&fixture);
    assert_eq!(
        angles(&record["placement"]["outline"]),
        [None, Some(30.0), None, Some(-20.0)]
    );
    assert_eq!(
        angles(&record["placement"]["cutouts"][0]),
        [None, None, Some(15.0), None]
    );
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn no_angle_in_a_setting_makes_the_edge_upright_and_removes_its_field() {
    let fixture = project_with_outline(LEANING_RECTANGLE, "[]");

    accept(
        &fixture,
        &set_angles(&[
            (OutlineRing::Outline, 1, None),
            (OutlineRing::Outline, 2, Some(10.0)),
        ]),
    );

    let outline = &slab(&fixture)["placement"]["outline"];
    assert_eq!(angles(outline), [None, None, Some(10.0), Some(-20.0)]);
}

#[test]
fn settings_with_one_invalid_angle_change_nothing() {
    let fixture = project_with_outline(
        r#"[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.5},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]"#,
        "[]",
    );
    let before = slab(&fixture);

    for bad in [
        (OutlineRing::Outline, 1, Some(20.0)),   // an arc
        (OutlineRing::Outline, 2, Some(80.5)),   // beyond 80°
        (OutlineRing::Outline, 3, Some(-81.0)),  // beyond -80°
        (OutlineRing::Outline, 9, Some(10.0)),   // no such edge
        (OutlineRing::Cutout(0), 0, Some(10.0)), // no such cut-out
    ] {
        let refused = apply_change(
            fixture.path(),
            &set_angles(&[(OutlineRing::Outline, 0, Some(10.0)), bad]),
        );
        assert!(
            matches!(refused, Err(ProjectKernelError::InvalidChange { .. })),
            "{bad:?}: {refused:?}"
        );
        assert_eq!(slab(&fixture), before);
    }
}
