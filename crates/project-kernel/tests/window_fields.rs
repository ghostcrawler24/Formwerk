//! Rahmen, Glas, Fensterbank und Einbau des Fensters (#333): the fields of the window for its
//! frame, glazing, sills and its installation in the wall, with their bounds and conditions,
//! the frame size (Rahmenmaß) computed from the rough opening and the installation gap, the
//! empty window without frame and glass, and the parts of the window in its typed opening
//! parameters, whose cache key follows them.

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewWall, NewWindow, OpeningAnchor, OpeningParameters,
    ParameterGroup, ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, WallSide,
    apply_change, derive_opening_parameters, load_project, object_parameters, parameter_list,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// A project with the CAD Attributes of the fixture `valid-thickness-rules` (Assembly
/// `assembly-exterior-wall`: plaster 0.015, concrete core 0.2, plaster 0.015 m) and a
/// Building Material `material-glass` whose Surface `surface-glass` is 80 % transparent, with
/// the wall `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m high.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let fixture_file = |path: &str| {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../fixtures/valid-thickness-rules")
                .join(path),
        )
        .expect("fixture file should be readable")
    };
    for kind in ["layers", "pen-sets", "hatch-patterns", "assemblies"] {
        let path = format!("cad/{kind}.json");
        fixture.write(&path, fixture_file(&path));
    }
    let with_entry = |path: &str, entry: &str| {
        fixture_file(path).replacen(
            "\"entries\": [",
            &format!("\"entries\": [\n    {entry},"),
            1,
        )
    };
    fixture.write(
        "cad/surfaces.json",
        with_entry(
            "cad/surfaces.json",
            r##"{ "id": "surface-glass", "name": "Glas", "color": "#c8e6f0", "texture": null, "textureSize": [1.0, 1.0], "roughness": 0.05, "metalness": 0.0, "transparency": 0.8 }"##,
        ),
    );
    fixture.write(
        "cad/building-materials.json",
        with_entry(
            "cad/building-materials.json",
            r#"{ "id": "material-glass", "name": "Glas", "cutHatchRef": "hatch-solid", "cutForegroundPen": 1, "cutBackgroundPen": null, "surfaceRef": "surface-glass", "priority": 100 }"#,
        ),
    );
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![number("height", 2.8), number("thickness", 0.24)],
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

fn switch(key: &str, value: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(value)),
    }
}

/// `change` applied to `fixture`, which must be accepted.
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

/// „Fenster anlegen“ in `wall-001` with its centre at 2 m, the exterior on the left, 1.2 m
/// wide, 1.4 m high, 0.8 m above the floor of the wall, and `parameters`.
fn window(parameters: Vec<ParameterSetting>) -> ProjectChange {
    let mut settings = vec![
        number("width", 1.2),
        number("height", 1.4),
        number("sillHeight", 0.8),
    ];
    settings.extend(parameters);
    ProjectChange::CreateWindow(NewWindow {
        host_ref: "wall-001".to_string(),
        distance: 2.0,
        anchor: OpeningAnchor::Center,
        exterior_side: WallSide::Left,
        parameters: settings,
    })
}

/// „Einstellungen ändern“ of `window-001` with `settings`.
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

/// The value of the parameter `key` of `window-001` in `fixture`.
fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "window-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the window"))
        .value
}

/// The messages of the Validation Errors of `outcome`.
fn errors(outcome: &ChangeOutcome) -> Vec<String> {
    outcome
        .report()
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn the_window_has_fields_for_its_installation_frame_glazing_and_sills() {
    let list = parameter_list("window").expect("the window has a parameter list");
    let group_of = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} in the parameter list"))
            .group
    };

    for (key, group) in [
        ("frameWidth", ParameterGroup::Dimensions),
        ("frameHeight", ParameterGroup::Dimensions),
        ("installationGap", ParameterGroup::Dimensions),
        ("insetReference", ParameterGroup::Placement),
        ("insetOffset", ParameterGroup::Placement),
        ("windowKind", ParameterGroup::Frame),
        ("frame.sides", ParameterGroup::Frame),
        ("frame.width", ParameterGroup::Frame),
        ("frame.widths.top", ParameterGroup::Frame),
        ("frame.widths.bottom", ParameterGroup::Frame),
        ("frame.widths.left", ParameterGroup::Frame),
        ("frame.widths.right", ParameterGroup::Frame),
        ("frame.depth", ParameterGroup::Frame),
        ("frame.materialRef", ParameterGroup::Frame),
        ("glazing.thickness", ParameterGroup::Glazing),
        ("glazing.materialRef", ParameterGroup::Glazing),
        ("glazing.panes", ParameterGroup::Glazing),
        ("sillInterior", ParameterGroup::Sill),
        ("sillInterior.projection", ParameterGroup::Sill),
        ("sillInterior.thickness", ParameterGroup::Sill),
        ("sillInterior.sideOverhang", ParameterGroup::Sill),
        ("sillInterior.materialRef", ParameterGroup::Sill),
        ("sillExterior", ParameterGroup::Sill),
        ("sillExterior.projection", ParameterGroup::Sill),
        ("sillExterior.thickness", ParameterGroup::Sill),
        ("sillExterior.sideOverhang", ParameterGroup::Sill),
        ("sillExterior.materialRef", ParameterGroup::Sill),
    ] {
        assert_eq!(group_of(key), group, "{key}");
    }
    let condition_of = |key: &str| {
        let condition = list
            .iter()
            .find(|parameter| parameter.key == key)
            .and_then(|parameter| parameter.condition.clone())
            .unwrap_or_else(|| panic!("{key} has a condition"));
        (condition.key, condition.values)
    };
    // The fields of a sill only while it is switched on, those of the frame by its kind.
    assert_eq!(
        condition_of("sillExterior.projection"),
        (
            "sillExterior".to_string(),
            vec![Some(ParameterValue::Switch(true))]
        )
    );
    assert_eq!(
        condition_of("frame.width"),
        (
            "frame.sides".to_string(),
            vec![Some(ParameterValue::Text("coupled".to_string()))]
        )
    );
    assert_eq!(
        condition_of("frame.widths.top"),
        (
            "frame.sides".to_string(),
            vec![Some(ParameterValue::Text("perSide".to_string()))]
        )
    );
    assert_eq!(
        condition_of("glazing.thickness"),
        (
            "windowKind".to_string(),
            vec![Some(ParameterValue::Text("standard".to_string()))]
        )
    );
    let frame_width = list
        .iter()
        .find(|parameter| parameter.key == "frameWidth")
        .unwrap();
    assert!(frame_width.read_only, "the frame size is computed");
}

#[test]
fn the_frame_size_is_the_rough_opening_less_the_installation_gap_on_every_side() {
    let fixture = project();
    accepted(&fixture, window(vec![number("installationGap", 0.015)]));

    assert_eq!(
        value(&fixture, "frameWidth"),
        Some(ParameterValue::Number(1.17))
    );
    assert_eq!(
        value(&fixture, "frameHeight"),
        Some(ParameterValue::Number(1.37))
    );
    assert_eq!(the_window(&fixture).frame_size(), [1.17, 1.37]);
    let record =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();
    assert!(!record.contains("frameWidth"), "never stored: {record}");
    // A computed value cannot be set.
    let set = apply_change(fixture.path(), &change(vec![number("frameWidth", 1.0)]));
    assert!(
        set.unwrap_err().to_string().contains("frameWidth"),
        "an invalid change"
    );
}

#[test]
fn a_new_window_has_a_frame_and_glazing_and_no_sills() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    let window = the_window(&fixture);
    assert_eq!(window.installation_gap(), 0.01);
    let parts = window.window().expect("a window has the parts of a window");
    let frame = parts.frame().expect("a standard window has a frame");
    assert_eq!(frame.widths(), [0.07; 4]);
    assert_eq!(frame.depth(), 0.07);
    let glazing = parts.glazing().expect("and glass");
    assert_eq!(glazing.thickness(), 0.024);
    assert_eq!(glazing.panes(), 2);
    assert!(parts.sill_interior().is_none());
    assert!(parts.sill_exterior().is_none());
    assert_eq!(
        value(&fixture, "frame.sides"),
        Some(ParameterValue::Text("coupled".to_string()))
    );
}

#[test]
fn the_frame_widths_are_coupled_or_set_per_side_seen_from_outside() {
    let fixture = project();
    accepted(&fixture, window(vec![number("frame.width", 0.08)]));
    assert_eq!(
        the_window(&fixture)
            .window()
            .unwrap()
            .frame()
            .unwrap()
            .widths(),
        [0.08; 4]
    );

    accepted(
        &fixture,
        change(vec![
            text("frame.sides", "perSide"),
            number("frame.widths.top", 0.1),
            number("frame.widths.bottom", 0.12),
        ]),
    );

    let frame = the_window(&fixture)
        .window()
        .unwrap()
        .frame()
        .unwrap()
        .clone();
    // Top, bottom, left, right: the sides not set keep the coupled width.
    assert_eq!(frame.widths(), [0.1, 0.12, 0.08, 0.08]);
    assert_eq!(
        value(&fixture, "frame.sides"),
        Some(ParameterValue::Text("perSide".to_string()))
    );
    let record =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();
    assert!(
        !record.contains("\"sides\""),
        "no field of the record: {record}"
    );

    accepted(&fixture, change(vec![text("frame.sides", "coupled")]));
    assert_eq!(
        the_window(&fixture)
            .window()
            .unwrap()
            .frame()
            .unwrap()
            .widths(),
        [0.1; 4],
        "coupled again with the width of the top"
    );
}

#[test]
fn a_frame_wider_than_half_the_frame_size_or_not_wider_than_zero_is_a_validation_error() {
    let fixture = project();

    let too_wide = apply_change(fixture.path(), &window(vec![number("frame.width", 0.6)])).unwrap();
    let zero = apply_change(fixture.path(), &window(vec![number("frame.width", 0.0)])).unwrap();
    let no_glass = apply_change(
        fixture.path(),
        &window(vec![number("glazing.thickness", 0.0)]),
    )
    .unwrap();
    let four_panes =
        apply_change(fixture.path(), &window(vec![number("glazing.panes", 4.0)])).unwrap();

    assert_eq!(too_wide.status(), ChangeStatus::Blocked);
    assert_eq!(
        errors(&too_wide),
        ["window opening window-001 frame.width must be less than half the frame width 1.18"]
    );
    assert_eq!(
        errors(&zero),
        ["window opening window-001 frame.width must be greater than zero"]
    );
    assert_eq!(
        errors(&no_glass),
        ["window opening window-001 glazing.thickness must be greater than zero"]
    );
    assert_eq!(
        errors(&four_panes),
        ["window opening window-001 glazing.panes must be from 1 to 3"]
    );
}

#[test]
fn an_empty_window_has_no_frame_and_no_glass() {
    let fixture = project();
    accepted(&fixture, window(vec![text("windowKind", "empty")]));

    let window = the_window(&fixture);
    let parts = window.window().unwrap();
    assert!(parts.frame().is_none());
    assert!(parts.glazing().is_none());
    // Its frame fields do not apply: setting one is an invalid change.
    let set = apply_change(
        fixture.path(),
        &change(vec![number("glazing.thickness", 0.03)]),
    );
    assert!(set.unwrap_err().to_string().contains("does not apply"));
}

#[test]
fn each_sill_is_switched_on_by_itself_with_its_projection_thickness_overhang_and_material() {
    let fixture = project();
    accepted(&fixture, window(Vec::new()));

    accepted(
        &fixture,
        change(vec![
            switch("sillExterior", true),
            number("sillExterior.projection", 0.06),
            text("sillExterior.materialRef", "material-concrete"),
        ]),
    );

    let window = the_window(&fixture);
    let parts = window.window().unwrap();
    assert!(parts.sill_interior().is_none(), "the inside one stays off");
    let sill = parts.sill_exterior().expect("the outside one is on");
    assert_eq!(sill.projection(), 0.06);
    assert_eq!(sill.thickness(), 0.03);
    assert_eq!(sill.side_overhang(), 0.02);
    assert_eq!(sill.material(), Some("material-concrete"));
    assert_eq!(sill.surface(), Some("surface-concrete"));
    assert_eq!(
        value(&fixture, "sillExterior"),
        Some(ParameterValue::Switch(true))
    );
    assert_eq!(
        value(&fixture, "sillInterior"),
        Some(ParameterValue::Switch(false))
    );

    accepted(&fixture, change(vec![switch("sillExterior", false)]));
    assert!(
        the_window(&fixture)
            .window()
            .unwrap()
            .sill_exterior()
            .is_none()
    );
    let record =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/window-001.json")).unwrap();
    assert!(!record.contains("sillExterior"), "{record}");
}

#[test]
fn the_installation_position_places_the_frame_in_the_depth_of_the_wall() {
    // The wall is 0.24 m thick round its axis, its left face at 0.12 outside.
    let faces = |parameters: Vec<ParameterSetting>| {
        let fixture = project();
        accepted(
            &fixture,
            window(
                [number("frame.depth", 0.07)]
                    .into_iter()
                    .chain(parameters)
                    .collect(),
            ),
        );
        let window = the_window(&fixture);
        assert_eq!(window.wall_faces(), [0.12, -0.12]);
        window
            .inset_faces()
            .map(|across| (across * 1e9).round() / 1e9)
    };

    assert_eq!(
        faces(vec![
            text("insetReference", "exterior"),
            number("insetOffset", 0.02)
        ]),
        [0.1, 0.03]
    );
    assert_eq!(
        faces(vec![
            text("insetReference", "interior"),
            number("insetOffset", 0.02)
        ]),
        [-0.03, -0.1]
    );
    assert_eq!(
        faces(vec![
            text("insetReference", "center"),
            number("insetOffset", 0.01)
        ]),
        [0.025, -0.045]
    );
    // A wall with direct thickness is one core layer.
    assert_eq!(faces(vec![text("insetReference", "core")]), [0.12, 0.05]);
}

#[test]
fn the_core_reference_places_the_frame_at_the_outside_of_the_core_layer() {
    let fixture = project();
    let wall = fixture.path().join("objects/wall-001/object.json");
    let text_of_wall = std::fs::read_to_string(&wall).unwrap();
    std::fs::write(
        &wall,
        text_of_wall.replace(
            "\"thickness\": 0.24",
            "\"assemblyRef\": \"assembly-exterior-wall\"",
        ),
    )
    .unwrap();
    accepted(
        &fixture,
        window(vec![
            text("insetReference", "core"),
            number("frame.depth", 0.07),
        ]),
    );

    let window = the_window(&fixture);

    // Plaster 0.015 outside the core of 0.2 m, the axis in the middle of 0.23 m.
    assert_eq!(
        window
            .inset_faces()
            .map(|across| (across * 1e9).round() / 1e9),
        [0.1, 0.03]
    );
}

#[test]
fn the_glass_has_the_surface_of_its_building_material() {
    let fixture = project();
    accepted(
        &fixture,
        window(vec![text("glazing.materialRef", "material-glass")]),
    );

    let window = the_window(&fixture);
    let glazing = window.window().unwrap().glazing().unwrap();

    assert_eq!(glazing.material(), Some("material-glass"));
    assert_eq!(glazing.surface(), Some("surface-glass"));
}

#[test]
fn the_cache_key_of_the_window_changes_with_its_frame_and_with_its_building_materials() {
    let fixture = project();
    accepted(
        &fixture,
        window(vec![text("frame.materialRef", "material-concrete")]),
    );
    let key = |fixture: &ProjectFixture| the_window(fixture).metadata().cache_key().to_string();
    let first = key(&fixture);

    accepted(&fixture, change(vec![number("frame.width", 0.09)]));
    let wider_frame = key(&fixture);
    let materials = fixture.path().join("cad/building-materials.json");
    let text_of_materials = std::fs::read_to_string(&materials).unwrap();
    std::fs::write(
        &materials,
        text_of_materials.replace("\"priority\": 900", "\"priority\": 901"),
    )
    .unwrap();
    let other_material = key(&fixture);

    assert_ne!(first, wider_frame);
    assert_ne!(wider_frame, other_material);
}
