//! „Decke aus Wänden“ (#317, Zauberstab) at Seam A (ADR 0001, ADR 0013): a point in plan, a
//! Storey and the kind of edge make a slab whose outline is the smallest area round the
//! point that the walls of the Storey enclose, along their inner faces, their outer faces or
//! their axes; arcs of arc walls go into it as bulges. Over a slab the area becomes a
//! cut-out of it instead. A point in no enclosed area is an invalid change.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, ParameterSetting, ProjectChange, ProjectKernelError,
    SlabFromWalls, WallChain, WallConnections, WallCurve, WallEdge, apply_change,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A new wall from `start` to `end` on the ground Storey, 0.24 m thick and 2.80 m high, its
/// axis in its middle.
fn new_wall(start: [f64; 2], end: [f64; 2]) -> NewWall {
    NewWall {
        base_storey: "storey-ground".to_string(),
        start,
        end,
        parameters: vec![
            ParameterSetting::number("height", 2.8),
            ParameterSetting::number("thickness", 0.24),
        ],
        connections: WallConnections::default(),
    }
}

/// A project with the closed chain of walls through `points` (wall-001 from the first to
/// the second point, and so on), connected at their corners as the wall tool draws them.
fn project_with_walls(points: &[[f64; 2]]) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let mut walls: Vec<NewWall> = points
        .windows(2)
        .map(|pair| new_wall(pair[0], pair[1]))
        .collect();
    walls.push(new_wall(points[points.len() - 1], points[0]));
    accept(
        &fixture,
        &ProjectChange::CreateWalls {
            walls,
            chain: WallChain::Closed,
        },
    );
    fixture
}

/// The room of 5 × 4 m between the axes, from the origin.
const ROOM: [[f64; 2]; 4] = [[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]];

/// „Decke aus Wänden“ on the ground Storey at `point` along `edge`, with a thickness of
/// 0.25 m.
fn magic_wand(point: [f64; 2], edge: WallEdge) -> ProjectChange {
    ProjectChange::CreateSlabFromWalls(SlabFromWalls {
        base_storey: "storey-ground".to_string(),
        point,
        edge,
        slab_id: None,
        parameters: vec![ParameterSetting::number("thickness", 0.25)],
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

/// The ring `ring` (`[{ point, bulge }]`) as `(point, bulge)`, rounded to 1e-9.
#[track_caller]
fn with_bulges(ring: &Value) -> Vec<([f64; 2], f64)> {
    let round = |value: &Value| (value.as_f64().unwrap() * 1e9).round() / 1e9;
    ring.as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            (
                [round(&entry["point"][0]), round(&entry["point"][1])],
                round(&entry["bulge"]),
            )
        })
        .collect()
}

/// `points` each with a straight piece to the next.
fn straight(points: &[[f64; 2]]) -> Vec<([f64; 2], f64)> {
    points.iter().map(|&point| (point, 0.0)).collect()
}

#[test]
fn a_click_in_a_room_of_four_walls_makes_a_slab_along_their_inner_faces() {
    let fixture = project_with_walls(&ROOM);

    let outcome = accept(&fixture, &magic_wand([2.0, 2.0], WallEdge::Inside));

    assert_eq!(outcome.new_entity_ids(), ["slab-001"]);
    assert_eq!(changed_paths(&outcome), [SLAB_001, "id-counters.json"]);
    let slab = slab(&fixture);
    // Counter-clockwise from its corner at the bottom left.
    assert_eq!(
        with_bulges(&slab["placement"]["outline"]),
        straight(&[[0.12, 0.12], [4.88, 0.12], [4.88, 3.88], [0.12, 3.88]])
    );
    // No negative zero in the file.
    assert!(
        !std::fs::read_to_string(fixture.path().join(SLAB_001))
            .unwrap()
            .contains("-0.0"),
    );
    assert_eq!(slab["references"]["baseStorey"], "storey-ground");
    assert_eq!(slab["parameters"]["thickness"], 0.25);
}

#[test]
fn the_outer_faces_and_the_axes_of_the_four_walls_are_the_other_edges() {
    for (edge, outline) in [
        (
            WallEdge::Outside,
            [[-0.12, -0.12], [5.12, -0.12], [5.12, 4.12], [-0.12, 4.12]],
        ),
        (WallEdge::Axis, ROOM),
    ] {
        let fixture = project_with_walls(&ROOM);

        accept(&fixture, &magic_wand([2.0, 2.0], edge));

        assert_eq!(
            with_bulges(&slab(&fixture)["placement"]["outline"]),
            straight(&outline),
            "{edge:?}"
        );
    }
}

/// [`ROOM`] with its right wall bent outwards into a half circle round (5, 2).
fn project_with_an_arc_wall() -> ProjectFixture {
    let fixture = project_with_walls(&ROOM);
    accept(
        &fixture,
        &ProjectChange::CurveWall(WallCurve {
            wall_id: "wall-002".to_string(),
            through: [7.0, 2.0],
        }),
    );
    fixture
}

#[test]
fn an_arc_wall_goes_into_the_outline_with_its_arc() {
    for (edge, outline) in [
        (
            WallEdge::Inside,
            [
                ([0.12, 0.12], 0.0),
                ([5.0, 0.12], 1.0),
                ([5.0, 3.88], 0.0),
                ([0.12, 3.88], 0.0),
            ],
        ),
        (
            WallEdge::Outside,
            [
                ([-0.12, -0.12], 0.0),
                ([5.0, -0.12], 1.0),
                ([5.0, 4.12], 0.0),
                ([-0.12, 4.12], 0.0),
            ],
        ),
        (
            WallEdge::Axis,
            [
                ([0.0, 0.0], 0.0),
                ([5.0, 0.0], 1.0),
                ([5.0, 4.0], 0.0),
                ([0.0, 4.0], 0.0),
            ],
        ),
    ] {
        let fixture = project_with_an_arc_wall();

        accept(&fixture, &magic_wand([6.0, 2.0], edge));

        assert_eq!(
            with_bulges(&slab(&fixture)["placement"]["outline"]),
            outline,
            "{edge:?}"
        );
    }
}

/// The room of 6 × 4 m parted by wall-005 from (3, 0) to (3, 4), whose ends butt against
/// the bodies of wall-001 and wall-003 (T joints).
fn project_with_two_rooms() -> ProjectFixture {
    let fixture = project_with_walls(&[[0.0, 0.0], [6.0, 0.0], [6.0, 4.0], [0.0, 4.0]]);
    accept(
        &fixture,
        &ProjectChange::CreateWall(NewWall {
            connections: WallConnections {
                start_on_body: vec!["wall-001".to_string()],
                end_on_body: vec!["wall-003".to_string()],
                ..WallConnections::default()
            },
            ..new_wall([3.0, 0.0], [3.0, 4.0])
        }),
    );
    fixture
}

#[test]
fn at_a_t_joint_each_room_is_an_area_of_its_own_and_the_outer_faces_go_round_both() {
    for (point, edge, outline) in [
        (
            [1.0, 2.0],
            WallEdge::Inside,
            [[0.12, 0.12], [2.88, 0.12], [2.88, 3.88], [0.12, 3.88]],
        ),
        (
            [4.0, 2.0],
            WallEdge::Inside,
            [[3.12, 0.12], [5.88, 0.12], [5.88, 3.88], [3.12, 3.88]],
        ),
        (
            [4.0, 2.0],
            WallEdge::Axis,
            [[3.0, 0.0], [6.0, 0.0], [6.0, 4.0], [3.0, 4.0]],
        ),
        (
            [1.0, 2.0],
            WallEdge::Outside,
            [[-0.12, -0.12], [6.12, -0.12], [6.12, 4.12], [-0.12, 4.12]],
        ),
    ] {
        let fixture = project_with_two_rooms();

        accept(&fixture, &magic_wand(point, edge));

        assert_eq!(
            with_bulges(&slab(&fixture)["placement"]["outline"]),
            straight(&outline),
            "{point:?} {edge:?}"
        );
    }
}

#[test]
fn a_point_in_no_enclosed_area_or_in_a_wall_is_an_invalid_change_with_its_reason() {
    // Three walls, open at the top.
    let fixture = ProjectFixture::empty_project();
    accept(
        &fixture,
        &ProjectChange::CreateWalls {
            walls: vec![
                new_wall([0.0, 4.0], [0.0, 0.0]),
                new_wall([0.0, 0.0], [5.0, 0.0]),
                new_wall([5.0, 0.0], [5.0, 4.0]),
            ],
            chain: WallChain::Open,
        },
    );
    let files = fixture.files();

    for (point, edge, reason) in [
        (
            [2.0, 2.0],
            WallEdge::Inside,
            "the walls of storey-ground enclose no area round the point (2, 2)",
        ),
        (
            [2.0, 2.0],
            WallEdge::Outside,
            "the walls of storey-ground enclose no area round the point (2, 2)",
        ),
        (
            [2.0, 2.0],
            WallEdge::Axis,
            "the walls of storey-ground enclose no area round the point (2, 2)",
        ),
        (
            [2.0, 0.05],
            WallEdge::Inside,
            "the point (2, 0.05) lies in a wall",
        ),
    ] {
        let error = apply_change(fixture.path(), &magic_wand(point, edge)).unwrap_err();

        assert!(
            matches!(error, ProjectKernelError::InvalidChange { .. }),
            "{error}"
        );
        assert!(error.to_string().contains(reason), "{error}");
        assert_eq!(fixture.files(), files);
    }
}

#[test]
fn over_a_slab_the_area_becomes_a_cut_out_of_it_a_shaft_of_four_walls() {
    // A shaft of 1 × 1 m between the axes in a slab of 6 × 4 m.
    let fixture = project_with_walls(&[[2.0, 1.0], [3.0, 1.0], [3.0, 2.0], [2.0, 2.0]]);
    fixture.write(
        SLAB_001,
        r#"{"id":"slab-001","recordSchemaVersion":1,"type":"slab","role":"block","name":"Decke","layerRef":"layer-001","references":{"baseStorey":"storey-ground"},"placement":{"coordinateFrame":"project","outline":[{"point":[0.0,0.0],"bulge":0.0},{"point":[6.0,0.0],"bulge":0.0},{"point":[6.0,4.0],"bulge":0.0},{"point":[0.0,4.0],"bulge":0.0}]},"parameters":{"thickness":0.25}}"#,
    );

    let outcome = accept(
        &fixture,
        &ProjectChange::CreateSlabFromWalls(SlabFromWalls {
            slab_id: Some("slab-001".to_string()),
            ..match magic_wand([2.5, 1.5], WallEdge::Inside) {
                ProjectChange::CreateSlabFromWalls(wand) => wand,
                _ => unreachable!(),
            }
        }),
    );

    assert!(outcome.new_entity_ids().is_empty());
    assert_eq!(changed_paths(&outcome), [SLAB_001]);
    assert_eq!(
        slab(&fixture)["placement"]["cutouts"],
        json!([[
            { "point": [2.12, 1.12], "bulge": 0.0 },
            { "point": [2.88, 1.12], "bulge": 0.0 },
            { "point": [2.88, 1.88], "bulge": 0.0 },
            { "point": [2.12, 1.88], "bulge": 0.0 },
        ]])
    );
}
