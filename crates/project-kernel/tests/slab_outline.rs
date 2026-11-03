//! Decke als Umriss (#303, ADR 0013): the outline of a slab in `placement.outline`, a closed
//! ring of points with the bulge of the piece to the next point, its checks, the old rectangle
//! from `parameters.size`, and the typed slab parameters with their cache key (ADR 0004).
//! Arcs in the outline and the circle as two points with bulge 1 (#304).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use project_kernel::{
    ProjectSnapshot, ValidationSeverity, derive_project_outputs, derive_slab_parameters,
    load_project, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An L of six points, 4 × 3 m without the 2 × 1 m corner at the top right: 10 m².
const L_OUTLINE: &str = r#"[
    { "point": [0.0, 0.0], "bulge": 0.0 },
    { "point": [4.0, 0.0], "bulge": 0.0 },
    { "point": [4.0, 2.0], "bulge": 0.0 },
    { "point": [2.0, 2.0], "bulge": 0.0 },
    { "point": [2.0, 3.0], "bulge": 0.0 },
    { "point": [0.0, 3.0], "bulge": 0.0 }
]"#;

/// The slab `slab-001` of 0.25 m with `placement` and the extra `parameters` (after the
/// thickness), on the ground Storey.
fn write_slab(fixture: &ProjectFixture, placement: &str, parameters: &str) {
    fixture.write(
        "objects/slab-001/object.json",
        format!(
            r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{placement},"parameters":{{"thickness":0.25{parameters}}}}}"#
        ),
    );
}

/// The slab `slab-001` with the outline `outline` (JSON).
fn slab_with_outline(outline: &str) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    write_slab(
        &fixture,
        &format!(r#"{{"coordinateFrame":"project","outline":{outline}}}"#),
        "",
    );
    fixture
}

/// The messages of the Validation Errors of `fixture` about `slab-001`.
fn slab_errors(fixture: &ProjectFixture) -> Vec<String> {
    let snapshot = load_project(fixture.path()).expect("test project should load");
    validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .filter(|diagnostic| diagnostic.message().contains("slab-001"))
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// A ring of straight pieces through `points`.
fn ring(points: &[[f64; 2]]) -> String {
    let points: Vec<String> = points
        .iter()
        .map(|[x, y]| format!(r#"{{ "point": [{x:?}, {y:?}], "bulge": 0.0 }}"#))
        .collect();
    format!("[{}]", points.join(", "))
}

#[test]
fn a_slab_with_a_closed_outline_of_straight_pieces_is_valid() {
    let fixture = slab_with_outline(L_OUTLINE);

    assert_eq!(slab_errors(&fixture), Vec::<String>::new());
}

#[test]
fn an_outline_of_fewer_than_three_points_is_a_validation_error() {
    let fixture = slab_with_outline(&ring(&[[0.0, 0.0], [4.0, 0.0]]));

    assert_eq!(
        slab_errors(&fixture),
        ["slab slab-001 placement.outline must have at least 3 points"]
    );
}

#[test]
fn an_outline_without_area_is_a_validation_error() {
    // Three points on one line.
    let fixture = slab_with_outline(&ring(&[[0.0, 0.0], [2.0, 0.0], [4.0, 0.0]]));

    assert_eq!(
        slab_errors(&fixture),
        ["slab slab-001 placement.outline must enclose an area"]
    );
}

#[test]
fn an_outline_that_crosses_itself_is_a_validation_error() {
    for (about, points) in [
        // A bow tie: the second piece crosses the fourth.
        (
            "bow tie",
            vec![[0.0, 0.0], [4.0, 3.0], [4.0, 0.0], [0.0, 3.0]],
        ),
        // A corner lies on another piece.
        (
            "touching",
            vec![[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [2.0, 0.0], [0.0, 3.0]],
        ),
        // The same point twice in a row.
        (
            "repeated point",
            vec![[0.0, 0.0], [4.0, 0.0], [4.0, 0.0], [4.0, 3.0]],
        ),
    ] {
        let fixture = slab_with_outline(&ring(&points));

        assert_eq!(
            slab_errors(&fixture),
            ["slab slab-001 placement.outline crosses itself"],
            "{about}"
        );
    }
}

/// A ring through `points`, each `(point, bulge of the piece to the next one)`.
fn ring_with_bulges(points: &[([f64; 2], f64)]) -> String {
    let points: Vec<String> = points
        .iter()
        .map(|([x, y], bulge)| format!(r#"{{ "point": [{x:?}, {y:?}], "bulge": {bulge:?} }}"#))
        .collect();
    format!("[{}]", points.join(", "))
}

#[test]
fn an_outline_with_arcs_is_valid_and_its_area_and_bounding_box_follow_the_arcs() {
    // #304: a rectangle 4 × 3 m whose right side is a half circle bulging outwards (bulge 1,
    // counter-clockwise), radius 1.5 m round (4, 1.5): 12 m² + 1.125 π m².
    let fixture = slab_with_outline(&ring_with_bulges(&[
        ([0.0, 0.0], 0.0),
        ([4.0, 0.0], 1.0),
        ([4.0, 3.0], 0.0),
        ([0.0, 3.0], 0.0),
    ]));
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(slab_errors(&fixture), Vec::<String>::new());
    assert_eq!(quantity(&snapshot, "area"), Some(15.534292));
    assert_eq!(quantity(&snapshot, "volume"), Some(3.883573));
    assert_eq!(
        bounding_box(&snapshot),
        ([0.0, 0.0, -0.25], [5.5, 3.0, 0.0])
    );
}

#[test]
fn a_circle_is_two_points_with_bulge_1() {
    // #304: round (2, 1) with radius 1.
    let fixture = slab_with_outline(&ring_with_bulges(&[([1.0, 1.0], 1.0), ([3.0, 1.0], 1.0)]));
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(slab_errors(&fixture), Vec::<String>::new());
    // π m², to six places like every quantity.
    assert_eq!(
        quantity(&snapshot, "area"),
        Some((std::f64::consts::PI * 1e6).round() / 1e6)
    );
    assert_eq!(
        bounding_box(&snapshot),
        ([1.0, 0.0, -0.25], [3.0, 2.0, 0.0])
    );
    let slabs = derive_slab_parameters(&snapshot);
    let bulges: Vec<f64> = slabs[0].outline().iter().map(|point| point.bulge).collect();
    assert_eq!(bulges, [1.0, 1.0]);
}

#[test]
fn arcs_that_go_on_from_their_neighbours_without_a_kink_are_valid() {
    // #304: a stadium, 4 m long and 2 m wide, its ends half circles that touch the long sides.
    let fixture = slab_with_outline(&ring_with_bulges(&[
        ([0.0, 0.0], 0.0),
        ([4.0, 0.0], 1.0),
        ([4.0, 2.0], 0.0),
        ([0.0, 2.0], 1.0),
    ]));
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(slab_errors(&fixture), Vec::<String>::new());
    assert_eq!(quantity(&snapshot, "area"), Some(11.141593));
}

#[test]
fn an_outline_whose_arcs_cross_or_touch_it_is_a_validation_error() {
    for (about, points) in [
        // #304: the bottom arcs up (bulge -0.6, 1.2 m high) through the top side of a
        // rectangle 4 × 1 m: arc and line.
        (
            "arc through a side",
            vec![
                ([0.0, 0.0], -0.6),
                ([4.0, 0.0], 0.0),
                ([4.0, 1.0], 0.0),
                ([0.0, 1.0], 0.0),
            ],
        ),
        // Bottom and top arc towards each other, each 0.8 m high: arc and arc.
        (
            "two arcs",
            vec![
                ([0.0, 0.0], -0.4),
                ([4.0, 0.0], 0.0),
                ([4.0, 1.0], -0.4),
                ([0.0, 1.0], 0.0),
            ],
        ),
        // The arc touches the top side with its highest point (1 m high).
        (
            "arc touching a side",
            vec![
                ([0.0, 0.0], -0.5),
                ([4.0, 0.0], 0.0),
                ([4.0, 1.0], 0.0),
                ([0.0, 1.0], 0.0),
            ],
        ),
        // The second arc runs back along the first one.
        (
            "the same arc back",
            vec![([1.0, 1.0], 1.0), ([3.0, 1.0], -1.0)],
        ),
        // A neighbour of the arc leaves their common point the way the arc came.
        (
            "arc folding back",
            vec![([0.0, 0.0], 1.0), ([2.0, 0.0], 0.0), ([2.0, -2.0], 0.0)],
        ),
    ] {
        let fixture = slab_with_outline(&ring_with_bulges(&points));

        assert_eq!(
            slab_errors(&fixture),
            ["slab slab-001 placement.outline crosses itself"],
            "{about}"
        );
    }
}

#[test]
fn an_outline_that_is_no_list_of_points_with_bulges_is_a_validation_error() {
    for outline in [
        r#""square""#,
        r#"[{ "point": [0.0, 0.0] }, { "point": [4.0, 0.0] }, { "point": [4.0, 3.0] }]"#,
        r#"[{ "point": [0.0], "bulge": 0.0 }, { "point": [4.0, 0.0], "bulge": 0.0 }, { "point": [4.0, 3.0], "bulge": 0.0 }]"#,
    ] {
        let fixture = slab_with_outline(outline);

        assert_eq!(
            slab_errors(&fixture),
            [
                "slab slab-001 placement.outline must be a list of points, each with point [x, y] and bulge"
            ],
            "{outline}"
        );
    }
}

#[test]
fn a_slab_with_outline_and_size_is_a_validation_error() {
    let fixture = ProjectFixture::empty_project();
    write_slab(
        &fixture,
        &format!(r#"{{"coordinateFrame":"project","outline":{L_OUTLINE}}}"#),
        r#","size":[4.0,3.0]"#,
    );

    assert_eq!(
        slab_errors(&fixture),
        ["slab slab-001 must not declare both placement.outline and parameters.size"]
    );
}

#[test]
fn the_area_volume_and_bounding_box_of_a_slab_follow_its_outline_below_its_storey() {
    let fixture = slab_with_outline(L_OUTLINE);
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(quantity(&snapshot, "area"), Some(10.0));
    assert_eq!(quantity(&snapshot, "volume"), Some(2.5));
    // The top on the elevation of the ground Storey, 0.
    assert_eq!(
        bounding_box(&snapshot),
        ([0.0, 0.0, -0.25], [4.0, 3.0, 0.0])
    );
}

#[test]
fn the_old_rectangle_from_size_stays_readable_as_an_outline_from_the_origin() {
    let fixture = ProjectFixture::empty_project();
    write_slab(
        &fixture,
        r#"{"coordinateFrame":"project"}"#,
        r#","size":[5.0,2.0]"#,
    );
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(slab_errors(&fixture), Vec::<String>::new());
    assert_eq!(quantity(&snapshot, "area"), Some(10.0));
    assert_eq!(
        bounding_box(&snapshot),
        ([0.0, 0.0, -0.25], [5.0, 2.0, 0.0])
    );
    let slabs = derive_slab_parameters(&snapshot);
    let outline: Vec<([f64; 2], f64)> = slabs[0]
        .outline()
        .iter()
        .map(|point| (point.point, point.bulge))
        .collect();
    assert_eq!(
        outline,
        [
            ([0.0, 0.0], 0.0),
            ([5.0, 0.0], 0.0),
            ([5.0, 2.0], 0.0),
            ([0.0, 2.0], 0.0)
        ]
    );
}

#[test]
fn typed_slab_parameters_carry_storey_height_outline_and_layers_from_top_to_bottom() {
    let fixture = fixture_with_cad_attributes();
    write_slab_with_assembly(&fixture);
    let snapshot = load_project(fixture.path()).unwrap();

    let slabs = derive_slab_parameters(&snapshot);

    assert_eq!(slabs.len(), 1);
    let slab = &slabs[0];
    assert_eq!(slab.entity_id(), "slab-001");
    assert_eq!(slab.base_storey(), "storey-ground");
    // The reference line is the top, on the elevation of the Storey.
    assert_eq!(slab.height(), 0.0);
    assert_eq!(slab.reference_offset(), 0.0);
    assert_eq!(slab.top(), 0.0);
    assert_eq!(slab.outline().len(), 6);
    assert_eq!(slab.outline()[2].point, [4.0, 2.0]);
    assert_eq!(slab.thickness(), 0.25);
    let layers: Vec<(f64, Option<&str>)> = slab
        .layers()
        .iter()
        .map(|layer| (layer.thickness(), layer.material()))
        .collect();
    assert_eq!(layers, [(0.25, Some("material-concrete"))]);
}

#[test]
fn a_slab_with_an_outline_that_is_unreadable_has_no_typed_parameters() {
    let fixture = slab_with_outline(r#""square""#);
    let snapshot = load_project(fixture.path()).unwrap();

    assert!(derive_slab_parameters(&snapshot).is_empty());
}

#[test]
fn the_cache_key_of_a_slab_changes_with_its_assembly_and_not_with_another_wall() {
    let fixture = fixture_with_cad_attributes();
    write_slab_with_assembly(&fixture);
    fixture.write(
        "objects/wall-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/wall-direct-001/object.json"),
    );
    let assemblies = include_str!("../../../fixtures/valid-thickness-rules/cad/assemblies.json");
    let original = cache_key(&fixture);

    // Another wall, 0.3 m thick instead of 0.24.
    fixture.write(
        "objects/wall-direct-001/object.json",
        include_str!("../../../fixtures/valid-thickness-rules/objects/wall-direct-001/object.json")
            .replace(r#""thickness": 0.24,"#, r#""thickness": 0.3,"#),
    );
    let wall_changed = cache_key(&fixture);
    // The floor slab Assembly of the slab.
    fixture.write(
        "cad/assemblies.json",
        changed(
            assemblies,
            r#""thickness": 0.25, "kind""#,
            r#""thickness": 0.3, "kind""#,
        ),
    );
    let assembly_changed = cache_key(&fixture);

    assert_eq!(wall_changed, original);
    assert_ne!(assembly_changed, original);
}

/// An empty project with the CAD Attributes of the fixture `valid-thickness-rules`.
fn fixture_with_cad_attributes() -> ProjectFixture {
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
        let text = std::fs::read_to_string(fixture_path("valid-thickness-rules").join(&path))
            .expect("fixture file should be readable");
        fixture.write(&path, text);
    }
    fixture
}

/// `slab-001` with the L outline and the Assembly „Bodenplatte“.
fn write_slab_with_assembly(fixture: &ProjectFixture) {
    fixture.write(
        "objects/slab-001/object.json",
        format!(
            r#"{{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","layerRef":"layer-001","references":{{"baseStorey":"storey-ground"}},"placement":{{"coordinateFrame":"project","outline":{L_OUTLINE}}},"parameters":{{"assemblyRef":"assembly-floor-slab"}}}}"#
        ),
    );
}

/// The cache key of `slab-001`.
fn cache_key(fixture: &ProjectFixture) -> String {
    let snapshot = load_project(fixture.path()).expect("test project should load");
    let keys: BTreeMap<String, String> = derive_slab_parameters(&snapshot)
        .iter()
        .map(|slab| {
            (
                slab.entity_id().to_string(),
                slab.metadata().cache_key().to_string(),
            )
        })
        .collect();
    keys["slab-001"].clone()
}

/// The quantity `name` of `slab-001`.
fn quantity(snapshot: &ProjectSnapshot, name: &str) -> Option<f64> {
    derive_project_outputs(snapshot)
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "slab-001")
        .and_then(|summary| summary.quantity(name))
}

/// The bounding box of `slab-001`.
fn bounding_box(snapshot: &ProjectSnapshot) -> ([f64; 3], [f64; 3]) {
    let outputs = derive_project_outputs(snapshot);
    let geometry = outputs
        .bounding_geometry()
        .iter()
        .find(|geometry| geometry.entity_id() == "slab-001")
        .expect("the slab should have a bounding box");
    (
        *geometry.bounding_box().min(),
        *geometry.bounding_box().max(),
    )
}

/// The record text with exactly one occurrence of `from` replaced.
fn changed(record: &str, from: &str, to: &str) -> String {
    assert_eq!(record.matches(from).count(), 1, "{from} should occur once");
    record.replace(from, to)
}

fn fixture_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}
