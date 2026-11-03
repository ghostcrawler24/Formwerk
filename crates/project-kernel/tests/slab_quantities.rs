//! Mengen der Decke (#318) at Seam A (ADR 0001): `areaGross`, `areaNet`, `perimeter`,
//! `edgeArea`, `volumeNet` and per layer `layer<n>Area` and `layer<n>Volume`, derived and
//! never stored, checked against values worked out by hand to 1e-6.

use std::f64::consts::PI;

use project_kernel::{
    ProjectSnapshot, ValidationSeverity, derive_project_outputs, load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The slab `slab-001` of 0.25 m on the ground Storey (top at 0) with `placement` (the inner
/// part of the object, after `coordinateFrame`) and `parameters` (after the thickness).
fn slab(placement: &str, parameters: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        format!(
            r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project",{placement}}},"parameters":{{"thickness":0.25{parameters}}}}}"#
        ),
    );
    fixture
}

fn quantity(snapshot: &ProjectSnapshot, name: &str) -> Option<f64> {
    derive_project_outputs(snapshot)
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "slab-001")
        .and_then(|summary| summary.quantity(name))
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).expect("test project should load");
    validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// `actual` is `expected` to 1e-6 (the quantities are rounded to 1e-6).
fn assert_quantity(snapshot: &ProjectSnapshot, name: &str, expected: f64) {
    let actual = quantity(snapshot, name).unwrap_or_else(|| panic!("no quantity {name}"));
    assert!(
        (actual - expected).abs() <= 1e-6,
        "{name} should be {expected}, is {actual}"
    );
}

/// 4 × 2 m with a half circle of radius 1 round (4, 1) on its right side.
const ARC_OUTLINE: &str = r#"[
    { "point": [0.0, 0.0], "bulge": 0.0 },
    { "point": [4.0, 0.0], "bulge": 1.0 },
    { "point": [4.0, 2.0], "bulge": 0.0 },
    { "point": [0.0, 2.0], "bulge": 0.0 }
]"#;

/// A square of 1 m from (0.5, 0.5), inside the left half.
const CUTOUT: &str = r#"[
    { "point": [0.5, 0.5], "bulge": 0.0 },
    { "point": [1.5, 0.5], "bulge": 0.0 },
    { "point": [1.5, 1.5], "bulge": 0.0 },
    { "point": [0.5, 1.5], "bulge": 0.0 }
]"#;

#[test]
fn a_flat_slab_with_an_arc_and_a_cut_out_has_the_quantities_worked_out_by_hand() {
    let fixture = slab(
        &format!(r#""outline":{ARC_OUTLINE},"cutouts":[{CUTOUT}]"#),
        "",
    );
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(errors(&fixture), Vec::<String>::new());
    // 4 × 2 m and the half circle of radius 1: 8 + pi / 2; less the cut-out of 1 m².
    assert_quantity(&snapshot, "areaGross", 8.0 + PI / 2.0);
    assert_quantity(&snapshot, "areaNet", 7.0 + PI / 2.0);
    // 4 (bottom) + 4 (top) + 2 (left) + pi (the half circle); the cut-out does not count.
    assert_quantity(&snapshot, "perimeter", 10.0 + PI);
    // The outline's length times 0.25 m, upright.
    assert_quantity(&snapshot, "edgeArea", (10.0 + PI) * 0.25);
    assert_quantity(&snapshot, "volumeNet", (7.0 + PI / 2.0) * 0.25);
    // One layer: all of it.
    assert_quantity(&snapshot, "layer1Area", 7.0 + PI / 2.0);
    assert_quantity(&snapshot, "layer1Volume", (7.0 + PI / 2.0) * 0.25);
    // What was there before stays: `area` is the net area, `volume` the net volume.
    assert_quantity(&snapshot, "area", 7.0 + PI / 2.0);
    assert_quantity(&snapshot, "volume", (7.0 + PI / 2.0) * 0.25);
    assert_quantity(&snapshot, "thickness", 0.25);
}

/// A divider at x = 2 and a slope of 2 % on the top layer on each side, falling towards the
/// divider (a valley): from (0, 1) towards +x on the left, from (4, 1) towards -x on the right.
/// Both lie at -0.04 m at the divider.
const VALLEY: &str = r#","slopeDividers":[{"from":[2.0,0.0],"to":[2.0,2.0]}],"slopes":[
    {"start":[0.0,1.0],"direction":[1.0,0.0],"slope":0.02,"layer":1},
    {"start":[4.0,1.0],"direction":[-1.0,0.0],"slope":0.02,"layer":1}
]"#;

#[test]
fn two_slope_areas_with_an_arc_and_a_cut_out_count_the_mean_thickness_of_each() {
    let fixture = slab(
        &format!(r#""outline":{ARC_OUTLINE},"cutouts":[{CUTOUT}]"#),
        VALLEY,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(errors(&fixture), Vec::<String>::new());
    // The plan does not change with the slope.
    assert_quantity(&snapshot, "areaGross", 8.0 + PI / 2.0);
    assert_quantity(&snapshot, "areaNet", 7.0 + PI / 2.0);
    assert_quantity(&snapshot, "perimeter", 10.0 + PI);
    // The top layer is the only one, flat at the bottom (-0.25 m) and sloped at its top, so
    // its thickness at (x, y) is 0.25 - 0.02 x on the left (x from 0) and 0.25 + 0.02 (x - 4)
    // on the right.
    //
    // Left, [0, 2] × [0, 2] less the cut-out [0.5, 1.5]²: area 4 - 1 = 3, the integral of x
    // over it 4 · 1 - 1 · 1 = 3, so the volume is 0.25 · 3 - 0.02 · 3 = 0.69.
    //
    // Right, [2, 4] × [0, 2] and the half circle: area 4 + pi / 2. Integral of x: 12 over the
    // rectangle (4 · 3), and over the half circle its area pi / 2 times the x of its centre,
    // 4 + 4 / (3 pi): 2 pi + 2 / 3. The volume is 0.25 · A + 0.02 · (∫x - 4 A) =
    // 1 + pi / 8 + 0.02 · (12 + 2 pi + 2 / 3 - 16 - 2 pi) = 1 + pi / 8 - 1 / 15.
    let volume = 0.69 + 1.0 + PI / 8.0 - 1.0 / 15.0;
    assert_quantity(&snapshot, "volumeNet", volume);
    assert_quantity(&snapshot, "volume", volume);
    assert_quantity(&snapshot, "layer1Volume", volume);
    assert_quantity(&snapshot, "layer1Area", 7.0 + PI / 2.0);
    // The edges: the thickness along an edge is that at its middle (the thickness grows
    // linearly along a straight piece, and along an arc to the centroid of the arc).
    // Bottom and top, 2 m on each side of the divider, at x = 1 (0.25 - 0.02 = 0.23) and at
    // x = 3 (0.25 - 0.02 = 0.23): 2 · (2 · 0.23 + 2 · 0.23) = 1.84. Left, 2 m at 0.25: 0.5.
    // The half circle, pi long, at the centroid of the arc, 2 / pi beyond x = 4:
    // pi · (0.25 + 0.02 · 2 / pi) = pi / 4 + 0.04.
    assert_quantity(&snapshot, "edgeArea", 1.84 + 0.5 + PI / 4.0 + 0.04);
}

#[test]
fn a_slope_on_the_whole_slab_keeps_its_thickness() {
    let fixture = slab(
        r#""outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,2.0],"bulge":0.0},{"point":[0.0,2.0],"bulge":0.0}]"#,
        r#","slopes":[{"start":[0.0,1.0],"direction":[1.0,0.0],"slope":0.05}]"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    // The whole slab tilts with the same thickness: 8 m² · 0.25 m.
    assert_quantity(&snapshot, "volumeNet", 2.0);
    assert_quantity(&snapshot, "edgeArea", 12.0 * 0.25);
}

/// The outline of `ARC_OUTLINE` with its last edge, from (0, 2) down to (0, 0), leaning 45°.
const LEANING_OUTLINE: &str = r#"[
    { "point": [0.0, 0.0], "bulge": 0.0 },
    { "point": [4.0, 0.0], "bulge": 1.0 },
    { "point": [4.0, 2.0], "bulge": 0.0 },
    { "point": [0.0, 2.0], "bulge": 0.0, "edgeAngle": 45.0 }
]"#;

#[test]
fn a_leaning_edge_takes_its_wedge_from_the_volume_of_two_slope_areas_with_an_arc_and_a_cut_out() {
    let fixture = slab(
        &format!(r#""outline":{LEANING_OUTLINE},"cutouts":[{CUTOUT}]"#),
        VALLEY,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(errors(&fixture), Vec::<String>::new());
    // The plan on the top face does not change.
    assert_quantity(&snapshot, "areaGross", 8.0 + PI / 2.0);
    assert_quantity(&snapshot, "areaNet", 7.0 + PI / 2.0);
    // The face of the left edge goes through the edge at the height of the top where the
    // slopes start (0), 45° into the slab: at the height z below it the slab lacks a strip
    // -z wide. Over x from 0 to 0.25 (the top lies at -0.02 x, below 0 but above -0.25) the
    // strip reaches from -0.25 up to -x, so the cross-section lacks the triangle
    // ∫ (0.25 - x) dx = 0.25² / 2 = 0.03125 m² along the 2 m of the edge: 0.0625 m³ (the
    // corners at (0, 0) and (0, 2) join upright faces, the cut-out lies farther in).
    let upright = 0.69 + 1.0 + PI / 8.0 - 1.0 / 15.0;
    assert_quantity(&snapshot, "volumeNet", upright - 0.0625);
    assert_quantity(&snapshot, "layer1Volume", upright - 0.0625);
    // The left edge's face is longer by 1 / cos(45°): 2 m · 0.25 m / cos(45°) instead of 0.5.
    assert_quantity(
        &snapshot,
        "edgeArea",
        1.84 + 2.0 * 0.25 / 45.0_f64.to_radians().cos() + PI / 4.0 + 0.04,
    );
}

#[test]
fn a_valley_with_a_leaning_edge_has_the_volume_of_its_body() {
    // The body of the same slab in `geometry-occt/tests/display_mesh.rs` has 2.855 m³: a valley
    // at x = 2, both halves of the whole slab (0.25 m) falling 2 % towards it from their far
    // edge, and the edge along y = 0 leaning 45° on both slope areas. At the depth d below the
    // top (0) the slab lacks a strip d wide; per metre along x 0.25 × d0 + 0.25² / 2 with
    // d0 = 0.02 × the distance from the far edge, in all 0.25 × 0.08 + 0.125 = 0.145 m³ of
    // 12 m² × 0.25 m = 3 m³.
    let fixture = slab(
        r#""outline":[{"point":[0.0,0.0],"bulge":0.0,"edgeAngle":45.0},{"point":[4.0,0.0],"bulge":0.0},{"point":[4.0,3.0],"bulge":0.0},{"point":[0.0,3.0],"bulge":0.0}]"#,
        r#","slopeDividers":[{"from":[2.0,0.0],"to":[2.0,3.0]}],"slopes":[{"start":[0.0,1.5],"direction":[1.0,0.0],"slope":0.02},{"start":[4.0,1.5],"direction":[-1.0,0.0],"slope":0.02}]"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    assert_quantity(&snapshot, "areaNet", 12.0);
    assert_quantity(&snapshot, "volumeNet", 2.855);
}
