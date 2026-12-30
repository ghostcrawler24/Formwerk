//! The body of a solid stair (#605) in the neutral code of `geometry`, without OpenCascade: its
//! steps, risers, landings and its waist from the Project Kernel's typed stair parameters, one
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
