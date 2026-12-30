//! How an Umbau-Filter draws the components of each Renovation Status (#587), at Seam B
//! (ADR 0001), with a fake geometry engine: pen, colour and Line Type of the filter apply on
//! top of the Pen Set, in the contour, the hatch and the openings; empty fields leave the Pen
//! Set as it is; the geometry of the scene stays the same.

use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, NewWall, NewWindow, OpeningAnchor, ParameterSetting,
    ParameterValue, ProjectState, SceneAppearance, StoreyScene, WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, combination, orchestrator_with,
    pen_set,
};

/// The supplied Umbau-Filters „Alle“ and „Alle · Graustufen“.
const ALL: &str = "renovation-filter-001";
const ALL_GREY: &str = "renovation-filter-004";
/// The supplied Line Type „Gestrichelt“ and the Pen Set „Umbau“.
const DASHED: &str = "line-type-002";
const PEN_SET_CONVERSION: &str = "pen-set-004";

/// A wall on the ground Storey at `y`; `renovation` is the Renovation Status, none for a
/// wall without the field.
fn wall(y: f64, renovation: Option<&str>) -> NewWall {
    let mut parameters = vec![
        ParameterSetting::number("height", 2.8),
        ParameterSetting::number("thickness", 0.24),
    ];
    parameters.extend(renovation.map(|status| text("renovationStatus", status)));
    NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, y],
        end: [4.0, y],
        parameters,
        connections: Default::default(),
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

/// Draws the floor plan of the ground Storey with the filter `id`.
fn choose(orchestrator: &mut application_orchestrator::Orchestrator, id: &str) -> ProjectState {
    let filter = combination(CadAttributeKind::RenovationFilter, id);
    orchestrator
        .change_saved_view("view-001", &[filter])
        .unwrap()
}

fn colors(colors: &[(&str, &str)]) -> Option<Vec<SceneAppearance>> {
    Some(
        colors
            .iter()
            .map(|(entity_id, color)| SceneAppearance {
                entity_id: entity_id.to_string(),
                color: Some(color.to_string()),
                fill: None,
            })
            .collect(),
    )
}

/// The Line Types of the lines of the component `entity_id`, each once.
fn line_types(scene: &StoreyScene, entity_id: &str) -> Vec<Option<String>> {
    let mut types: Vec<Option<String>> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == entity_id)
        .map(|line| line.line_type.clone())
        .collect();
    types.dedup();
    types
}

/// The pens of the outlines, lines and hatch of the component `entity_id`, each once.
fn pens(scene: &StoreyScene, entity_id: &str) -> Vec<u32> {
    let mut pens: Vec<u32> = scene
        .outlines
        .iter()
        .filter(|outline| outline.entity_id == entity_id)
        .map(|outline| outline.pen)
        .chain(
            scene
                .lines
                .iter()
                .filter(|line| line.entity_id == entity_id)
                .map(|line| line.pen),
        )
        .chain(
            scene
                .cut_polygons
                .iter()
                .filter(|polygon| polygon.entity_id == entity_id)
                .map(|polygon| polygon.foreground_pen),
        )
        .collect();
    pens.sort_unstable();
    pens.dedup();
    pens
}

/// The points of everything of the floor plan, and the meshes: what a filter must not touch.
fn geometry(scene: &StoreyScene) -> impl PartialEq + std::fmt::Debug {
    (
        scene
            .outlines
            .iter()
            .map(|outline| outline.points.clone())
            .collect::<Vec<_>>(),
        scene
            .lines
            .iter()
            .map(|line| line.points.clone())
            .collect::<Vec<_>>(),
        scene
            .cut_polygons
            .iter()
            .map(|polygon| polygon.points.clone())
            .collect::<Vec<_>>(),
        scene.meshes.clone(),
    )
}

/// A new project with wall-001 existing, wall-002 demolish and wall-003 new (no field).
fn three_walls(
    orchestrator: &mut application_orchestrator::Orchestrator,
    folder: &std::path::Path,
) -> ProjectState {
    orchestrator.create_project(folder).unwrap();
    orchestrator
        .create_wall(&wall(0.0, Some("existing")))
        .unwrap();
    orchestrator
        .create_wall(&wall(2.0, Some("demolish")))
        .unwrap();
    orchestrator.create_wall(&wall(4.0, None)).unwrap().state
}

#[test]
fn the_supplied_filters_draw_the_statuses_in_sia_colours_and_in_shades_of_grey_with_demolition_dashed()
 {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    let created = three_walls(&mut orchestrator, folder.path());
    let built = engine.built_walls().len();

    // Without a choice „Alle“, the first: existing black, demolish yellow, new red.
    let sia = &created.scenes[0];
    assert_eq!(
        sia.appearances,
        colors(&[
            ("wall-001", "#000000"),
            ("wall-002", "#ffcc00"),
            ("wall-003", "#ff0000"),
        ])
    );
    // The Line Types stay those of the wall.
    let own = line_types(sia, "wall-002");
    assert!(!own.contains(&Some(DASHED.to_string())));

    let chosen = choose(&mut orchestrator, ALL_GREY);
    let grey = &chosen.scenes[0];
    assert_eq!(
        grey.appearances,
        colors(&[
            ("wall-001", "#666666"),
            ("wall-002", "#999999"),
            ("wall-003", "#000000"),
        ])
    );
    assert_eq!(line_types(grey, "wall-002"), [Some(DASHED.to_string())]);
    assert_eq!(line_types(grey, "wall-001"), own);
    assert!(
        grey.line_types
            .iter()
            .any(|line_type| line_type.id == DASHED)
    );

    // Only the drawing changes.
    assert_eq!(geometry(grey), geometry(sia));
    assert_eq!(engine.built_walls().len(), built);
}

#[test]
fn a_pen_of_a_filter_draws_with_that_pen_of_the_pen_set_and_empty_fields_leave_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let created = three_walls(&mut orchestrator, folder.path());
    // The hatch of a wall whose pens are those of the Pen Set.
    let before = pens(&created.scenes[0], "wall-001");

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Create {
            kind: CadAttributeKind::RenovationFilter,
            settings: vec![
                text("name", "Abbruch mit Stift 2"),
                ParameterSetting::number("demolish.pen", 2.0),
            ],
        }])
        .unwrap();
    assert_accepted(&changed);
    let state = choose(&mut orchestrator, "renovation-filter-010");
    let scene = &state.scenes[0];

    assert_eq!(pens(scene, "wall-002"), [2]);
    assert_eq!(pens(scene, "wall-001"), before);
    assert!(scene.pens.iter().any(|pen| pen.number == 2));
    // No colour in this filter: the colours are those of the pens.
    assert_eq!(scene.appearances, None);
}

#[test]
fn a_window_of_a_status_is_drawn_like_the_filter_says() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    three_walls(&mut orchestrator, folder.path());
    let mut presets = orchestrator.tool_presets("window").unwrap();
    presets.retain(|setting| setting.key != "renovationStatus");
    presets.push(text("renovationStatus", "demolish"));
    let result = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: presets,
        })
        .unwrap();
    assert_accepted(&result);

    let state = choose(&mut orchestrator, ALL_GREY);
    let scene = &state.scenes[0];
    let id = scene.openings.as_ref().unwrap()[0].entity_id.clone();

    assert!(line_types(scene, &id).contains(&Some(DASHED.to_string())));
    let appearance = scene.appearances.as_ref().unwrap();
    assert!(
        appearance
            .iter()
            .any(|shown| shown.entity_id == id && shown.color.as_deref() == Some("#999999"))
    );
}

/// The filter file of a project from before #587: only the visibility.
fn old_filters() -> Value {
    json!({
        "schemaVersion": 1,
        "entries": [{
            "id": ALL,
            "name": "Alle",
            "existing": { "visible": true },
            "demolish": { "visible": true },
            "new": { "visible": true },
        }],
    })
}

#[test]
fn an_old_project_keeps_its_look_with_colour_by_and_a_filter_colour_goes_before_it() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    three_walls(&mut orchestrator, folder.path());
    let file = folder.path().join("cad/renovation-filters.json");
    let mut filters: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let entries_key = filters
        .as_object()
        .unwrap()
        .iter()
        .find(|(_, value)| value.is_array())
        .map(|(key, _)| key.clone())
        .unwrap();
    filters[&entries_key] = old_filters()["entries"].clone();
    std::fs::write(&file, serde_json::to_vec_pretty(&filters).unwrap()).unwrap();
    orchestrator.open_project(folder.path()).unwrap();

    let standard = orchestrator.project_state().unwrap();
    assert_eq!(standard.scenes[0].appearances, None);
    let umbau = orchestrator
        .change_saved_view("view-001", &[pen_set(PEN_SET_CONVERSION)])
        .unwrap();
    assert_eq!(
        umbau.scenes[0].appearances,
        colors(&[
            ("wall-001", "#000000"),
            ("wall-002", "#ffcc00"),
            ("wall-003", "#ff0000"),
        ])
    );

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: ALL.to_string(),
            settings: vec![text("demolish.color", "#0000ff")],
        }])
        .unwrap();
    assert_accepted(&changed);
    assert_eq!(
        orchestrator.project_state().unwrap().scenes[0].appearances,
        colors(&[
            ("wall-001", "#000000"),
            ("wall-002", "#0000ff"),
            ("wall-003", "#ff0000"),
        ])
    );
}
