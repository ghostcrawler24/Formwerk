//! The stair in the floor plan (#606) at Seam B (ADR 0001): solid up to the break line where it
//! reaches the cut plane 1.1 m above its Base Storey, dashed beyond it, its Walking Line with a
//! dot at the Antritt and an arrow at the Austritt, the numbers of its steps, its contour pen and
//! Line Type. The Compare Mode, the Working Changes and a merge show it as one component.
//!
//! The stairs are 1 m wide and rise 2.8 m in 16 risers of 0.175 m, so the sixth step (1.05 m) is
//! the last below the cut plane, and the stair reaches it 0.05 / 0.175 = 2/7 of a going further.

use application_orchestrator::{
    ChangeOperation, CompareBase, CompareMark, CompareMarkChange, LineKind, LineTypeKind,
    MergeMark, MergeMarkChange, Orchestrator, ParameterSetting, ParameterValue, SceneLine,
    StoreyScene,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_project,
    hide_machine_git_configuration, orchestrator_with, set_test_author,
};

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");

/// The Line Type of the lines above the cut plane, which no project has to have.
const HIDDEN: &str = "builtin:hidden";

type Points = Vec<[f64; 2]>;

/// The project `valid-stair` with its stair along `walking_line` and the parameters `more`.
fn project_with(walking_line: Value, more: Value) -> ProjectFixture {
    let project = fixture_project("valid-stair");
    let mut stair: Value = serde_json::from_str(STAIR).unwrap();
    stair["placement"]["walkingLine"] = walking_line;
    for (key, value) in more.as_object().unwrap() {
        stair["parameters"][key] = value.clone();
    }
    project.write("objects/stair-001/object.json", stair.to_string());
    project
}

/// The scene of the Base Storey of that project.
fn plan(walking_line: Value, more: Value) -> StoreyScene {
    let project = project_with(walking_line, more);
    let user_data = UserDataFolder::new();
    let state = orchestrator_with(FakeEngine::new(), &user_data)
        .open_project(project.path())
        .unwrap();
    assert_eq!(state.geometry_hints, []);
    state.scenes[0].clone()
}

/// The straight stair along x from 1 to 5.2: 15 treads of 0.28 m.
fn straight() -> Value {
    json!([[1.0, 2.0], [5.2, 2.0]])
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

fn on(line: &SceneLine, axis: usize, at: f64) -> bool {
    line.points.iter().all(|point| near(point[axis], at))
}

fn dashed(line: &SceneLine) -> bool {
    line.line_type.as_deref() == Some(HIDDEN)
}

fn break_lines(scene: &StoreyScene) -> Vec<Points> {
    scene
        .lines
        .iter()
        .filter(|line| line.kind == LineKind::Contour)
        .map(|line| line.points.clone())
        .collect()
}

/// Where the lines along x at `y` run in x, in this order, each with whether it is dashed.
fn along(scene: &StoreyScene, y: f64) -> Vec<(f64, f64, bool)> {
    let mut lines: Vec<(f64, f64, bool)> = scene
        .lines
        .iter()
        .filter(|line| on(line, 1, y))
        .map(|line| {
            let last = line.points[line.points.len() - 1];
            (line.points[0][0], last[0], dashed(line))
        })
        .collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    lines
}

/// Where the edges across the straight stair lie in x, each with whether it is dashed.
fn risers(scene: &StoreyScene) -> Vec<(f64, bool)> {
    scene
        .lines
        .iter()
        .filter(|line| on(line, 0, line.points[0][0]))
        .filter(|line| {
            let [first, last] = [line.points[0], line.points[line.points.len() - 1]];
            near((first[1] - last[1]).abs(), 1.0)
        })
        .map(|line| (line.points[0][0], dashed(line)))
        .collect()
}

fn assert_near(actual: &[[f64; 2]], expected: &[[f64; 2]]) {
    assert!(
        actual.len() == expected.len()
            && std::iter::zip(actual, expected).all(|(a, b)| near(a[0], b[0]) && near(a[1], b[1])),
        "{actual:?} is not {expected:?}"
    );
}

#[test]
fn a_stair_is_solid_up_to_the_break_line_at_the_cut_plane_and_dashed_beyond_it() {
    let scene = plan(straight(), json!({}));

    // 1 + 5 · 0.28 + 2/7 · 0.28 = 2.48, across the whole run.
    let breaks = break_lines(&scene);
    let [line] = breaks.as_slice() else {
        panic!("one break line: {breaks:?}");
    };
    let [first, last] = [line[0], line[line.len() - 1]];
    assert!(near(first[1], 1.5) && near(last[1], 2.5), "{line:?}");
    assert!(near((first[0] + last[0]) / 2.0, 2.48), "{line:?}");
    assert!(line.iter().all(|point| (point[0] - 2.48).abs() < 0.14));

    // The Walking Line, solid to the break line, dashed to the Austritt.
    let walking = along(&scene, 2.0);
    assert_eq!(walking.len(), 2, "{walking:?}");
    assert!(near(walking[0].0, 1.0) && near(walking[0].1, 2.48) && !walking[0].2);
    assert!(near(walking[1].0, 2.48) && near(walking[1].1, 5.2) && walking[1].2);
    // Both sides end at the ends of the break line.
    for (y, end) in [(1.5, first[0]), (2.5, last[0])] {
        let side = along(&scene, y);
        assert_eq!(side.len(), 2, "{side:?}");
        assert!(near(side[0].1, end) && !side[0].2 && side[1].2, "{side:?}");
    }
    // Risers 1 to 5 lie before it, 7 to 16 beyond.
    let mut risers = risers(&scene);
    risers.sort_by(|a, b| a.0.total_cmp(&b.0));
    let whole: Vec<u32> = (1..=16).filter(|riser| *riser != 6).collect();
    assert_eq!(risers.len(), whole.len(), "{risers:?}");
    for (riser, (x, dashed)) in std::iter::zip(whole, risers) {
        assert!(near(x, 1.0 + 0.28 * f64::from(riser - 1)), "{riser}: {x}");
        assert_eq!(dashed, riser > 6, "riser {riser}");
    }
    // It crosses riser 6 at 2.4: solid on one side of it, dashed on the other, 1 m together.
    let sixth = |is_dashed: bool| -> f64 {
        scene
            .lines
            .iter()
            .filter(|line| on(line, 0, 2.4) && dashed(line) == is_dashed)
            .flat_map(|line| line.points.windows(2))
            .map(|ends| (ends[0][1] - ends[1][1]).abs())
            .sum()
    };
    assert!(sixth(false) > 0.5 && sixth(true) > 0.0);
    assert!(near(sixth(false) + sixth(true), 1.0));
    // The table says how the dashed lines are drawn.
    let [hidden] = scene.line_types.as_slice() else {
        panic!("one Line Type: {:?}", scene.line_types);
    };
    assert_eq!(
        (hidden.id.as_str(), hidden.kind),
        (HIDDEN, LineTypeKind::Dashed)
    );
    assert!(!hidden.dashes.is_empty());
}

#[test]
fn a_handrail_is_solid_up_to_the_break_line_and_dashed_beyond_it() {
    let with_handrail = |side: &str| {
        plan(
            straight(),
            json!({ "handrail": { "enabled": true, "side": side } }),
        )
    };
    // Its axis 0.05 m and half of its 0.042 m inside the edges at y = 1.5 and 2.5.
    let [right, left] = [1.571, 2.429];
    let both = with_handrail("both");
    for y in [right, left] {
        let rail = along(&both, y);
        let [before, beyond] = rail.as_slice() else {
            panic!("two parts: {rail:?}");
        };
        assert!(near(before.0, 1.0) && !before.2, "{rail:?}");
        assert!(near(before.1, beyond.0) && (before.1 - 2.48).abs() < 0.14);
        assert!(near(beyond.1, 5.2) && beyond.2, "{rail:?}");
    }
    assert!(
        both.lines
            .iter()
            .filter(|line| on(line, 1, left) && !dashed(line))
            .all(|line| line.kind == LineKind::View)
    );
    for (side, [on_right, on_left]) in [("left", [0, 2]), ("right", [2, 0])] {
        let scene = with_handrail(side);
        assert_eq!(along(&scene, right).len(), on_right, "{side}");
        assert_eq!(along(&scene, left).len(), on_left, "{side}");
    }
    assert!(along(&plan(straight(), json!({})), left).is_empty());
}

#[test]
fn round_a_landing_the_handrail_turns_with_the_sides_in_plan() {
    let scene = plan(
        json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]),
        json!({ "handrail": { "enabled": true } }),
    );

    // The cut plane lies on the first run: beyond it both rails go on dashed round the corner.
    for (corner, end) in [
        ([2.889, -0.429], [2.889, 2.46]),
        ([2.031, 0.429], [2.031, 2.46]),
    ] {
        let same = |a: &[f64; 2], b: [f64; 2]| near(a[0], b[0]) && near(a[1], b[1]);
        let rail = scene
            .lines
            .iter()
            .find(|line| line.points.last().is_some_and(|point| same(point, end)))
            .unwrap_or_else(|| panic!("no rail to {end:?}"));
        assert!(dashed(rail));
        assert!(rail.points.iter().any(|point| same(point, corner)));
    }
}

#[test]
fn a_stair_below_the_cut_plane_has_no_break_line_and_nothing_dashed() {
    // It ends 2.8 − 1.7 = 1.1 m above the floor, on the cut plane.
    let scene = plan(straight(), json!({ "topOffset": -1.7 }));

    assert_eq!(break_lines(&scene), Vec::<Points>::new());
    // 1.1 m in 7 risers.
    assert_eq!(risers(&scene).len(), 7);
    assert!(scene.lines.iter().all(|line| line.line_type.is_none()));
    assert_eq!(scene.line_types, []);
}

#[test]
fn a_stair_that_begins_above_the_cut_plane_is_dashed_without_a_break_line() {
    let scene = plan(straight(), json!({ "baseOffset": 1.2 }));

    assert_eq!(break_lines(&scene), Vec::<Points>::new());
    let walking = along(&scene, 2.0);
    assert!(walking.len() == 1 && walking[0].2, "{walking:?}");
    assert!(risers(&scene).iter().all(|(_, dashed)| *dashed));
    assert!(!scene.outlines.is_empty(), "a click still hits it");
}

#[test]
fn the_break_line_can_lie_on_a_landing() {
    // Both treads of the 4 risers of 0.7 m lie on the longer run, so the landing at 0.7 m begins
    // at the Antritt and goes 1 m to its corner and 0.5 m past it; the next step lies at 1.4 m.
    let scene = plan(
        json!([[0.0, 0.0], [1.0, 0.0], [1.0, 3.0]]),
        json!({ "riserCountOverride": 4 }),
    );

    // 0.4 / 0.7 of these 1.5 m, from one side of the landing to the other.
    let place = 1.5 * 0.4 / 0.7;
    let breaks = break_lines(&scene);
    let [line] = breaks.as_slice() else {
        panic!("one break line: {breaks:?}");
    };
    assert!(near(line[0][1], -0.5) && near(line[line.len() - 1][1], 0.5));
    let middle = line.len() / 2;
    assert!(
        near((line[middle - 1][0] + line[middle][0]) / 2.0, place),
        "{line:?}"
    );
    // The Walking Line goes on dashed over the corner to the Austritt.
    let ends_there = |point: &[f64; 2]| near(point[0], place) && near(point[1], 0.0);
    let below = scene.lines.iter().find(|line| {
        !dashed(line) && line.kind == LineKind::Symbol && line.points.last().is_some_and(ends_there)
    });
    assert_near(&below.unwrap().points[..1], &[[0.0, 0.0]]);
    let above = scene
        .lines
        .iter()
        .find(|line| dashed(line) && ends_there(&line.points[0]))
        .unwrap();
    assert_near(&above.points[1..2], &[[1.0, 0.0]]);
    assert_near(&above.points[above.points.len() - 1..], &[[1.0, 3.0]]);
}

#[test]
fn the_walking_line_has_a_dot_at_the_antritt_and_an_arrow_at_the_austritt() {
    let scene = plan(json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]), json!({}));

    let [dot] = scene.cut_polygons.as_slice() else {
        panic!("one dot: {:?}", scene.cut_polygons);
    };
    assert_eq!(dot.entity_id, "stair-001");
    assert!(
        dot.points
            .iter()
            .all(|[x, y]| (0.01..0.1).contains(&x.hypot(*y)))
    );
    assert_eq!(scene.hatch_patterns.len(), 1);
    assert_eq!(scene.hatch_patterns[0].id, dot.hatch_pattern_id);
    // The head: from one stroke over the tip at the Austritt to the other, upwards along y.
    let heads: Vec<&SceneLine> = scene
        .lines
        .iter()
        .filter(|line| line.points.len() == 3 && line.points[1] == [2.46, 2.46])
        .collect();
    let [head] = heads.as_slice() else {
        panic!("one arrow head: {heads:?}");
    };
    assert!(head.points[0][1] < 2.4 && near(head.points[0][1], head.points[2][1]));
    assert!(near(head.points[0][0] + head.points[2][0], 2.0 * 2.46));
}

#[test]
fn the_numbers_of_the_steps_show_only_when_asked_for() {
    let without = plan(straight(), json!({}));
    let with = plan(straight(), json!({ "plan": { "numbers": true } }));

    assert_eq!(with.lines[..without.lines.len()], without.lines[..]);
    let digits = &with.lines[without.lines.len()..];
    // 1 to 9 and 10 to 15, each digit a line of its own.
    assert_eq!(digits.len(), 9 + 2 * 6);
    // Each lies on the tread of its step, clear of the Walking Line, and is solid.
    for (index, digit) in digits.iter().enumerate() {
        let step = if index < 9 {
            index
        } else {
            9 + (index - 9) / 2
        };
        let from = 1.0 + 0.28 * step as f64;
        assert!(
            digit
                .points
                .iter()
                .all(|[x, y]| *x > from && *x < from + 0.28 && (1.5..1.95).contains(y)),
            "digit {index}: {digit:?}"
        );
        assert_eq!((digit.kind, &digit.line_type), (LineKind::Symbol, &None));
    }
}

#[test]
fn contour_pen_and_line_type_of_the_stair_hold_below_the_break_line() {
    let project = project_with(straight(), json!({}));
    let user_data = UserDataFolder::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    // Opening the project adds the Line Types of the standard set; the second is dashed.
    orchestrator.open_project(project.path()).unwrap();
    let text = |value: &str| Some(ParameterValue::Text(value.to_string()));
    let changed = orchestrator
        .change_object_parameters(
            &["stair-001".to_string()],
            &[
                ParameterSetting::number("cutContourPen", 4.0),
                ParameterSetting {
                    key: "cutContourLineTypeRef".to_string(),
                    value: text("line-type-002"),
                },
            ],
        )
        .unwrap();
    assert_accepted(&changed);

    let scene = &changed.state.scenes[0];
    assert!(scene.lines.iter().all(|line| line.pen == 4));
    assert!(scene.outlines.iter().all(|outline| outline.pen == 4));
    let line_types = |kind: LineKind| -> Vec<Option<&str>> {
        let mut types: Vec<_> = scene
            .lines
            .iter()
            .filter(|line| line.kind == kind)
            .map(|line| line.line_type.as_deref())
            .collect();
        types.sort();
        types.dedup();
        types
    };
    assert_eq!(line_types(LineKind::View), [Some("line-type-002")]);
    assert_eq!(
        line_types(LineKind::Contour),
        [None],
        "the break line is solid"
    );
    assert_eq!(line_types(LineKind::Symbol), [None, Some(HIDDEN)]);
}

/// That project with its stair in the first Model Commit.
fn committed(user_data: &UserDataFolder, project: &ProjectFixture) -> Orchestrator {
    hide_machine_git_configuration();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    set_test_author(project.path());
    orchestrator.model_commit("Treppe", "").unwrap();
    orchestrator
}

fn set_width(orchestrator: &mut Orchestrator, width: f64) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["stair-001".to_string()],
                &[ParameterSetting::number("width", width)],
            )
            .unwrap(),
    );
}

#[test]
fn working_changes_and_compare_mode_show_a_changed_stair_as_one_component() {
    let project = project_with(straight(), json!({}));
    let user_data = UserDataFolder::new();
    let mut orchestrator = committed(&user_data, &project);
    set_width(&mut orchestrator, 1.2);

    let changes = orchestrator.working_changes().unwrap().entries;
    let changed: Vec<_> = changes
        .iter()
        .map(|change| (change.entity_id.as_str(), change.operation))
        .collect();
    assert_eq!(changed, [("stair-001", ChangeOperation::Updated)]);
    let compared = orchestrator
        .compare_scene("storey-ground", &CompareBase::LastCommit, None, None)
        .unwrap();
    assert_eq!(
        compared.marks,
        [CompareMark {
            entity_id: "stair-001".to_string(),
            change: CompareMarkChange::Changed,
        }]
    );
    assert_eq!(compared.base_meshes.len(), 1);
    // The old state, 1 m wide.
    let [old] = compared.base_outlines.as_slice() else {
        panic!("one run: {:?}", compared.base_outlines);
    };
    assert_near(
        &old.points,
        &[[1.0, 1.5], [5.2, 1.5], [5.2, 2.5], [1.0, 2.5]],
    );
}

#[test]
fn a_merge_marks_a_changed_and_a_deleted_stair_as_one_component() {
    let project = project_with(straight(), json!({}));
    let user_data = UserDataFolder::new();
    let mut orchestrator = committed(&user_data, &project);
    orchestrator.create_branch("variante", None).unwrap();
    assert_accepted(
        &orchestrator
            .delete_objects(&["stair-001".to_string()])
            .unwrap(),
    );
    orchestrator.model_commit("Ohne Treppe", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    set_width(&mut orchestrator, 1.2);
    orchestrator.model_commit("Breiter", "").unwrap();
    orchestrator.merge_start("variante").unwrap();

    let scenes = orchestrator.merge_scene("storey-ground").unwrap();

    let mark = |change| {
        [MergeMark {
            entity_id: "stair-001".to_string(),
            change,
            confirmed: false,
        }]
    };
    assert_eq!(scenes.target.marks, mark(MergeMarkChange::Updated));
    assert_eq!(scenes.incoming.marks, mark(MergeMarkChange::Deleted));
    assert!(scenes.incoming.scene.lines.is_empty());
    assert_eq!(scenes.incoming.deleted_meshes.len(), 1);
    assert_eq!(scenes.incoming.deleted_outlines.len(), 1);
}

/// The lines of `scene` from one corner to another, as the risers of a wound stair.
fn straight_lines(scene: &StoreyScene, is_dashed: bool) -> usize {
    scene
        .lines
        .iter()
        .filter(|line| line.points.len() == 2 && dashed(line) == is_dashed)
        .count()
}

#[test]
fn a_stair_with_winders_has_a_line_for_each_riser_and_its_break_line_on_a_step() {
    let scene = plan(
        json!([[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]]),
        json!({ "form": "winder", "plan": { "numbers": true } }),
    );

    // The sixth step lies from 5/3 to 2 m; its middle is reached 2/7 of a going further.
    let place = 5.0 / 3.0 + 2.0 / 7.0 / 3.0;
    let [line] = break_lines(&scene).try_into().expect("one break line");
    assert!(near(line[0][1], -0.5) && near(line[line.len() - 1][1], 0.5));
    // The Walking Line is solid up to it, then goes on dashed round the corner to the Austritt.
    let on_line = |point: &[f64; 2]| near(point[1], 0.0) && (point[0] - place).abs() < 0.14;
    let beyond = scene
        .lines
        .iter()
        .find(|line| dashed(line) && on_line(&line.points[0]) && line.points.len() == 3)
        .expect("the Walking Line beyond the break line");
    assert_near(&beyond.points[1..], &[[2.5, 0.0], [2.5, 2.5]]);
    // Six risers before it and ten beyond.
    assert_eq!(straight_lines(&scene, true), 10);
    let digits = 9 + 2 * 6;
    let symbols = scene.lines.iter().filter(|line| {
        line.kind == LineKind::Symbol && line.points.len() >= 2 && line.line_type.is_none()
    });
    // The Walking Line, the head of its arrow and the digits.
    assert_eq!(symbols.count(), 2 + digits);
}

#[test]
fn a_spiral_stair_shows_its_column_and_turns_as_it_climbs() {
    let scene = plan(json!([[0.0, 0.0], [0.0, 0.7]]), json!({ "form": "spiral" }));

    // The column is a closed ring of 24 corners, solid as it stands on the floor.
    let rings: Vec<&SceneLine> = scene
        .lines
        .iter()
        .filter(|line| line.points.len() == 25 && line.points[0] == line.points[24])
        .collect();
    let [ring] = rings.as_slice() else {
        panic!("one column: {rings:?}");
    };
    assert!(!dashed(ring));
    // Its sides are straight, so between two corners it is a little closer.
    let is_on_column = |[x, y]: &[f64; 2]| (0.198..0.200_001).contains(&x.hypot(y - 0.7));
    assert!(ring.points.iter().all(is_on_column));
    // Every riser points to the centre: from the column to the outer side.
    let risers = scene
        .lines
        .iter()
        .filter(|line| line.points.len() == 2 && line.points.iter().any(is_on_column));
    assert!(risers.count() >= 16);
    let [line] = break_lines(&scene).try_into().expect("one break line");
    // At 1.1 m it is 5 and 2/7 steps of 24 degrees round, on the upper right.
    assert!(line.iter().all(|[x, _]| *x > 0.0), "{line:?}");
    // The arrow at the Austritt, once round, points like the first step: along x.
    let head = scene
        .lines
        .iter()
        .find(|line| line.points.len() == 3 && line.points[1] == [0.0, 0.0])
        .expect("the arrow head");
    assert!(head.points[0][0] < 0.0 && near(head.points[0][0], head.points[2][0]));
}

#[test]
fn a_spiral_stair_below_or_above_the_cut_plane_is_all_solid_or_all_dashed() {
    let line = json!([[0.0, 0.0], [0.0, 0.7]]);
    let low = plan(line.clone(), json!({ "form": "spiral", "topOffset": -1.7 }));
    assert_eq!(break_lines(&low), Vec::<Points>::new());
    assert!(low.lines.iter().all(|line| !dashed(line)));

    let high = plan(line, json!({ "form": "spiral", "baseOffset": 1.2 }));
    assert_eq!(break_lines(&high), Vec::<Points>::new());
    // Only the arrow head stays solid, as on every stair.
    let solid = high.lines.iter().filter(|line| !dashed(line));
    assert!(
        solid
            .map(|line| line.points.len())
            .all(|corners| corners == 3)
    );
}
