//! Verschneidungsgruppe (#173) in the neutral wall code of `geometry`: a wall is cut only
//! against the connections the Project Kernel names as intersected. A stored connection
//! between walls on Layers of different intersection groups leaves both ends square, and the
//! bodies overlap as before M3.

use geometry::{PlanCut, WallBody};
use project_kernel::{WallParameters, derive_wall_parameters, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A project with `wall-a` (`layer-001`) along x to (4, 0) and `wall-b` (`layer-002`) from
/// there along y up to (4, 3), both 0.2 thick around the axis and connected at that L corner,
/// with the Layers in the intersection groups `groups`.
fn corner_with_groups(groups: [u32; 2]) -> Vec<WallParameters> {
    let fixture = ProjectFixture::empty_project();
    let layers = json!({
        "recordSchemaVersion": 1,
        "entries": [
            { "id": "layer-001", "name": "Tragwerk", "visible": true, "intersectionGroup": groups[0] },
            { "id": "layer-002", "name": "Vorsatzschale", "visible": true, "intersectionGroup": groups[1] }
        ]
    });
    fixture.write("cad/layers.json", layers.to_string());
    let wall = |id: &str, layer: &str, axis: [[f64; 3]; 2], connections: Value| {
        let record = json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": layer,
            "references": { "baseStorey": "storey-ground", "connections": connections },
            "placement": { "coordinateFrame": "project", "axis": axis },
            "parameters": { "height": 2.8, "thickness": 0.2 }
        });
        fixture.write(&format!("objects/{id}/object.json"), record.to_string());
    };
    wall(
        "wall-a",
        "layer-001",
        [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
        json!({ "end": [{ "wallRef": "wall-b", "end": "start" }] }),
    );
    wall(
        "wall-b",
        "layer-002",
        [[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]],
        json!({ "start": [{ "wallRef": "wall-a", "end": "end" }] }),
    );
    derive_wall_parameters(&load_project(fixture.path()).unwrap())
}

/// The polygon of the one cut area of `wall` joined with `walls`, at the height 1, rounded
/// to 1e-9 m.
fn cut_polygon(wall: &str, walls: &[WallParameters]) -> Vec<[f64; 2]> {
    let wall = walls
        .iter()
        .find(|other| other.entity_id() == wall)
        .expect("the wall should have typed parameters");
    match WallBody::joined(wall, walls).plan_cut(1.0) {
        Ok(PlanCut::Cut(areas)) => {
            let [area] = areas.as_slice() else {
                panic!("one layer should give one area: {areas:?}");
            };
            area.polygon
                .iter()
                .map(|point| point.map(|value| (value * 1e9).round() / 1e9))
                .collect()
        }
        other => panic!("the plane should cut {}: {other:?}", wall.entity_id()),
    }
}

#[test]
fn walls_of_the_same_intersection_group_meet_on_a_mitre() {
    let walls = corner_with_groups([2, 2]);

    assert_eq!(
        cut_polygon("wall-a", &walls),
        [[0.0, -0.1], [4.1, -0.1], [3.9, 0.1], [0.0, 0.1]]
    );
}

#[test]
fn a_wall_without_an_intersected_connection_stays_square() {
    for groups in [[1, 2], [0, 0]] {
        let walls = corner_with_groups(groups);

        // Both ends square at the axis' end points: the bodies overlap at the corner.
        assert_eq!(
            cut_polygon("wall-a", &walls),
            [[0.0, -0.1], [4.0, -0.1], [4.0, 0.1], [0.0, 0.1]],
            "{groups:?}"
        );
        assert_eq!(
            cut_polygon("wall-b", &walls),
            [[4.1, 0.0], [4.1, 3.0], [3.9, 3.0], [3.9, 0.0]],
            "{groups:?}"
        );
        for wall in &walls {
            let joined = WallBody::joined(wall, &walls);
            assert!(joined.corners.is_empty() && joined.tees.is_empty());
        }
    }
}
