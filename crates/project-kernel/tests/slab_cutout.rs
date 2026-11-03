//! „Aussparung anlegen“ (#307) at Seam A (ADR 0001, ADR 0013): a ring drawn over a slab
//! becomes a cut-out in its record (`placement.cutouts`) and nowhere else; the kernel keeps
//! the cut-outs apart and inside the outline: one that overlaps another merges with it, one
//! that touches the outline becomes part of it (an indentation), one outside is an invalid
//! change, and a file with cut-outs that overlap or touch the outline is a Validation Error.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewSlabCutout, OutlinePoint, ProjectChange, ValidationSeverity,
    apply_change, load_project, validate_project,
};
use serde_json::{Value, json};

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

/// „Aussparung anlegen“ in slab-001 with the straight ring through `points`.
fn cut_out(points: &[[f64; 2]]) -> ProjectChange {
    ProjectChange::CreateSlabCutout(NewSlabCutout {
        slab_id: "slab-001".to_string(),
        ring: points
            .iter()
            .map(|&point| OutlinePoint { point, bulge: 0.0 })
            .collect(),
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
fn a_cut_out_inside_the_slab_goes_into_its_record_and_nowhere_else() {
    let fixture = project_with_a_slab("[]");

    let outcome = accept(
        &fixture,
        &cut_out(&[[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]),
    );

    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    let slab = slab(&fixture);
    assert_eq!(
        slab["placement"]["cutouts"],
        json!([[
            { "point": [1.0, 1.0], "bulge": 0.0 },
            { "point": [2.0, 1.0], "bulge": 0.0 },
            { "point": [2.0, 2.0], "bulge": 0.0 },
            { "point": [1.0, 2.0], "bulge": 0.0 }
        ]])
    );
    assert_eq!(
        points(&slab["placement"]["outline"]),
        [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn a_cut_out_that_overlaps_another_merges_with_it_in_its_place() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,3.0],"bulge":0.0},{"point":[1.0,3.0],"bulge":0.0}],
            [{"point":[4.5,0.5],"bulge":0.0},{"point":[5.5,0.5],"bulge":0.0},{"point":[5.5,1.5],"bulge":0.0},{"point":[4.5,1.5],"bulge":0.0}]]"#,
    );

    accept(
        &fixture,
        &cut_out(&[[2.0, 2.0], [4.0, 2.0], [4.0, 3.5], [2.0, 3.5]]),
    );

    let slab = slab(&fixture);
    let cutouts = slab["placement"]["cutouts"].as_array().unwrap();
    assert_eq!(cutouts.len(), 2);
    assert_eq!(
        points(&cutouts[0]),
        [
            [1.0, 1.0],
            [3.0, 1.0],
            [3.0, 2.0],
            [4.0, 2.0],
            [4.0, 3.5],
            [2.0, 3.5],
            [2.0, 3.0],
            [1.0, 3.0]
        ]
    );
    assert_eq!(
        points(&cutouts[1]),
        [[4.5, 0.5], [5.5, 0.5], [5.5, 1.5], [4.5, 1.5]]
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn a_cut_out_that_touches_the_outline_becomes_an_indentation_of_it() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[2.0,1.0],"bulge":0.0},{"point":[2.0,2.0],"bulge":0.0},{"point":[1.0,2.0],"bulge":0.0}]]"#,
    );

    let outcome = accept(
        &fixture,
        &cut_out(&[[4.0, 1.0], [6.0, 1.0], [6.0, 3.0], [4.0, 3.0]]),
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
            [6.0, 3.0],
            [6.0, 4.0],
            [0.0, 4.0]
        ]
    );
    assert_eq!(
        points(&slab["placement"]["cutouts"][0]),
        [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0], [1.0, 2.0]]
    );
    assert!(validate_project(&load_project(fixture.path()).unwrap()).is_success());
}

#[test]
fn an_indentation_runs_the_way_the_outline_ran_from_its_first_point() {
    // The outline of the slab clockwise; the indentation keeps that and its first point.
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        SLAB_001,
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","name":"Decke","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0}]},"parameters":{"thickness":0.25}}"#,
    );

    accept(
        &fixture,
        &cut_out(&[[4.0, 1.0], [6.0, 1.0], [6.0, 3.0], [4.0, 3.0]]),
    );

    assert_eq!(
        points(&slab(&fixture)["placement"]["outline"]),
        [
            [0.0, 0.0],
            [0.0, 4.0],
            [6.0, 4.0],
            [6.0, 3.0],
            [4.0, 3.0],
            [4.0, 1.0],
            [6.0, 1.0],
            [6.0, 0.0]
        ]
    );
}

#[test]
fn a_cut_out_that_merges_with_one_and_touches_the_outline_takes_it_into_the_indentation() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[3.0,1.0],"bulge":0.0},{"point":[5.0,1.0],"bulge":0.0},{"point":[5.0,2.0],"bulge":0.0},{"point":[3.0,2.0],"bulge":0.0}]]"#,
    );

    accept(
        &fixture,
        &cut_out(&[[4.0, 1.0], [6.0, 1.0], [6.0, 2.0], [4.0, 2.0]]),
    );

    let slab = slab(&fixture);
    assert_eq!(
        points(&slab["placement"]["outline"]),
        [
            [0.0, 0.0],
            [6.0, 0.0],
            [6.0, 1.0],
            [3.0, 1.0],
            [3.0, 2.0],
            [6.0, 2.0],
            [6.0, 4.0],
            [0.0, 4.0]
        ]
    );
    assert_eq!(slab["placement"].get("cutouts"), None);
}

#[test]
fn a_cut_out_outside_the_slab_or_beyond_its_outline_is_an_invalid_change() {
    for (ring, reason) in [
        (
            [[7.0, 1.0], [8.0, 1.0], [8.0, 2.0], [7.0, 2.0]],
            "the cut-out lies outside slab-001",
        ),
        (
            [[5.0, 1.0], [7.0, 1.0], [7.0, 2.0], [5.0, 2.0]],
            "the cut-out reaches beyond the outline of slab-001",
        ),
        (
            [[2.0, 0.0], [3.0, 0.0], [3.0, 4.0], [2.0, 4.0]],
            "the cut-out would cut slab-001 in pieces",
        ),
        (
            [[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]],
            "the cut-out would take away all of slab-001",
        ),
        (
            [[5.0, 2.0], [6.0, 3.0], [5.0, 3.0], [5.0, 2.0]],
            "the cut-out crosses itself",
        ),
    ] {
        let fixture = project_with_a_slab("[]");
        let files = fixture.files();

        let error = apply_change(fixture.path(), &cut_out(&ring)).unwrap_err();

        assert!(error.to_string().contains(reason), "{error}");
        assert_eq!(fixture.files(), files);
    }
}

#[test]
fn a_cut_out_with_an_arc_is_refused_until_arcs_are_cut() {
    let fixture = project_with_a_slab("[]");

    let error = apply_change(
        fixture.path(),
        &ProjectChange::CreateSlabCutout(NewSlabCutout {
            slab_id: "slab-001".to_string(),
            ring: vec![
                OutlinePoint {
                    point: [2.0, 2.0],
                    bulge: 1.0,
                },
                OutlinePoint {
                    point: [3.0, 2.0],
                    bulge: 1.0,
                },
            ],
        }),
    )
    .unwrap_err();

    assert!(error.to_string().contains("arc"), "{error}");
}

#[test]
fn a_file_with_cut_outs_that_overlap_or_touch_the_outline_is_a_validation_error() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,3.0],"bulge":0.0},{"point":[1.0,3.0],"bulge":0.0}],
            [{"point":[2.0,2.0],"bulge":0.0},{"point":[4.0,2.0],"bulge":0.0},{"point":[4.0,3.5],"bulge":0.0},{"point":[2.0,3.5],"bulge":0.0}],
            [{"point":[5.0,1.0],"bulge":0.0},{"point":[6.0,1.0],"bulge":0.0},{"point":[6.0,2.0],"bulge":0.0},{"point":[5.0,2.0],"bulge":0.0}],
            [{"point":[5.0,3.0],"bulge":0.0},{"point":[7.0,3.0],"bulge":0.0},{"point":[7.0,3.5],"bulge":0.0},{"point":[5.0,3.5],"bulge":0.0}]]"#,
    );

    let report = validate_project(&load_project(fixture.path()).unwrap());

    let errors: Vec<&str> = report
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert_eq!(
        errors,
        [
            "slab slab-001 cut-out 2 overlaps or touches cut-out 1",
            "slab slab-001 cut-out 3 touches placement.outline",
            "slab slab-001 cut-out 4 must lie inside placement.outline",
        ]
    );
}

#[test]
fn the_area_of_a_slab_leaves_its_cut_outs_out() {
    let fixture = project_with_a_slab(
        r#"[[{"point":[1.0,1.0],"bulge":0.0},{"point":[3.0,1.0],"bulge":0.0},{"point":[3.0,2.5],"bulge":0.0},{"point":[1.0,2.5],"bulge":0.0}]]"#,
    );

    let slabs = project_kernel::derive_slab_parameters(&load_project(fixture.path()).unwrap());

    assert_eq!(slabs[0].cutouts().len(), 1);
    assert!((slabs[0].area() - 21.0).abs() < 1e-9, "{}", slabs[0].area());
}
