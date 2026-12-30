//! The Kennwerte of a component (#284) at Seam A (ADR 0001): the short list of values each
//! Component Kind gives the overview of the AI, so that it needs `read_component` for few
//! orders. Lengths in metres, rounded to the millimetre.

use project_kernel::{
    ComponentKind, ProjectSnapshot, component_module, create_project, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const MULTILAYER: &str = "../../fixtures/valid-multilayer-joints";
const HOSTED_OPENING: &str = "../../fixtures/valid-wall-hosted-opening";

fn key_values(snapshot: &ProjectSnapshot, id: &str) -> Value {
    let object = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == id)
        .expect("the object is in the project");
    let json = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .expect("the record is JSON");
    let module = component_module(object.kind()).expect("a known kind has a module");
    Value::Object(
        module
            .key_values(snapshot, json)
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

#[test]
fn a_wall_with_an_assembly_and_a_connected_wall_gives_length_height_assembly_and_connections() {
    let snapshot = load_project(MULTILAYER).expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "wall-exterior-001"),
        json!({
            "length": 4.0,
            "height": 2.8,
            "start": [0.0, 0.0],
            "end": [4.0, 0.0],
            "assembly": { "id": "assembly-exterior-wall", "name": "Außenwand" },
            "referenceSide": "center",
            "connections": {
                "end": { "corner": ["wall-corner-001"] },
                "body": { "tJoint": ["wall-inner-001"] },
            },
        })
    );
}

#[test]
fn a_wall_with_a_thickness_gives_it_and_the_wall_it_starts_at() {
    let snapshot = load_project(MULTILAYER).expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "wall-corner-001"),
        json!({
            "length": 3.0,
            "height": 2.8,
            "start": [4.0, 0.0],
            "end": [4.0, 3.0],
            "thickness": 0.24,
            "referenceSide": "center",
            "connections": {
                "start": { "corner": ["wall-exterior-001"] },
                "body": { "tJoint": ["wall-exterior-002"] },
            },
        })
    );
}

#[test]
fn a_wall_that_ends_on_the_body_of_another_names_the_t_joint_at_its_end() {
    let snapshot = load_project(MULTILAYER).expect("fixture should load");

    let values = key_values(&snapshot, "wall-inner-001");

    assert_eq!(
        values["connections"],
        json!({ "end": { "tJoint": ["wall-exterior-001"] } })
    );
}

#[test]
fn a_window_and_a_door_give_width_height_and_the_distance_of_their_centre_from_the_wall_start() {
    let snapshot = load_project(HOSTED_OPENING).expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "window-001"),
        json!({
            "width": 1.0,
            "height": 1.2,
            "centerDistanceFromWallStart": 2.0,
            "center": [2.0, 0.0],
            "sillHeight": 0.9,
            "exteriorDirection": [0.0, 1.0],
        })
    );
    let door = key_values(&snapshot, "door-001");
    assert!(door["width"].is_number() && door["centerDistanceFromWallStart"].is_number());
}

#[test]
fn lengths_are_rounded_to_the_millimetre() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"),
    );
    fixture.write(
        "objects/wall-001/window-001.json",
        include_str!(
            "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
        )
        .replace("\"width\": 1.0", "\"width\": 1.23456"),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    assert_eq!(key_values(&snapshot, "window-001")["width"], json!(1.235));
}

#[test]
fn the_other_kinds_give_none() {
    let snapshot = load_project(HOSTED_OPENING).expect("fixture should load");
    // The slab gives its net area and volume (#318, below), the Freeform its size.
    let module =
        component_module(&ComponentKind::GenericObject).expect("a known kind has a module");
    assert!(module.key_values(&snapshot, &json!({})).is_empty());
}

#[test]
fn a_freeform_gives_the_size_of_its_box_and_nothing_without_a_readable_one() {
    let snapshot = load_project("../../fixtures/valid-freeform").expect("fixture should load");
    let module = component_module(&ComponentKind::Freeform).expect("a known kind has a module");
    let of_size =
        |size: Value| module.key_values(&snapshot, &json!({ "parameters": { "size": size } }));

    assert_eq!(
        key_values(&snapshot, "freeform-001"),
        json!({ "size": [2.0, 0.5, 0.75] })
    );
    assert_eq!(
        of_size(json!([1.23456, 1.0, 1.0])),
        [("size", json!([1.235, 1.0, 1.0]))]
    );
    assert!(of_size(json!([1.0, 0.0, 1.0])).is_empty());
}

const WALL_001: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json");
const WINDOW_001: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json");

#[test]
fn a_wall_gives_the_start_and_the_end_of_its_axis_in_metres_rounded_to_the_millimetre() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        WALL_001.replace("[4.0, 0.0, 0.0]", "[4.12345, 0.0004, 0.0]"),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    let values = key_values(&snapshot, "wall-001");

    assert_eq!(values["start"], json!([0.0, 0.0]));
    assert_eq!(values["end"], json!([4.123, 0.0]));
}

#[test]
fn a_curved_wall_gives_the_angle_of_its_arc_a_straight_wall_none() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        WALL_001.replace(
            "\"axis\"",
            "\"arcAngle\": 90.0,
    \"axis\"",
        ),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    let values = key_values(&snapshot, "wall-001");

    assert_eq!(values["arcAngle"], json!(90.0));
    assert_eq!(values["start"], json!([0.0, 0.0]));
    assert_eq!(values["end"], json!([4.0, 0.0]));
    // The length is the one of the arc: r = 4 / (2 sin 45°), 90° of it.
    assert_eq!(values["length"], json!(4.443));
    let straight = load_project(HOSTED_OPENING).expect("fixture should load");
    assert!(key_values(&straight, "wall-001").get("arcAngle").is_none());
}

#[test]
fn the_centre_of_an_opening_in_a_curved_wall_lies_on_the_arc() {
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/wall-001/object.json",
        WALL_001.replace(
            "\"axis\"",
            "\"arcAngle\": 180.0,
    \"axis\"",
        ),
    );
    // Half a circle of radius 2 on the chord from (0, 0) to (4, 0): half its length along
    // (pi metres) is the apex of the arc, at x = 2 and 2 m beside the chord.
    fixture.write(
        "objects/wall-001/window-001.json",
        WINDOW_001.replace(
            "\"centerDistanceAlongHost\": 2.0",
            "\"centerDistanceAlongHost\": 3.141592653589793",
        ),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    let center = key_values(&snapshot, "window-001")["center"].clone();

    let [x, y] = [center[0].as_f64().unwrap(), center[1].as_f64().unwrap()];
    assert!((x - 2.0).abs() < 1e-3, "{center}");
    assert!((y.abs() - 2.0).abs() < 1e-3, "{center}");
}

#[test]
fn a_slab_gives_its_outline_thickness_top_net_area_and_net_volume_for_the_overview_of_the_ai() {
    // 1 × 1 m from the origin (no outline in the file), 0.3 m thick (#318), on the ground
    // Storey at 0.
    let snapshot =
        load_project("../../fixtures/valid-thickness-rules").expect("fixture should load");

    assert_eq!(
        key_values(&snapshot, "slab-direct-001"),
        json!({
            "outline": [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            "cutouts": 0,
            "thickness": 0.3,
            "top": 0.0,
            "bottom": -0.3,
            "cutContourPen": 1,
            "areaNet": 1.0,
            "volumeNet": 0.3,
        })
    );
}

#[test]
fn a_slab_with_an_assembly_gives_the_assembly_instead_of_a_thickness() {
    let snapshot =
        load_project("../../fixtures/valid-thickness-rules").expect("fixture should load");

    let values = key_values(&snapshot, "slab-assembly-001");

    assert_eq!(
        values["assembly"],
        json!({ "id": "assembly-floor-slab", "name": "Bodenplatte" })
    );
    assert!(values.get("thickness").is_none(), "{values}");
    // The bottom lies the thickness of the whole Assembly, 0.25 m, below the top.
    assert_eq!(
        (&values["top"], &values["bottom"]),
        (&json!(0.0), &json!(-0.25))
    );
}

#[test]
fn a_slab_gives_the_bulge_only_of_its_arcs_its_cut_outs_its_slopes_and_top_and_bottom_without_them()
{
    let fixture = ProjectFixture::empty_project();
    fixture.write(
        "objects/slab-001/object.json",
        json!({
            "id": "slab-001",
            "recordSchemaVersion": 1,
            "type": "slab",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "outline": [
                    { "point": [0.0, 0.0], "bulge": 0.0 },
                    { "point": [4.0, 0.0], "bulge": 0.5 },
                    { "point": [4.0, 2.0], "bulge": 0.0 },
                    { "point": [0.0, 2.0], "bulge": 0.0 }
                ],
                "cutouts": [[
                    { "point": [1.0, 0.5], "bulge": 0.0 },
                    { "point": [2.0, 0.5], "bulge": 0.0 },
                    { "point": [2.0, 1.5], "bulge": 0.0 },
                    { "point": [1.0, 1.5], "bulge": 0.0 }
                ]]
            },
            "parameters": {
                "thickness": 0.2,
                "baseOffset": 2.8,
                "slopes": [{ "start": [0.0, 0.0], "direction": [2.0, 0.0], "slope": 0.02 }]
            }
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");

    let values = key_values(&snapshot, "slab-001");

    assert_eq!(
        values["outline"],
        json!([[0.0, 0.0], { "point": [4.0, 0.0], "bulge": 0.5 }, [4.0, 2.0], [0.0, 2.0]])
    );
    assert_eq!(values["cutouts"], 1);
    assert_eq!(values["thickness"], 0.2);
    // Where the arrow starts, the slab lies as without its slope.
    assert_eq!(values["top"], 2.8);
    assert_eq!(values["bottom"], 2.6);
    assert_eq!(
        values["slopes"],
        json!([{ "start": [0.0, 0.0], "direction": [1.0, 0.0], "slope": 0.02 }])
    );
    assert!(values["areaNet"].is_number() && values["volumeNet"].is_number());
}

/// The key values of a slab whose `parameters` are a thickness of 0.2 m and `parameters`, in
/// a new project, which brings the standard set of Line Types and Surfaces.
fn slab_values_with(parameters: Value) -> Value {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    let mut all = json!({ "thickness": 0.2 });
    all.as_object_mut()
        .unwrap()
        .extend(parameters.as_object().unwrap().clone());
    fixture.write(
        "objects/slab-001/object.json",
        json!({
            "id": "slab-001",
            "recordSchemaVersion": 1,
            "type": "slab",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "outline": [
                    { "point": [0.0, 0.0], "bulge": 0.0 },
                    { "point": [4.0, 0.0], "bulge": 0.0 },
                    { "point": [4.0, 2.0], "bulge": 0.0 }
                ]
            },
            "parameters": all
        })
        .to_string(),
    );
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    key_values(&snapshot, "slab-001")
}

/// The Surface `id` of the standard set as the key values name it, with the name its file
/// gives it.
fn named_surface(id: &str) -> Value {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    let file: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("cad/surfaces.json")).unwrap(),
    )
    .unwrap();
    let entry = file["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == id)
        .expect("the standard set has the Surface");
    json!({ "id": id, "name": entry["name"] })
}

#[test]
fn a_slab_gives_the_pen_of_its_contour_and_its_line_type_only_if_it_is_not_the_standard() {
    let standard = slab_values_with(json!({ "cutContourLineTypeRef": "line-type-001" }));
    assert_eq!(standard["cutContourPen"], 1, "pen 1 without one");
    assert!(
        standard.get("cutContourLineType").is_none(),
        "the first solid one is the standard: {standard}"
    );

    let own = slab_values_with(json!({
        "cutContourPen": 3,
        "cutContourLineTypeRef": "line-type-002"
    }));
    assert_eq!(own["cutContourPen"], 3);
    assert_eq!(
        own["cutContourLineType"],
        json!({ "id": "line-type-002", "name": "Gestrichelt" })
    );
}

#[test]
fn a_slab_gives_its_surface_of_all_sides_or_those_of_its_sides_and_none_without_one() {
    let none = slab_values_with(json!({}));
    assert!(none.get("surface").is_none(), "{none}");
    assert!(none.get("sideSurfaces").is_none(), "{none}");

    let all = slab_values_with(json!({ "surface": "surface-001" }));
    assert_eq!(all["surface"], named_surface("surface-001"));
    assert!(all.get("sideSurfaces").is_none(), "{all}");

    let sides = slab_values_with(json!({
        "sideSurfaces": { "top": "surface-001", "edge": "surface-002" }
    }));
    assert_eq!(
        sides["sideSurfaces"],
        json!({ "top": named_surface("surface-001"), "edge": named_surface("surface-002") })
    );
    assert!(sides.get("surface").is_none(), "{sides}");
}
