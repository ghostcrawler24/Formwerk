//! Höhe der Öffnung mit Bezug und Anker (#334): `heightReference` (`wallBase`, `storey`,
//! `projectZero`) and `heightAnchor` (`bottom`, `top`) say which edge of the window the
//! stored value fixes (`sillHeight`, or `headHeight` with the anchor at the top) and what it
//! is measured from; the typed opening parameters give both edges above the floor of the wall.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, NewWindow, OpeningAnchor, OpeningParameters,
    ParameterGroup, ParameterSetting, ParameterValue, ProjectChange, Protrusion, StoreyEntry,
    WallSide, apply_change, derive_opening_parameters, load_project, parameter_list,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A project with the CAD Attributes of the fixture `valid-thickness-rules` and the wall
/// `wall-001` from (0, 0) to (4, 0) on `storey-ground` (elevation 0), 2.8 m high and 0.5 m
/// above the Storey (`baseOffset`), so the floor of the wall is at z = 0.5.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "layers",
        "pen-sets",
        "hatch-patterns",
        "assemblies",
        "surfaces",
        "building-materials",
    ] {
        let path = format!("cad/{kind}.json");
        fixture.write(
            &path,
            std::fs::read_to_string(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../fixtures/valid-thickness-rules")
                    .join(&path),
            )
            .unwrap(),
        );
    }
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                number("height", 2.8),
                number("thickness", 0.24),
                number("baseOffset", 0.5),
            ],
            connections: Default::default(),
        }),
    );
    fixture
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn accepted(fixture: &ProjectFixture, change: ProjectChange) -> ChangeOutcome {
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report().diagnostics()
    );
    outcome
}

/// „Fenster anlegen“ in `wall-001`, 1.2 m wide, 1.4 m high, with `parameters`.
fn window(parameters: Vec<ParameterSetting>) -> ProjectChange {
    let mut settings = vec![number("width", 1.2), number("height", 1.4)];
    settings.extend(parameters);
    ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: settings,
    })
}

fn change(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["window-001".to_string()],
        settings,
    }
}

/// The typed opening parameters of the one window of `fixture`.
fn the_window(fixture: &ProjectFixture) -> OpeningParameters {
    let snapshot = load_project(fixture.path()).unwrap();
    let mut openings = derive_opening_parameters(&snapshot);
    assert_eq!(openings.len(), 1, "{openings:?}");
    openings.remove(0)
}

/// Bottom and top of the one window of `fixture` above the floor of its wall.
fn edges(fixture: &ProjectFixture) -> [f64; 2] {
    let window = the_window(fixture);
    [window.bottom(), window.top()]
}

/// A project with a window whose height is fixed as `parameters` say.
fn with_window(parameters: Vec<ParameterSetting>) -> ProjectFixture {
    let fixture = project();
    accepted(&fixture, window(parameters));
    fixture
}

fn raise_storey(fixture: &ProjectFixture, elevation: f64) {
    accepted(
        fixture,
        ProjectChange::ChangeStoreys(vec![StoreyEntry {
            id: Some("storey-ground".to_string()),
            name: "Ground Storey".to_string(),
            elevation,
            height: 3.0,
        }]),
    );
}

#[test]
fn every_reference_with_both_anchors_gives_the_bottom_and_the_top_of_the_opening() {
    // The window is 1.4 m high; the floor of the wall is at z = 0.5, the Storey at z = 0.
    let cases: [(&str, &str, &str, f64, [f64; 2]); 6] = [
        ("wallBase", "bottom", "sillHeight", 0.8, [0.8, 2.2]),
        ("wallBase", "top", "headHeight", 2.2, [0.8, 2.2]),
        ("storey", "bottom", "sillHeight", 0.8, [0.3, 1.7]),
        ("storey", "top", "headHeight", 2.2, [0.3, 1.7]),
        ("projectZero", "bottom", "sillHeight", 1.0, [0.5, 1.9]),
        ("projectZero", "top", "headHeight", 2.5, [0.6, 2.0]),
    ];
    for (reference, anchor, key, value, expected) in cases {
        let fixture = with_window(vec![
            text("heightReference", reference),
            text("heightAnchor", anchor),
            number(key, value),
        ]);
        let actual = edges(&fixture);
        assert!(
            (actual[0] - expected[0]).abs() < 1e-9 && (actual[1] - expected[1]).abs() < 1e-9,
            "{reference} {anchor}: {actual:?} instead of {expected:?}"
        );
    }
}

#[test]
fn the_old_format_without_reference_and_anchor_measures_the_sill_from_the_floor_of_the_wall() {
    let fixture = with_window(vec![number("sillHeight", 0.9)]);
    assert_eq!(edges(&fixture), [0.9, 2.3]);
}

#[test]
fn changing_the_height_with_the_anchor_at_the_top_moves_the_bottom() {
    let fixture = with_window(vec![text("heightAnchor", "top"), number("headHeight", 2.2)]);
    accepted(&fixture, change(vec![number("height", 1.0)]));
    assert_eq!(edges(&fixture), [1.2, 2.2]);
}

#[test]
fn changing_the_height_with_the_anchor_at_the_bottom_moves_the_top() {
    let fixture = with_window(vec![number("sillHeight", 0.8)]);
    accepted(&fixture, change(vec![number("height", 1.0)]));
    assert_eq!(edges(&fixture), [0.8, 1.8]);
}

#[test]
fn raising_the_storey_leaves_an_opening_at_project_zero_where_it_was() {
    let fixture = with_window(vec![
        text("heightReference", "projectZero"),
        number("sillHeight", 1.0),
    ]);
    let before = the_window(&fixture);
    raise_storey(&fixture, 0.3);
    let after = the_window(&fixture);
    assert!((after.floor() - before.floor() - 0.3).abs() < 1e-9);
    assert!((after.floor() + after.bottom() - (before.floor() + before.bottom())).abs() < 1e-9);
}

#[test]
fn raising_the_storey_takes_an_opening_at_the_wall_base_and_at_the_storey_along() {
    for reference in ["wallBase", "storey"] {
        let fixture = with_window(vec![
            text("heightReference", reference),
            number("sillHeight", 0.8),
        ]);
        let before = the_window(&fixture);
        raise_storey(&fixture, 0.3);
        let after = the_window(&fixture);
        assert_eq!(after.bottom(), before.bottom(), "{reference}");
    }
}

#[test]
fn an_anchor_at_the_top_without_a_head_height_keeps_the_opening_where_the_sill_puts_it() {
    let fixture = with_window(vec![number("sillHeight", 0.8)]);
    accepted(&fixture, change(vec![text("heightAnchor", "top")]));
    assert_eq!(edges(&fixture), [0.8, 2.2]);
}

#[test]
fn setting_the_anchor_to_the_top_and_a_new_height_in_one_change_keeps_the_top_edge() {
    let fixture = with_window(vec![number("sillHeight", 0.8)]);
    accepted(
        &fixture,
        change(vec![number("height", 1.0), text("heightAnchor", "top")]),
    );
    assert_eq!(edges(&fixture), [1.2, 2.2]);
}

#[test]
fn setting_the_anchor_back_to_the_bottom_keeps_the_bottom_edge() {
    let fixture = with_window(vec![
        number("sillHeight", 0.5),
        text("heightAnchor", "top"),
        number("headHeight", 2.2),
    ]);
    accepted(&fixture, change(vec![number("height", 1.0)]));
    assert_eq!(edges(&fixture), [1.2, 2.2]);
    // The old sill height 0.5 is stale: the bottom edge stays where it is.
    accepted(&fixture, change(vec![text("heightAnchor", "bottom")]));
    assert_eq!(edges(&fixture), [1.2, 2.2]);
    // Also with a new height in the same change.
    accepted(&fixture, change(vec![text("heightAnchor", "top")]));
    accepted(
        &fixture,
        change(vec![number("height", 0.5), text("heightAnchor", "bottom")]),
    );
    assert_eq!(edges(&fixture), [1.2, 1.7]);
}

#[test]
fn a_change_after_which_the_opening_reaches_beyond_the_wall_goes_through_but_off_it_is_blocked() {
    // 2.2 m above the Storey is 1.7 m above the floor; plus 1.4 m is above the 2.8 m wall,
    // which is allowed (ADR 0018).
    let fixture = with_window(vec![
        text("heightReference", "storey"),
        number("sillHeight", 1.5),
    ]);
    assert!(the_window(&fixture).protrudes().is_empty());
    accepted(&fixture, change(vec![number("sillHeight", 2.2)]));
    assert_eq!(the_window(&fixture).protrudes(), [Protrusion::Top]);

    // 3.5 m above the Storey is 3.0 m above the floor, above the top of the wall.
    let outcome = apply_change(fixture.path(), &change(vec![number("sillHeight", 3.5)])).unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(the_window(&fixture).protrudes(), [Protrusion::Top]);
}

#[test]
fn a_window_may_measure_from_the_top_of_the_slab_below_it_and_without_one_from_the_wall_base() {
    // #348: the project has no slab, so the sill stays 0.8 m above the floor of the wall.
    let fixture = with_window(vec![number("sillHeight", 0.8)]);
    accepted(&fixture, change(vec![text("heightReference", "slabTop")]));
    assert_eq!(edges(&fixture), [0.8, 2.2]);
}

#[test]
fn the_group_height_has_reference_anchor_and_a_head_height_only_for_an_anchor_at_the_top() {
    let list = parameter_list("window").unwrap();
    let find = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} is a parameter of the window"))
    };
    for key in [
        "heightReference",
        "heightAnchor",
        "sillHeight",
        "headHeight",
    ] {
        assert_eq!(find(key).group, ParameterGroup::Height, "{key}");
    }
    let condition = find("headHeight").condition.as_ref().unwrap();
    assert_eq!(condition.key, "heightAnchor");
    assert_eq!(
        condition.values,
        vec![Some(ParameterValue::Text("top".to_string()))]
    );
    assert!(find("sillHeight").condition.is_some());
}
