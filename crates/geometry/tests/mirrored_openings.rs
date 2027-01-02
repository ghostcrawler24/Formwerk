//! „Spiegeln“ of a wall shows its windows and doors as their mirror image (#654): every part of
//! their bodies and every line of the floor plan lies after the change where the mirror at the
//! axis puts it, as the neutral code of `geometry` works them out from the project before and
//! after.

use geometry::{DisplayMesh, DoorBody, PlanLine, PlanLineKind, WallBody, WindowBody};
use project_kernel::{
    ChangeStatus, DerivedModel, ObjectTransform, OpeningKind, ProjectChange, Transformation,
    apply_change, derive_opening_parameters, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

mod support;
use support::PrismEngine;

/// The mirror axis x = 5: (x, y) goes to (10 − x, y).
const AXIS: [[f64; 2]; 2] = [[5.0, 0.0], [5.0, 1.0]];

/// The height above project zero of the cut of the floor plan.
const CUT: f64 = 1.1;

/// Coordinates nearer than this are the same: those of a mesh are `f32`.
const TOLERANCE: f64 = 1e-5;

/// What a project shows of its walls and openings: per part of a body its vertices, and the
/// segments of the lines of the floor plan, each with the name of what it belongs to.
#[derive(Debug, Default)]
struct Picture {
    vertices: Vec<(String, [f64; 3])>,
    segments: Vec<(String, [[f64; 2]; 2])>,
}

impl Picture {
    fn of(fixture: &ProjectFixture) -> Self {
        let snapshot = load_project(fixture.path()).unwrap();
        let mut picture = Self::default();
        for opening in derive_opening_parameters(&snapshot) {
            let (mesh, lines) = match opening.kind() {
                OpeningKind::Window => {
                    let body = WindowBody::from(&opening);
                    (body.display_mesh(&PrismEngine), body.plan_lines(CUT))
                }
                OpeningKind::Door => {
                    let body = DoorBody::from(&opening);
                    let mut lines = body.plan_lines(CUT);
                    if body.sliding.is_some() {
                        lines = with_dashes_as_box(lines);
                    }
                    (body.display_mesh(&PrismEngine), lines)
                }
            };
            if let Some(mesh) = mesh.unwrap() {
                picture.add_mesh(&mesh);
            }
            picture.add_lines(opening.entity_id(), &lines);
        }
        let derived = DerivedModel::of(&snapshot);
        for wall in derived.walls() {
            let body = WallBody::joined(wall, &derived);
            picture.add_lines(wall.entity_id(), &body.plan_lines(CUT).unwrap());
        }
        picture
    }

    fn add_mesh(&mut self, mesh: &DisplayMesh) {
        for group in &mesh.groups {
            for &index in &mesh.indices[group.start as usize..(group.start + group.count) as usize]
            {
                let start = index as usize * 3;
                let vertex = [0, 1, 2].map(|axis| f64::from(mesh.positions[start + axis]));
                self.vertices
                    .push((format!("{} {}", mesh.entity_id, group.name), vertex));
            }
        }
    }

    fn add_lines(&mut self, id: &str, lines: &[PlanLine]) {
        for line in lines {
            let kind = match line.kind {
                PlanLineKind::Boundary { .. } => "boundary".to_string(),
                kind => format!("{kind:?}"),
            };
            for pair in line.points.windows(2) {
                self.segments
                    .push((format!("{id} {kind}"), [pair[0], pair[1]]));
            }
        }
    }

    /// Its mirror image at [`AXIS`].
    fn mirrored(mut self) -> Self {
        for (_, [x, ..]) in &mut self.vertices {
            *x = 10.0 - *x;
        }
        for [x, _] in self.segments.iter_mut().flat_map(|(_, ends)| ends) {
            *x = 10.0 - *x;
        }
        self
    }

    /// The names of what this picture has and `other` has not at the same place.
    fn missing_in(&self, other: &Self) -> Vec<String> {
        let near = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < TOLERANCE);
        let vertices = self.vertices.iter().filter(|(name, vertex)| {
            !other
                .vertices
                .iter()
                .any(|(also, at)| also == name && near(at, vertex))
        });
        let segments = self.segments.iter().filter(|(name, [from, to])| {
            !other.segments.iter().any(|(also, [start, end])| {
                also == name
                    && (near(start, from) && near(end, to) || near(start, to) && near(end, from))
            })
        });
        let mut names = vertices
            .map(|(name, _)| name.clone())
            .chain(segments.map(|(name, _)| format!("plan: {name}")))
            .collect::<Vec<_>>();
        names.sort();
        names.dedup();
        names
    }
}

fn wall(id: &str, axis: [[f64; 3]; 2], arc_angle: f64, connections: Value) -> Value {
    json!({
        "id": id, "recordSchemaVersion": 1, "type": "wall", "role": "block",
        "name": "Wand", "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground", "connections": connections },
        "placement": { "coordinateFrame": "project", "axis": axis, "arcAngle": arc_angle },
        "parameters": { "height": 2.8, "thickness": 0.24 }
    })
}

/// The project with the wall `wall-001` from (0, 0) to (4, 0), on an arc of `arc_angle`, and in
/// it, centred 1.7 m along it, an opening of the kind `kind` with `parameters`.
fn hosted(kind: &str, arc_angle: f64, parameters: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let axis = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    fixture.write(
        "objects/wall-001/object.json",
        wall("wall-001", axis, arc_angle, json!({})).to_string(),
    );
    write_opening(&fixture, kind, 1.7, parameters);
    fixture
}

fn write_opening(fixture: &ProjectFixture, kind: &str, centre: f64, more: Value) {
    let mut parameters = if kind == "window" {
        json!({
            "opening": { "centerDistanceAlongHost": centre, "width": 1.2, "height": 1.4 },
            "sillHeight": 0.8, "exteriorSide": "left"
        })
    } else {
        json!({
            "opening": { "centerDistanceAlongHost": centre, "width": 0.9, "height": 2.1 },
            "thresholdHeight": 0.0, "hingeSide": "left", "swingSide": "left"
        })
    };
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    fixture.write(
        &format!("objects/wall-001/{kind}-001.json"),
        json!({
            "id": format!("{kind}-001"), "recordSchemaVersion": 1, "type": kind,
            "role": "subblock", "name": "Öffnung", "layerRef": "layer-001",
            "references": { "hostRef": "wall-001" },
            "placement": { "coordinateFrame": "host" },
            "parameters": parameters
        })
        .to_string(),
    );
}

/// The two walls of an L corner at (4, 0) and at the end of the first, `wall-001`, a corner
/// window with `corner` and the further parameters `more`, the exterior on the right.
fn corner_window(corner: Value, more: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for wall in [
        wall(
            "wall-001",
            [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]],
            0.0,
            json!({ "end": [{ "wallRef": "wall-002", "end": "start" }] }),
        ),
        wall(
            "wall-002",
            [[4.0, 0.0, 0.0], [4.0, 3.0, 0.0]],
            0.0,
            json!({ "start": [{ "wallRef": "wall-001", "end": "end" }] }),
        ),
    ] {
        let path = format!("objects/{}/object.json", wall["id"].as_str().unwrap());
        fixture.write(&path, wall.to_string());
    }
    let mut parameters = json!({ "exteriorSide": "right", "corner": corner });
    for (key, value) in more.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    // 1.2 m wide, up to the crossing of the axes.
    write_opening(&fixture, "window", 3.4, parameters);
    fixture
}

/// `lines` of a sliding door with the dashed outline of its open leaf as the diagonals of the box
/// it fills: the dashes begin at each corner and run round one way, so they lie elsewhere on the
/// same outline in the mirror image. The arrow stays.
fn with_dashes_as_box(lines: Vec<PlanLine>) -> Vec<PlanLine> {
    let is_dash = |line: &PlanLine| {
        matches!(line.kind, PlanLineKind::Symbol)
            && line.points.len() == 2
            && (line.points[1][0] - line.points[0][0]).hypot(line.points[1][1] - line.points[0][1])
                < 0.1
    };
    let (dashes, mut lines): (Vec<_>, Vec<_>) = lines.into_iter().partition(is_dash);
    let mut points = dashes.iter().flat_map(|line| &line.points).copied();
    if let Some(first) = points.next() {
        let [low, high] = points.fold([first, first], |[low, high], [x, y]| {
            [
                [low[0].min(x), low[1].min(y)],
                [high[0].max(x), high[1].max(y)],
            ]
        });
        // Both diagonals, so that the picture is that of the box either way round.
        for points in [vec![low, high], vec![[low[0], high[1]], [high[0], low[1]]]] {
            lines.push(PlanLine {
                kind: PlanLineKind::Symbol,
                points,
            });
        }
    }
    lines
}

/// The cases of `cases` whose project does not show its mirror image once `walls` are mirrored,
/// each with why.
fn no_mirror_image(cases: Vec<(&str, ProjectFixture)>, walls: &[&str]) -> Vec<String> {
    let mirror = ProjectChange::TransformObjects(ObjectTransform {
        entity_ids: walls.iter().map(|id| id.to_string()).collect(),
        transformation: Transformation::Mirror { axis: AXIS },
        copies: 0,
    });
    let mut wrong = Vec::new();
    for (name, fixture) in cases {
        let expected = Picture::of(&fixture).mirrored();
        assert!(!expected.vertices.is_empty(), "{name} shows no body");
        let outcome = apply_change(fixture.path(), &mirror).unwrap();
        if outcome.status() != ChangeStatus::Accepted {
            wrong.push(format!("{name}: {:?}", outcome.report().diagnostics()));
            continue;
        }
        let actual = Picture::of(&fixture);
        let mut parts = expected.missing_in(&actual);
        parts.extend(actual.missing_in(&expected));
        parts.sort();
        parts.dedup();
        if !parts.is_empty() {
            wrong.push(format!("{name}: {parts:?}"));
        }
    }
    wrong
}

#[test]
fn a_mirrored_wall_shows_its_doors_as_their_mirror_image() {
    let cases = vec![
        ("hinge", hosted("door", 0.0, json!({}))),
        (
            "hinge on the right",
            hosted("door", 0.0, json!({ "hingeSide": "right" })),
        ),
        (
            "double door",
            hosted(
                "door",
                0.0,
                json!({ "doorKind": "double", "activeLeafShare": 0.6 }),
            ),
        ),
        (
            "sliding door",
            hosted(
                "door",
                0.0,
                json!({ "doorKind": "sliding", "slideTo": "right" }),
            ),
        ),
        (
            "sliding door without a direction",
            hosted("door", 0.0, json!({ "doorKind": "sliding" })),
        ),
        (
            "pocket door",
            hosted(
                "door",
                0.0,
                json!({ "doorKind": "sliding", "slidingKind": "pocket", "slideTo": "right" }),
            ),
        ),
        ("in an arc wall", hosted("door", 60.0, json!({}))),
    ];

    assert_eq!(no_mirror_image(cases, &["wall-001"]), [""; 0]);
}

/// Two mullions and a transom, the fields all different.
fn division() -> Value {
    json!({
        "mullions": [{ "position": 0.3, "width": 0.05 }, { "position": 0.7, "width": 0.08 }],
        "transoms": [{ "position": 0.5, "width": 0.06 }],
        "fields": [
            [
                { "operation": "turn", "hinge": "left" },
                { "operation": "fixed" },
                { "operation": "tilt" }
            ],
            [
                { "operation": "fixed" },
                { "operation": "tiltTurn", "hinge": "right" },
                { "operation": "fixed" }
            ]
        ]
    })
}

fn frame() -> Value {
    json!({ "widths": { "top": 0.08, "bottom": 0.09, "left": 0.05, "right": 0.1 } })
}

#[test]
fn a_mirrored_wall_shows_its_windows_as_their_mirror_image() {
    let cases = vec![
        (
            "division",
            hosted("window", 0.0, json!({ "division": division() })),
        ),
        (
            "frame widths",
            hosted("window", 0.0, json!({ "frame": frame() })),
        ),
        (
            "division in an arc wall",
            hosted(
                "window",
                60.0,
                json!({ "division": division(), "frame": frame() }),
            ),
        ),
        (
            "division seen from the right",
            hosted(
                "window",
                0.0,
                json!({ "division": division(), "exteriorSide": "right" }),
            ),
        ),
    ];

    assert_eq!(no_mirror_image(cases, &["wall-001"]), [""; 0]);
}

#[test]
fn a_mirrored_l_corner_shows_its_corner_window_as_its_mirror_image() {
    let corner = |more: Value| {
        let mut corner = json!({ "end": "end", "legWidth": 0.8, "post": { "width": 0.1 } });
        for (key, value) in more.as_object().unwrap() {
            corner[key] = value.clone();
        }
        corner
    };
    let of_leg = json!({
        "division": { "mullions": [{ "position": 0.3, "width": 0.05 }], "transoms": [] }
    });
    let mullion = json!({ "mullions": [{ "position": 0.4, "width": 0.08 }], "transoms": [] });
    let cases = vec![
        ("corner", corner_window(corner(json!({})), json!({}))),
        (
            "corner without an end",
            corner_window(json!({ "legWidth": 0.8 }), json!({})),
        ),
        (
            "all of glass",
            corner_window(corner(json!({ "post": null })), json!({ "frame": frame() })),
        ),
        (
            "division of both legs",
            corner_window(
                corner(of_leg),
                json!({ "division": mullion, "frame": frame() }),
            ),
        ),
    ];

    assert_eq!(no_mirror_image(cases, &["wall-001", "wall-002"]), [""; 0]);
}

/// These values count across the axis or are the same on the left and on the right: they stay,
/// and the picture is the mirror image all the same.
#[test]
fn a_mirrored_wall_keeps_what_counts_across_its_axis() {
    let cases = vec![
        (
            "exterior side",
            hosted("window", 0.0, json!({ "exteriorSide": "right" })),
        ),
        (
            "installation position",
            hosted(
                "window",
                0.0,
                json!({ "insetReference": "exterior", "insetOffset": 0.02 }),
            ),
        ),
        (
            "reveal",
            hosted(
                "window",
                0.0,
                json!({ "reveal": { "headAngle": 15.0, "interiorAngle": 30.0 } }),
            ),
        ),
        (
            "sills",
            hosted(
                "window",
                0.0,
                json!({ "sillInterior": { "projection": 0.1 }, "sillExterior": {} }),
            ),
        ),
        (
            "arch",
            hosted("window", 0.0, json!({ "shape": "roundArch" })),
        ),
    ];

    assert_eq!(no_mirror_image(cases, &["wall-001"]), [""; 0]);
}
