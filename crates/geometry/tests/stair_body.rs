//! The body of a stair, solid (#605) or with stringers (#607) and a handrail (#608), in the neutral code of `geometry`, without OpenCascade: its
//! steps, risers, landings and its waist or stringers from the Project Kernel's typed stair parameters, one
//! solid with the ID of the stair whose faces carry the names of ADR 0007. How high, long and
//! wide the parts lie is worked out by hand from the drawings in the comments; that they are one
//! closed body with the volume of the kernel is tested against OpenCascade
//! (`geometry-occt/tests/display_mesh.rs`).

use geometry::{DisplayMesh, StairBody};
use project_kernel::{derive_stair_parameters, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

mod support;
use support::PrismEngine;

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");
const STOREYS: &str = include_str!("../../../fixtures/valid-stair/storeys.json");

/// The mesh of the stair of `valid-stair`, 1 m wide and 2.8 m high in 16 risers of 0.175 m,
/// along `walking_line` with `parameters` besides its own.
fn mesh(walking_line: &[[f64; 2]], parameters: Value) -> DisplayMesh {
    let mut stair: Value = serde_json::from_str(STAIR).unwrap();
    stair["placement"]["walkingLine"] = json!(walking_line);
    for (key, value) in parameters.as_object().unwrap() {
        stair["parameters"][key] = value.clone();
    }
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", STOREYS);
    fixture.write("objects/stair-001/object.json", stair.to_string());
    let snapshot = load_project(fixture.path()).unwrap();
    StairBody::from(&derive_stair_parameters(&snapshot)[0])
        .display_mesh(&PrismEngine)
        .unwrap()
        .expect("the stair has a body")
}

const STRAIGHT: [[f64; 2]; 2] = [[1.0, 2.0], [5.2, 2.0]];
/// Two runs of 7 treads of 0.28 m round a landing of 1 × 1 m.
const L_LEFT: [[f64; 2]; 3] = [[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]];
const L_RIGHT: [[f64; 2]; 3] = [[0.0, 0.0], [2.46, 0.0], [2.46, -2.46]];
/// Two runs beside each other round a half landing of 2.2 × 1 m.
const U_LEFT: [[f64; 2]; 4] = [[0.0, 0.0], [2.46, 0.0], [2.46, 1.2], [0.0, 1.2]];
const U_RIGHT: [[f64; 2]; 4] = [[0.0, 0.0], [2.46, 0.0], [2.46, -1.2], [0.0, -1.2]];

fn round(value: f64) -> f64 {
    (value * 1e5).round() / 1e5 + 0.0
}

/// The triangles of the group `name`; none without it.
fn triangles(mesh: &DisplayMesh, name: &str) -> Vec<[[f64; 3]; 3]> {
    let Some(group) = mesh.groups.iter().find(|group| group.name == name) else {
        return Vec::new();
    };
    mesh.indices[group.start as usize..(group.start + group.count) as usize]
        .chunks_exact(3)
        .map(|corners| {
            [0, 1, 2].map(|corner| {
                let start = corners[corner] as usize * 3;
                [0, 1, 2].map(|axis| round(f64::from(mesh.positions[start + axis])))
            })
        })
        .collect()
}

/// The box round the group `name`, as `[min, max]`.
fn bounds(mesh: &DisplayMesh, name: &str) -> [[f64; 3]; 2] {
    let mut bounds = [[f64::INFINITY; 3], [f64::NEG_INFINITY; 3]];
    for corner in triangles(mesh, name).iter().flatten() {
        for (axis, &value) in corner.iter().enumerate() {
            bounds[0][axis] = bounds[0][axis].min(value);
            bounds[1][axis] = bounds[1][axis].max(value);
        }
    }
    bounds
}

/// The heights of the level faces of the group `name` that look up, each once, from the bottom.
fn levels(mesh: &DisplayMesh, name: &str) -> Vec<f64> {
    let mut heights: Vec<f64> = triangles(mesh, name)
        .iter()
        .filter(|[a, b, c]| {
            let up = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            a[2] == b[2] && b[2] == c[2] && up > 0.0
        })
        .map(|[a, ..]| a[2])
        .collect();
    heights.sort_by(f64::total_cmp);
    heights.dedup();
    heights
}

fn names(mesh: &DisplayMesh) -> Vec<&str> {
    mesh.groups
        .iter()
        .map(|group| group.name.as_str())
        .collect()
}

#[test]
fn a_straight_stair_has_a_tread_for_each_riser_but_the_last_and_reaches_the_upper_floor() {
    let mesh = mesh(&STRAIGHT, json!({}));

    assert_eq!(mesh.entity_id, "stair-001");
    assert_eq!(names(&mesh), ["riser", "tread", "waist", "soffit"]);
    let expected: Vec<f64> = (1..=15)
        .map(|step| round(0.175 * f64::from(step)))
        .collect();
    let treads: Vec<f64> = levels(&mesh, "tread");
    assert_eq!(treads, expected);
    // The nosing of the first tread reaches 3 cm before the Antritt at x = 1.
    assert_eq!(bounds(&mesh, "tread"), [[0.97, 1.5, 0.0], [5.2, 2.5, 2.8]]);
    // The last riser board stands on the last tread and ends on the upper floor.
    let riser = bounds(&mesh, "riser");
    assert_eq!((riser[0], riser[1]), ([1.0, 1.5, 0.0], [5.2, 2.5, 2.8]));
}

#[test]
fn the_waist_ends_level_on_the_floor_and_upright_at_the_upper_floor() {
    let mesh = mesh(&STRAIGHT, json!({}));

    // Its slope is 0.175 : 0.28, so its 0.18 m are 0.18 × √(1 + 0.625²) = 0.21226 m upright,
    // under the inner corners of the raw steps, 0.04 m under the treads and 0.02 m behind the
    // risers. At the end the raw corner lies at 2.625 - 0.04 - 0.02 × 0.625 = 2.5725 m.
    let soffit = bounds(&mesh, "soffit");
    assert_eq!(soffit[0], [1.02, 1.5, 0.0]);
    assert_eq!(soffit[1], [5.2, 2.5, round(2.5725 - 0.212264)]);
    // It leaves the floor where the soffit reaches it: 1.02 + (0.04 + 0.21226) / 0.625.
    let lifts = triangles(&mesh, "soffit")
        .iter()
        .flatten()
        .filter(|corner| corner[2] == 0.0)
        .map(|corner| corner[0])
        .fold(0.0, f64::max);
    assert_eq!(lifts, round(1.02 + 0.252264 / 0.625));
}

#[test]
fn an_l_and_a_u_stair_have_a_landing_at_the_turn_to_either_side() {
    for (line, landing) in [
        (&L_LEFT[..], [[1.96, -0.5], [2.96, 0.5]]),
        (&L_RIGHT[..], [[1.96, -0.5], [2.96, 0.5]]),
        (&U_LEFT[..], [[1.96, -0.5], [2.96, 1.7]]),
        (&U_RIGHT[..], [[1.96, -1.7], [2.96, 0.5]]),
    ] {
        let mesh = mesh(line, json!({}));

        assert_eq!(
            names(&mesh),
            [
                "riser",
                "tread",
                "landing-edge",
                "landing-bottom",
                "landing-top",
                "waist",
                "soffit"
            ],
            "{line:?}"
        );
        // 16 risers, 14 treads and the landing on the 8th riser.
        assert_eq!(levels(&mesh, "tread").len(), 14, "{line:?}");
        assert_eq!(levels(&mesh, "landing-top"), [1.4], "{line:?}");
        let [min, max] = landing;
        assert_eq!(
            bounds(&mesh, "landing-top"),
            [[min[0], min[1], 1.4], [max[0], max[1], 1.4]],
            "{line:?}"
        );
        assert_eq!(bounds(&mesh, "landing-bottom")[0][2], 1.2, "{line:?}");
        assert_eq!(bounds(&mesh, "tread")[1][2], 2.8, "{line:?}");
    }
}

#[test]
fn the_waist_runs_on_under_the_landing_until_its_soffit_meets_the_underside() {
    let mesh = mesh(&L_LEFT, json!({}));

    // The first run ends at x = 1.96 under the landing; its raw corner there lies at
    // 1.225 - 0.0525 = 1.1725 m, the soffit 0.212264 m lower, and 0.239764 m further up it
    // meets the underside at 1.2 m.
    let below: Vec<[f64; 3]> = triangles(&mesh, "soffit")
        .into_iter()
        .flatten()
        .filter(|corner| corner[1] == -0.5)
        .collect();
    let end = below.iter().map(|corner| corner[0]).fold(0.0, f64::max);
    assert_eq!(end, round(1.96 + 0.239764 / 0.625));
    // The second run, up to x = 2.96, begins level with the underside of the landing.
    let second = triangles(&mesh, "soffit")
        .into_iter()
        .flatten()
        .filter(|corner| corner[0] == 2.96)
        .map(|corner| corner[2])
        .fold(f64::INFINITY, f64::min);
    assert_eq!(second, 1.2);
}

#[test]
fn without_nosing_and_with_open_risers_only_the_steps_of_the_waist_stand_under_the_treads() {
    let mesh = mesh(
        &STRAIGHT,
        json!({ "tread": { "nosing": 0.0 }, "riser": { "closed": false } }),
    );

    assert_eq!(names(&mesh), ["tread", "riser", "waist", "soffit"]);
    assert_eq!(levels(&mesh, "tread").len(), 15);
    // No board on the last tread: the upper floor is the last riser.
    assert_eq!(
        bounds(&mesh, "tread"),
        [[1.0, 1.5, 0.135], [5.2, 2.5, 2.625]]
    );
    assert_eq!(
        bounds(&mesh, "riser")[1],
        [round(1.0 + 14.0 * 0.28), 2.5, 2.585]
    );
}

#[test]
fn a_landing_never_lies_below_the_floor_and_a_thin_one_rests_on_the_waist() {
    // A walking line that begins with the landing: one riser of 0.175 m up to it.
    let line = [[0.0, 0.0], [0.5, 0.0], [0.5, 4.7]];
    let thick = mesh(&line, json!({}));
    assert_eq!(bounds(&thick, "landing-bottom")[0][2], 0.0);
    assert_eq!(levels(&thick, "landing-top"), [0.175]);

    let thin = mesh(&line, json!({ "landing": { "thickness": 0.1 } }));
    assert_eq!(bounds(&thin, "landing-bottom")[0][2], 0.075);
    // The board under its edge, then the foot of the waist.
    assert_eq!(bounds(&thin, "riser")[0], [0.0, -0.5, 0.0]);
    assert_eq!(bounds(&thin, "soffit")[0][2], 0.0);
}

#[test]
fn a_landing_thicker_than_the_waist_shows_its_edge_below_the_first_run() {
    let mesh = mesh(&L_LEFT, json!({ "landing": { "thickness": 0.6 } }));

    // The riser ends on the last tread at 1.225 m; from there down to 0.8 m it is the edge.
    let edge = triangles(&mesh, "landing-edge")
        .into_iter()
        .filter(|corners| {
            corners
                .iter()
                .all(|corner| corner[0] == 1.96 && corner[1] <= 0.5)
        })
        .flatten()
        .map(|corner| corner[2])
        .fold((f64::INFINITY, 0.0_f64), |(low, high), z| {
            (low.min(z), high.max(z))
        });
    assert_eq!(edge, (0.8, 1.225));
}

/// `parameters` of a stair with stringers of 0.3 × 0.05 m, `more` besides.
fn stringers(more: Value) -> Value {
    let mut parameters = json!({ "construction": "stringer" });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    parameters
}

/// The corners of the group `name` that `holds`, from the lowest to the highest.
fn heights_at(mesh: &DisplayMesh, name: &str, holds: impl Fn(&[f64; 3]) -> bool) -> [f64; 2] {
    triangles(mesh, name)
        .iter()
        .flatten()
        .filter(|corner| holds(corner))
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], corner| {
            [low.min(corner[2]), high.max(corner[2])]
        })
}

// Every stringer of these stairs: 0.3 m across the slope of 0.175 : 0.28 are 0.3 × √(1 +
// 0.625²) = 0.353774 m upright. The steps reach from 0.03 × 0.625 = 0.01875 m above the line
// through the front edges of the steps to 0.04 + 0.175 + 0.02 × 0.625 = 0.2275 m below it; what
// is left over lies half above and half below them. So the upper edge runs 0.072512 m above
// that line, the lower one 0.281262 m below it.

#[test]
fn stringers_lie_inside_the_width_and_the_steps_between_them() {
    let mesh = mesh(&STRAIGHT, stringers(json!({})));

    assert_eq!(
        names(&mesh),
        ["riser", "tread", "stringer-left", "stringer-right"]
    );
    assert_eq!(levels(&mesh, "tread").len(), 15);
    assert_eq!(
        bounds(&mesh, "tread"),
        [[0.97, 1.55, 0.0], [5.2, 2.45, 2.8]]
    );
    // From the nosing of the first tread to the Austritt, from floor to floor.
    assert_eq!(
        bounds(&mesh, "stringer-left"),
        [[0.97, 2.45, 0.0], [5.2, 2.5, 2.8]]
    );
    assert_eq!(
        bounds(&mesh, "stringer-right"),
        [[0.97, 1.5, 0.0], [5.2, 1.55, 2.8]]
    );
}

#[test]
fn a_stringer_leans_like_the_run_and_is_cut_off_at_both_floors() {
    let mesh = mesh(&STRAIGHT, stringers(json!({})));

    // At its foot 3 cm before the first riser, whose front edge lies at 0.175 m.
    assert_eq!(
        heights_at(&mesh, "stringer-left", |corner| corner[0] == 0.97),
        [0.0, round(0.175 - 0.01875 + 0.072512)]
    );
    // The upper floor cuts it off level; at the Austritt its underside lies below that floor.
    assert_eq!(
        heights_at(&mesh, "stringer-left", |corner| corner[0] == 5.2),
        [round(2.8 - 0.281262), 2.8]
    );
    assert_eq!(levels(&mesh, "stringer-left"), [2.8]);
    // It leaves the floor where its lower edge reaches it.
    let lifts = triangles(&mesh, "stringer-left")
        .iter()
        .flatten()
        .filter(|corner| corner[2] == 0.0)
        .map(|corner| corner[0])
        .fold(0.0, f64::max);
    assert_eq!(lifts, round(1.0 + (0.281262 - 0.175) / 0.625));
}

#[test]
fn a_stringer_on_one_side_leaves_the_steps_the_other_edge() {
    for (side, name, [from, to]) in [
        ("left", "stringer-left", [1.5, 2.45]),
        ("right", "stringer-right", [1.55, 2.5]),
    ] {
        let mesh = mesh(
            &STRAIGHT,
            stringers(json!({ "stringer": { "side": side } })),
        );

        assert_eq!(names(&mesh), ["riser", "tread", name]);
        let tread = bounds(&mesh, "tread");
        assert_eq!([tread[0][1], tread[1][1]], [from, to]);
    }
}

#[test]
fn round_a_landing_the_outer_stringer_runs_level_and_the_inner_one_is_a_post() {
    for (line, [outer, inner]) in [
        (&L_LEFT[..], ["stringer-right", "stringer-left"]),
        (&L_RIGHT[..], ["stringer-left", "stringer-right"]),
        (&U_LEFT[..], ["stringer-right", "stringer-left"]),
        (&U_RIGHT[..], ["stringer-left", "stringer-right"]),
    ] {
        let mesh = mesh(line, stringers(json!({})));

        assert_eq!(
            names(&mesh),
            [
                "riser",
                "tread",
                "landing-edge",
                "landing-bottom",
                "landing-top",
                "stringer-left",
                "stringer-right"
            ],
            "{line:?}"
        );
        // 0.3 m high on the landing at 1.4 m, its upper edge as far above it as above the steps.
        let level = 1.4 + 0.072512;
        assert_eq!(levels(&mesh, outer), [round(level), 2.8], "{line:?}");
        // Its far edge lies on that of the landing at x = 2.96.
        let far = heights_at(&mesh, outer, |corner| {
            corner[0] == 2.96 && corner[1].abs() == 0.5 && corner[2] < level + 1e-5
        });
        assert_eq!(far, [round(level - 0.3), round(level)], "{line:?}");
        // At the inner edge the landing is shorter than a going: from the lower edge of the
        // stringer that arrives to the upper edge of the one that leaves, a riser higher.
        assert_eq!(
            levels(&mesh, inner),
            [round(level + 0.175), 2.8],
            "{line:?}"
        );
        let post = heights_at(&mesh, inner, |corner| {
            corner[0] == 2.01 && corner[1].abs() == 0.45
        });
        assert_eq!(
            post,
            [round(1.4 - 0.281262), round(level + 0.175)],
            "{line:?}"
        );
    }
}

#[test]
fn the_landing_lies_between_the_stringers() {
    let mesh = mesh(&L_LEFT, stringers(json!({})));

    // Two plates, the lower one up to the last tread at 1.225 m (see `parts.rs`).
    assert_eq!(
        bounds(&mesh, "landing-top"),
        [[1.96, -0.45, 1.225], [2.91, 0.5, 1.4]]
    );
    let outer = bounds(&mesh, "stringer-right");
    assert_eq!([outer[0][1], outer[1][0]], [-0.5, 2.96]);
}

#[test]
fn between_stringers_open_risers_have_no_body_and_closed_ones_their_thickness() {
    let open = mesh(
        &STRAIGHT,
        stringers(json!({ "riser": { "closed": false } })),
    );
    assert_eq!(names(&open), ["tread", "stringer-left", "stringer-right"]);

    let closed = mesh(
        &STRAIGHT,
        stringers(json!({ "riser": { "closed": true, "thickness": 0.05 } })),
    );
    // The first board stands on the floor: its front and its back.
    let mut board: Vec<f64> = triangles(&closed, "riser")
        .iter()
        .flatten()
        .filter(|corner| corner[2] == 0.0)
        .map(|corner| corner[0])
        .collect();
    board.sort_by(f64::total_cmp);
    board.dedup();
    assert_eq!(board, [1.0, 1.05]);
}

#[test]
fn between_stringers_the_nosing_moves_the_front_of_the_treads_only() {
    let with = |nosing: f64| {
        mesh(
            &STRAIGHT,
            stringers(json!({ "tread": { "nosing": nosing } })),
        )
    };
    let (without, wide) = (with(0.0), with(0.05));

    assert_eq!(bounds(&without, "tread")[0][0], 1.0);
    assert_eq!(bounds(&wide, "tread")[0][0], 0.95);
    let fronts = |mesh: &DisplayMesh| {
        let mut fronts: Vec<f64> = triangles(mesh, "riser")
            .iter()
            .flatten()
            .map(|corner| corner[0])
            .collect();
        fronts.sort_by(f64::total_cmp);
        fronts.dedup();
        fronts
    };
    assert_eq!(fronts(&without), fronts(&wide));
    assert_eq!(levels(&without, "tread"), levels(&wide, "tread"));
}

#[test]
fn the_first_riser_board_after_a_landing_reaches_down_behind_its_edge() {
    let mesh = mesh(&L_LEFT, stringers(json!({})));

    // At y = 0.5 behind the landing at 1.4 m, 4 cm down as behind a tread.
    let front = heights_at(&mesh, "riser", |corner| corner[1] == 0.5);
    assert_eq!(front, [1.36, 1.535]);
}

/// `parameters` of a stair with the handrail `handrail`.
fn with_handrail(handrail: Value) -> Value {
    let mut parameters = json!({ "handrail": { "enabled": true } });
    for (key, value) in handrail.as_object().unwrap() {
        parameters["handrail"][key] = value.clone();
    }
    parameters
}

/// The lowest and the highest corner of the handrail around `place` in plan, as far from it as
/// the mitre of an upright turn reaches.
fn rail_at(mesh: &DisplayMesh, place: [f64; 2]) -> [f64; 2] {
    heights_at(mesh, "handrail", |corner| {
        (corner[0] - place[0]).hypot(corner[1] - place[1]) < 0.0305
    })
}

/// Whether the values are the same but for the chords that stand for the round section.
fn assert_near<const N: usize>(actual: [f64; N], expected: [f64; N], what: &str) {
    assert!(
        std::iter::zip(actual, expected).all(|(a, b)| (a - b).abs() < 3e-4),
        "{what}: {actual:?} is not {expected:?}"
    );
}

// Every handrail of these stairs: a tube of 0.042 m, its upper edge 0.9 m above the front edges of
// the nosings, which lie 0.03 × 0.625 = 0.01875 m above the line through those of the risers. On
// the slope it is 0.042 × √(1 + 0.625²) = 0.049528 m high upright.

#[test]
fn a_handrail_leans_like_the_run_from_the_first_nosing_to_the_austritt() {
    for (side, [from, to]) in [
        ("both", [1.55, 2.45]),
        ("left", [2.408, 2.45]),
        ("right", [1.55, 1.592]),
    ] {
        let mesh = mesh(&STRAIGHT, with_handrail(json!({ "side": side })));

        assert_eq!(
            names(&mesh),
            ["riser", "tread", "waist", "soffit", "handrail"]
        );
        // 5 cm off the edges of the stair at y = 1.5 and 2.5, and not cut off at 2.8 m.
        let [min, max] = bounds(&mesh, "handrail");
        assert_near(min, [0.97, from, 0.175 + 0.9 - 0.049528], side);
        assert_near(max, [5.2, to, 2.8 + 0.01875 + 0.9], side);
        // Both ends are upright.
        for (end, front) in [(0.97, 0.175), (5.2, 2.81875)] {
            let heights = heights_at(&mesh, "handrail", |corner| corner[0] == end);
            assert_near(heights, [front + 0.9 - 0.049528, front + 0.9], side);
        }
    }
}

#[test]
fn the_distance_and_the_height_of_a_handrail_are_those_of_its_fields() {
    let mesh = mesh(
        &STRAIGHT,
        with_handrail(json!({ "wallOffset": 0.0, "height": 1.0 })),
    );

    let [min, max] = bounds(&mesh, "handrail");
    assert_near(min, [0.97, 1.5, 1.125472], "min");
    assert_near(max, [5.2, 2.5, 3.81875], "max");
}

#[test]
fn round_a_landing_the_outer_rail_runs_level_and_the_inner_one_rises_at_the_last_turn() {
    // The landing lies at 1.4 m.
    let level = [2.3 - 0.042, 2.3];
    for side in [1.0, -1.0] {
        for (across, second_run) in [(0.0, "along y"), (1.2, "back along x")] {
            let line = if across == 0.0 {
                vec![[0.0, 0.0], [2.46, 0.0], [2.46, side * 2.46]]
            } else {
                vec![
                    [0.0, 0.0],
                    [2.46, 0.0],
                    [2.46, side * across],
                    [0.0, side * across],
                ]
            };
            let mesh = mesh(&line, with_handrail(json!({})));
            let what = format!("{second_run} to the side {side}");
            let at = |[x, y]: [f64; 2]| rail_at(&mesh, [x, side * y]);

            // The outer rail 0.071 m inside the edge: level from the last nosing of the first run
            // round every corner to 0.28 + 0.03 m before the first riser of the second one.
            assert_near([at([1.93, -0.429])[1]], [2.3], &what);
            assert_near(at([2.889, -0.429]), level, &what);
            let (bend, end) = if across == 0.0 {
                ([2.889, 0.5 - 0.31], [2.889, 2.46])
            } else {
                assert_near(at([2.889, 1.629]), level, &what);
                ([1.96 + 0.31, 1.629], [0.0, 1.629])
            };
            assert_near([at(bend)[1]], [2.3], &what);
            assert_near([at(end)[1]], [3.71875], &what);

            // The inner one has 0.071 m from its last corner to that riser: upright up to the line
            // of the second run, whose upper edge there lies 0.31 - 0.071 m of slope above the
            // level, 0.021 m further back at the edge of the tube.
            let last = if across == 0.0 {
                [2.031, 0.429]
            } else {
                assert_near(at([2.031, 0.429]), level, &what);
                [2.031, 0.771]
            };
            let top = 2.3 + (0.31 - 0.071 - 0.021) * 0.625;
            assert_near(at(last), [level[0], top], &what);
        }
    }
}

#[test]
fn a_piece_of_a_handrail_too_short_for_its_mitres_becomes_one_corner() {
    // A jog of 1 cm in the Walking Line, and a turn right behind the last riser without room for
    // a change of slope before it.
    for (line, parameters) in [
        (
            vec![[0.0, 0.0], [2.46, 0.0], [2.46, 0.01], [5.0, 0.01]],
            json!({}),
        ),
        (
            L_LEFT.to_vec(),
            json!({ "tread": { "nosing": 0.0 }, "handrail": { "enabled": true, "wallOffset": 0.0 } }),
        ),
    ] {
        let mut all = with_handrail(json!({}));
        for (key, value) in parameters.as_object().unwrap() {
            all[key] = value.clone();
        }
        let mesh = mesh(&line, all);

        // It keeps inside the stair, and its end at the Austritt.
        let [min, max] = bounds(&mesh, "handrail");
        let [low, high] = [bounds(&mesh, "landing-top"), bounds(&mesh, "tread")]
            .into_iter()
            .reduce(|a, b| {
                [
                    [0, 1, 2].map(|axis| a[0][axis].min(b[0][axis])),
                    [0, 1, 2].map(|axis| a[1][axis].max(b[1][axis])),
                ]
            })
            .unwrap();
        for axis in [0, 1] {
            assert!(min[axis] >= low[axis] - 1e-4, "{line:?}: {min:?}, {low:?}");
            assert!(
                max[axis] <= high[axis] + 1e-4,
                "{line:?}: {max:?}, {high:?}"
            );
        }
    }
}

#[test]
fn a_stair_without_a_handrail_has_no_face_of_one() {
    let mesh = mesh(
        &STRAIGHT,
        json!({ "handrail": { "enabled": false, "side": "both" } }),
    );

    assert_eq!(names(&mesh), ["riser", "tread", "waist", "soffit"]);
}

#[test]
fn winders_have_a_tread_for_each_riser_but_the_last_and_no_landing() {
    let mesh = mesh(
        &[[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]],
        json!({ "form": "winder" }),
    );

    let mut faces = names(&mesh);
    faces.sort_unstable();
    assert_eq!(faces, ["riser", "soffit", "tread", "waist"]);
    let expected: Vec<f64> = (1..=15)
        .map(|step| round(0.175 * f64::from(step)))
        .collect();
    assert_eq!(levels(&mesh, "tread"), expected);
    let tread = bounds(&mesh, "tread");
    // The nosing of the first tread before the Antritt.
    assert_eq!(tread, [[-0.03, -0.5, 0.0], [3.0, 2.5, 2.8]]);
}

#[test]
fn a_spiral_stair_stands_round_its_column_from_floor_to_floor() {
    let mesh = mesh(&[[0.0, 0.0], [0.0, 0.7]], json!({ "form": "spiral" }));

    assert_eq!(bounds(&mesh, "column"), [[-0.2, 0.5, 0.0], [0.2, 0.9, 2.8]]);
    assert_eq!(levels(&mesh, "tread").len(), 15);
    // The steps reach 1.2 m from the centre.
    let tread = bounds(&mesh, "tread");
    assert_eq!((tread[0][0], tread[1][0]), (-1.2, 1.2));
    assert_eq!((tread[0][1], tread[1][1]), (-0.5, 1.9));
}

#[test]
fn a_spiral_stair_has_a_stringer_on_its_outer_side_only() {
    for (turn, outer) in [("left", "stringer-right"), ("right", "stringer-left")] {
        let mut parameters = stringers(json!({}));
        parameters["form"] = json!("spiral");
        parameters["spiral"] = json!({ "turn": turn });
        let mesh = mesh(&[[0.0, 0.0], [0.0, 0.7]], parameters);

        let sides: Vec<&str> = names(&mesh)
            .into_iter()
            .filter(|name| name.starts_with("stringer"))
            .collect();
        assert_eq!(sides, [outer]);
    }
}
