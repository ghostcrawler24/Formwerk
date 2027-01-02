//! „Nach Kriterien auswählen“ nach Verbindung und Lage (#520): the criteria `connectedTo` (the
//! walls connected to a wall), `insideArea` and `touchesArea` (what lies wholly in an area of
//! the plan or at least touches it), at Seam A (ADR 0001). The expected values are worked by
//! hand from the plan in [`project`].

use project_kernel::{
    Criterion, ProjectKernelError, ValidationSeverity, load_project, select_by_criteria,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// Writes the wall `id` on the ground Storey from `start` to `end`, 0.24 m thick around its
/// axis and 2.8 m high, with `connections` and the fields `placement` and `parameters` beside.
fn wall(
    fixture: &ProjectFixture,
    id: &str,
    [start, end]: [[f64; 2]; 2],
    connections: Value,
    fields: Value,
) {
    let mut record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground", "connections": connections },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[start[0], start[1], 0.0], [end[0], end[1], 0.0]],
        },
        "parameters": { "height": 2.8, "thickness": 0.24 },
    });
    for part in ["placement", "parameters"] {
        for (key, value) in fields[part].as_object().into_iter().flatten() {
            record[part][key] = value.clone();
        }
    }
    fixture.write(&format!("objects/{id}/object.json"), record.to_string());
}

/// Writes the window `id` in the wall `host`, its centre `distance` along the axis, 1 m wide
/// and 1.2 m high with its sill 0.9 m above the floor, with `parameters` beside.
fn window(fixture: &ProjectFixture, id: &str, host: &str, distance: f64, parameters: Value) {
    let mut record = json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "window",
        "role": "subblock",
        "layerRef": "layer-001",
        "references": { "hostRef": host },
        "placement": { "coordinateFrame": "host" },
        "parameters": {
            "opening": { "centerDistanceAlongHost": distance, "width": 1.0, "height": 1.2 },
            "sillHeight": 0.9,
        },
    });
    for (key, value) in parameters.as_object().into_iter().flatten() {
        record["parameters"][key] = value.clone();
    }
    fixture.write(&format!("objects/{host}/{id}.json"), record.to_string());
}

/// - `wall-001` from (0, 0) to (8, 0), at its end an L corner with `wall-002` up to (8, 6), and
///   `wall-003` from (4, 0) to (4, 5) with its start on the body of `wall-001`;
/// - `wall-004` from (0, 10) to (3, 10), free-standing;
/// - `wall-005` a half circle of radius 2 round (22, 0), up over (22, 2);
/// - `wall-006` from (30, 0) to (34, 0), 2 m high and leaning by 45° to its right, so that its
///   head lies between y -2.12 and -1.88;
/// - `slab-001` from (0, 0) to (8, 6) with a cut-out from (5, 2) to (7, 4);
/// - the windows `window-001` in `wall-001` from x 1.5 to 2.5, `window-002` at the top of
///   `wall-005`, `window-003` in `wall-006`, and the corner window `window-004` from
///   (7, 0) round the corner to (8, 1).
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let none = || json!({});
    wall(
        &fixture,
        "wall-001",
        [[0.0, 0.0], [8.0, 0.0]],
        json!({
            "end": [{ "wallRef": "wall-002", "end": "start" }],
            "body": [{ "wallRef": "wall-003", "end": "start" }],
        }),
        none(),
    );
    wall(
        &fixture,
        "wall-002",
        [[8.0, 0.0], [8.0, 6.0]],
        json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] }),
        none(),
    );
    wall(
        &fixture,
        "wall-003",
        [[4.0, 0.0], [4.0, 5.0]],
        json!({ "start": [{ "wallRef": "wall-001", "end": "body" }] }),
        none(),
    );
    wall(
        &fixture,
        "wall-004",
        [[0.0, 10.0], [3.0, 10.0]],
        none(),
        none(),
    );
    wall(
        &fixture,
        "wall-005",
        [[20.0, 0.0], [24.0, 0.0]],
        none(),
        json!({ "placement": { "arcAngle": 180.0 } }),
    );
    wall(
        &fixture,
        "wall-006",
        [[30.0, 0.0], [34.0, 0.0]],
        none(),
        json!({ "parameters": { "height": 2.0, "inclination": 45.0 } }),
    );
    let ring = |[[left, bottom], [right, top]]: [[f64; 2]; 2]| {
        json!(
            [[left, bottom], [right, bottom], [right, top], [left, top]]
                .map(|point| json!({ "point": point, "bulge": 0.0 }))
        )
    };
    let slab = json!({
        "id": "slab-001",
        "recordSchemaVersion": 1,
        "type": "slab",
        "role": "block",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "outline": ring([[0.0, 0.0], [8.0, 6.0]]),
            "cutouts": [ring([[5.0, 2.0], [7.0, 4.0]])],
        },
        "parameters": { "thickness": 0.2 },
    });
    fixture.write("objects/slab-001/object.json", slab.to_string());
    window(&fixture, "window-001", "wall-001", 2.0, none());
    window(
        &fixture,
        "window-002",
        "wall-005",
        std::f64::consts::PI,
        none(),
    );
    // Its sill at 1 m and its head at 1.5 m: from y -1.62 to y -0.88.
    window(
        &fixture,
        "window-003",
        "wall-006",
        2.0,
        json!({
            "sillHeight": 1.0,
            "opening": { "centerDistanceAlongHost": 2.0, "width": 1.0, "height": 0.5 },
        }),
    );
    window(
        &fixture,
        "window-004",
        "wall-001",
        7.5,
        json!({ "corner": { "end": "end", "legWidth": 1.0 } }),
    );
    fixture
}

fn criterion(field: &str, operator: &str, value: Value) -> Criterion {
    Criterion {
        field: field.to_string(),
        operator: operator.to_string(),
        value,
    }
}

#[track_caller]
fn selected(criteria: &[Criterion]) -> Vec<String> {
    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();
    select_by_criteria(&snapshot, criteria, None).expect("the criteria should be valid")
}

/// The 3D Objects wholly in `area` and those that at least touch it.
#[track_caller]
fn inside_and_touching(area: Value) -> [Vec<String>; 2] {
    ["insideArea", "touchesArea"].map(|field| selected(&[criterion(field, "is", area.clone())]))
}

/// The reason of the error the kernel gives for the criterion.
#[track_caller]
fn reason(field: &str, value: Value) -> String {
    let fixture = project();
    let snapshot = load_project(fixture.path()).unwrap();
    match select_by_criteria(&snapshot, &[criterion(field, "is", value)], None) {
        Err(ProjectKernelError::InvalidCriteria { reason }) => reason,
        other => panic!("the criterion should be invalid: {other:?}"),
    }
}

const NONE: [&str; 0] = [];

#[test]
fn the_walls_connected_to_a_wall_are_those_at_its_corners_and_t_joints_from_both_sides() {
    let connected_to = |id: &str| selected(&[criterion("connectedTo", "is", json!(id))]);

    assert_eq!(connected_to("wall-001"), ["wall-002", "wall-003"]);
    assert_eq!(connected_to("wall-002"), ["wall-001"]);
    assert_eq!(connected_to("wall-003"), ["wall-001"]);
    assert_eq!(connected_to("wall-004"), NONE);
}

#[test]
fn connected_to_none_and_is_not_combine_with_the_other_criteria() {
    let walls = |operator: &str, value: Value| {
        selected(&[
            criterion("type", "is", json!("wall")),
            criterion("connectedTo", operator, value),
        ])
    };

    assert_eq!(
        walls("is", Value::Null),
        ["wall-004", "wall-005", "wall-006"]
    );
    assert_eq!(
        walls("isNot", Value::Null),
        ["wall-001", "wall-002", "wall-003"]
    );
    // The wall itself is not connected to itself.
    assert_eq!(
        walls("isNot", json!("wall-001")),
        ["wall-001", "wall-004", "wall-005", "wall-006"]
    );
}

#[test]
fn an_unknown_id_and_a_component_that_is_no_wall_are_reasons_and_no_empty_result() {
    assert_eq!(
        reason("connectedTo", json!("wall-999")),
        "criterion 1: there is no component \"wall-999\" to be connected to"
    );
    assert_eq!(
        reason("connectedTo", json!("slab-001")),
        "criterion 1: \"slab-001\" is no wall; only walls are connected to each other"
    );
    assert_eq!(
        reason("connectedTo", json!(1)),
        "criterion 1: the value of \"connectedTo\" needs to be an ID or null, not 1"
    );
}

#[test]
fn an_area_holds_what_lies_wholly_in_it_and_touches_what_it_overlaps() {
    // Two opposite corners are a rectangle, in any order.
    for area in [
        json!([[1.0, -1.0], [3.0, 1.0]]),
        json!([[3.0, 1.0], [1.0, -1.0]]),
    ] {
        let [inside, touching] = inside_and_touching(area);
        assert_eq!(inside, ["window-001"]);
        assert_eq!(touching, ["slab-001", "wall-001", "window-001"]);
    }
}

#[test]
fn the_edge_of_the_area_belongs_to_it() {
    // Exactly the body of the wall 001, which holds the first window but not the corner window.
    let [inside, touching] = inside_and_touching(json!([[0.0, -0.12], [8.0, 0.12]]));
    assert_eq!(inside, ["wall-001", "window-001"]);
    assert!(touching.contains(&"slab-001".to_string()), "{touching:?}");

    // The body of the wall 004 begins at y 9.88.
    let [_, touching] = inside_and_touching(json!([[0.0, 9.0], [3.0, 9.88]]));
    assert_eq!(touching, ["wall-004"]);
    let [_, touching] = inside_and_touching(json!([[0.0, 9.0], [3.0, 9.87]]));
    assert_eq!(touching, NONE);
}

#[test]
fn a_polygon_with_an_indentation_leaves_out_what_stands_in_it() {
    // A U round the wall 004, closed by its first point again.
    let around = json!([
        [-1.0, 9.0],
        [4.0, 9.0],
        [4.0, 11.0],
        [3.5, 11.0],
        [3.5, 9.5],
        [-0.5, 9.5],
        [-0.5, 11.0],
        [-1.0, 11.0],
        [-1.0, 9.0]
    ]);
    assert_eq!(inside_and_touching(around), [NONE, NONE]);

    // A triangle over it.
    let [inside, touching] = inside_and_touching(json!([[-5.0, 9.0], [8.0, 9.0], [1.5, 14.0]]));
    assert_eq!(inside, ["wall-004"]);
    assert_eq!(touching, ["wall-004"]);
}

#[test]
fn a_curved_wall_lies_along_its_arc_and_not_in_its_box() {
    // Beside the centre of the arc, 1.5 m from it at most.
    let [_, touching] = inside_and_touching(json!([[21.0, 0.5], [23.0, 1.0]]));
    assert_eq!(touching, NONE);

    // Round its top: the window there wholly, the wall in part.
    let [inside, touching] = inside_and_touching(json!([[21.4, 1.8], [22.6, 2.2]]));
    assert_eq!(inside, ["window-002"]);
    assert_eq!(touching, ["wall-005", "window-002"]);

    // Its outer face reaches up to y 2.12, between its ends.
    let [inside, _] = inside_and_touching(json!([[19.88, 0.0], [24.12, 2.12]]));
    assert_eq!(inside, ["wall-005", "window-002"]);
    let [inside, _] = inside_and_touching(json!([[19.88, 0.0], [24.12, 2.11]]));
    assert_eq!(inside, NONE);
}

#[test]
fn a_leaning_wall_reaches_as_far_as_its_head_and_a_window_in_it_leans_with_it() {
    let [_, touching] = inside_and_touching(json!([[30.0, -2.1], [31.0, -1.9]]));
    assert_eq!(touching, ["wall-006"]);

    let [inside, _] = inside_and_touching(json!([[30.0, -1.7], [34.0, -0.8]]));
    assert_eq!(inside, ["window-003"]);
}

#[test]
fn a_corner_window_lies_in_both_walls() {
    // Only its second leg in the wall 002.
    let [_, touching] = inside_and_touching(json!([[7.95, 0.5], [8.5, 0.9]]));
    assert_eq!(touching, ["slab-001", "window-004", "wall-002"]);

    let [inside, _] = inside_and_touching(json!([[6.9, -0.2], [8.2, 0.5]]));
    assert_eq!(inside, NONE);
    let [inside, _] = inside_and_touching(json!([[6.9, -0.2], [8.2, 1.0]]));
    assert_eq!(inside, ["window-004"]);
}

#[test]
fn a_slab_lies_in_its_outline_without_its_cut_outs() {
    // Wholly in the cut-out, then up to its edge, then beside it.
    let [_, touching] = inside_and_touching(json!([[5.5, 2.5], [6.5, 3.5]]));
    assert_eq!(touching, NONE);
    let [_, touching] = inside_and_touching(json!([[5.5, 2.5], [7.0, 3.5]]));
    assert_eq!(touching, ["slab-001"]);
    let [inside, touching] = inside_and_touching(json!([[1.0, 1.0], [2.0, 2.0]]));
    assert_eq!(inside, NONE);
    assert_eq!(touching, ["slab-001"]);

    // The edge of the slab lies on the edge of the area.
    let [inside, _] = inside_and_touching(json!([[0.0, 0.0], [8.0, 6.0]]));
    assert_eq!(inside, ["slab-001", "wall-003"]);
}

#[test]
fn an_area_combines_with_the_other_criteria_and_with_is_not() {
    let area = json!([[-1.0, -1.0], [9.0, 7.0]]);
    assert_eq!(
        selected(&[
            criterion("insideArea", "is", area.clone()),
            criterion("type", "is", json!("wall")),
            criterion("connectedTo", "is", json!("wall-001")),
        ]),
        ["wall-002", "wall-003"]
    );
    assert_eq!(
        selected(&[
            criterion("touchesArea", "isNot", area),
            criterion("storey", "is", json!("storey-ground")),
            criterion("type", "is", json!("wall")),
        ]),
        ["wall-004", "wall-005", "wall-006"]
    );
}

#[test]
fn an_unusable_area_is_a_reason() {
    let shape = "criterion 1: the value of \"insideArea\" needs to be a list of points [x, y] in \
                 metres, two opposite corners of a rectangle or the corners of a polygon, not ";
    for value in [
        json!("wall-001"),
        json!(null),
        json!([[0.0, 0.0]]),
        json!([[0.0, 0.0], [1.0, "1"]]),
        json!([[0.0, 0.0, 0.0], [1.0, 1.0, 0.0]]),
    ] {
        assert_eq!(
            reason("insideArea", value.clone()),
            format!("{shape}{value}")
        );
    }
    for value in [
        json!([[0.0, 0.0], [0.0, 5.0]]),
        json!([[0.0, 0.0], [1.0, 1.0], [2.0, 2.0]]),
    ] {
        assert_eq!(
            reason("touchesArea", value),
            "criterion 1: the area of \"touchesArea\" must enclose an area"
        );
    }
    assert_eq!(
        reason(
            "touchesArea",
            json!([[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]])
        ),
        "criterion 1: the area of \"touchesArea\" crosses itself"
    );
}

/// The place of a component is for the AI: a Criteria Set of *Suchen & Auswählen* keeps the
/// fields it had.
#[test]
fn a_criteria_set_does_not_take_the_new_fields() {
    let fixture = project();
    let sets = json!({ "recordSchemaVersion": 1, "entries": [{
        "id": "criteria-001",
        "name": "Verbunden",
        "criteria": [{ "field": "connectedTo", "operator": "is", "value": "wall-001" }],
    }] });
    fixture.write("cad/criteria.json", sets.to_string());

    let report = validate_project(&load_project(fixture.path()).unwrap());

    let errors: Vec<&str> = report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert_eq!(
        errors,
        [
            "Criteria Set criteria-001 criterion 1: unknown field \"connectedTo\"; the fields are \
          type, layer, assembly, buildingMaterial, storey, height, thickness, name, \
          renovationStatus, function, windowType, doorType, typeRef, host, block, id, part"
        ]
    );
}
