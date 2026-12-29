//! „Decke anlegen“ (#303) at Seam B (ADR 0001): a slab through the orchestrator, its scene
//! with the slab beside the walls and its contour in the floor plan, Rückgängig and
//! Wiederholen, and the Werkzeug-Voreinstellungen of the tool *Decke* with their fallback.

use application_orchestrator::{
    ChangeStatus, LineKind, NewSlab, OutlineKind, OutlinePoint, ParameterSetting, ParameterValue,
    ProjectState, StoreyScene,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

/// A ring of straight pieces through `points`.
fn outline(points: &[[f64; 2]]) -> Vec<OutlinePoint> {
    points
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

/// A slab on the ground Storey through `points` with `parameters`.
fn slab(points: &[[f64; 2]], parameters: Vec<ParameterSetting>) -> NewSlab {
    NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: outline(points),
        parameters,
    }
}

fn set(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

fn text(value: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(value.to_string()))
}

const RECTANGLE: [[f64; 2]; 4] = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]];

fn ground(state: &ProjectState) -> &StoreyScene {
    state
        .scenes
        .iter()
        .find(|scene| scene.storey_id == "storey-ground")
        .expect("the ground Storey has a scene")
}

/// The IDs of the slabs of the ground Storey's scene.
fn slab_ids(state: &ProjectState) -> Vec<&str> {
    ground(state)
        .slabs
        .iter()
        .flatten()
        .map(|slab| slab.entity_id.as_str())
        .collect()
}

fn record(folder: &std::path::Path, id: &str) -> serde_json::Value {
    let text = std::fs::read_to_string(folder.join(format!("objects/{id}/object.json"))).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn a_slab_created_through_the_orchestrator_stands_in_the_scene_with_its_contour() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();

    let result = orchestrator
        .create_slab(&slab(&RECTANGLE, presets))
        .unwrap();

    assert_accepted(&result);
    assert_eq!(result.state.undo.as_deref(), Some("Decke anlegen"));
    let scene = ground(&result.state);
    let slabs = scene.slabs.as_ref().expect("the scene has its slabs");
    assert_eq!(slabs.len(), 1);
    assert_eq!(slabs[0].entity_id, "slab-001");
    assert_eq!(slabs[0].outline, outline(&RECTANGLE));
    assert_eq!(slabs[0].thickness, 0.25);
    assert_eq!(slabs[0].top, 0.0);
    // One mesh for its one layer.
    assert!(
        scene.meshes.iter().any(|mesh| mesh.entity_id == "slab-001"),
        "{:?}",
        scene.meshes
    );
    // Below the cut plane: its outline seen from above in the contour pen, closed.
    let outlines: Vec<_> = scene
        .outlines
        .iter()
        .filter(|outline| outline.entity_id == "slab-001")
        .collect();
    assert_eq!(outlines.len(), 1);
    assert_eq!(outlines[0].kind, OutlineKind::View);
    assert_eq!(outlines[0].points, RECTANGLE);
    assert_eq!(outlines[0].pen, 1);
    let lines: Vec<_> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == "slab-001")
        .collect();
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].kind, LineKind::View);
    assert_eq!(lines[0].points.len(), 5);
    assert_eq!(lines[0].points.first(), lines[0].points.last());
}

#[test]
fn undo_and_redo_take_the_slab_out_of_the_scene_and_back() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();
    orchestrator
        .create_slab(&slab(&RECTANGLE, presets))
        .unwrap();

    let undone = orchestrator.undo().unwrap();
    assert_eq!(slab_ids(&undone.state), Vec::<&str>::new());
    assert!(!folder.path().join("objects/slab-001").exists());

    let redone = orchestrator.redo().unwrap();
    assert_eq!(slab_ids(&redone.state), ["slab-001"]);
    assert_eq!(redone.state.undo.as_deref(), Some("Decke anlegen"));
}

#[test]
fn an_outline_that_crosses_itself_is_blocked_with_the_reason() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();

    let result = orchestrator
        .create_slab(&slab(
            &[[0.0, 0.0], [4.0, 3.0], [4.0, 0.0], [0.0, 3.0]],
            presets,
        ))
        .unwrap();

    assert_eq!(result.status, ChangeStatus::Blocked);
    assert_eq!(
        result.message.as_deref(),
        Some("Die Decke wurde nicht angelegt: slab slab-001 placement.outline crosses itself.")
    );
}

#[test]
fn the_presets_of_the_slab_start_with_the_standard_values_and_live_in_the_user_folder() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();

    let presets = orchestrator.tool_presets("slab").unwrap();

    assert_eq!(
        presets,
        [
            set("referenceSide", text("top")),
            set("referenceLayerBoundary", None),
            set("referenceOffset", None),
            set("baseOffset", Some(ParameterValue::Number(0.0))),
            set("function", text("floor")),
            set("structure", text("thickness")),
            set("thickness", Some(ParameterValue::Number(0.25))),
            set("materialRef", text("material-006")),
            set("assemblyRef", None),
            set("layerRef", text("layer-001")),
            // No cover hatch, and pen 1, no background and global without one (#320).
            set("coverHatchRef", None),
            set("coverForegroundPen", None),
            set("coverBackgroundPen", None),
            set("coverHatchOrientation", None),
            // Like the wall's (#471).
            set("cutContourPen", Some(ParameterValue::Number(1.0))),
            set("cutContourLineTypeRef", text("line-type-001")),
            // The Surfaces of the Building Material (#478).
            set("surface", None),
            set("separateSides", Some(ParameterValue::Switch(false))),
            set("sideSurfaces.top", None),
            set("sideSurfaces.bottom", None),
            set("sideSurfaces.edge", None),
            set("renovationStatus", text("new")),
        ]
    );
    orchestrator
        .save_tool_presets(
            "slab",
            &[set("thickness", Some(ParameterValue::Number(0.3)))],
        )
        .unwrap();
    let restarted = orchestrator_with(FakeEngine::new(), &user_data);
    assert_eq!(restarted.has_saved_tool_presets("slab"), Ok(true));
    // The wall's are not the slab's.
    assert_eq!(restarted.has_saved_tool_presets("wall"), Ok(false));
}

#[test]
fn a_reference_of_the_presets_the_project_lacks_falls_back_with_a_notice() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .save_tool_presets(
            "slab",
            &[
                set("structure", text("assembly")),
                set("assemblyRef", text("assembly-099")),
                set("layerRef", text("layer-099")),
            ],
        )
        .unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();

    let result = orchestrator
        .create_slab(&slab(&RECTANGLE, presets))
        .unwrap();

    assert_eq!(
        result.status,
        ChangeStatus::Accepted,
        "{:?}",
        result.message
    );
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Decke hat die Dicke 0,25 m ohne Baustoff. \
             Den Layer „layer-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Decke liegt auf „Wand“."
        )
    );
    let record = record(folder.path(), "slab-001");
    assert_eq!(record["layerRef"], "layer-001");
    assert_eq!(
        record["parameters"],
        serde_json::json!({
            "referenceSide": "top",
            "baseOffset": 0.0,
            "function": "floor",
            "thickness": 0.25,
            "cutContourPen": 1,
            "cutContourLineTypeRef": "line-type-001"
        })
    );
}

#[test]
fn the_presets_of_the_slab_keep_pen_and_line_type_of_the_contour_and_new_slabs_take_them() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .save_tool_presets(
            "slab",
            &[
                set("cutContourPen", Some(ParameterValue::Number(5.0))),
                set("cutContourLineTypeRef", text("line-type-002")),
            ],
        )
        .unwrap();
    let mut restarted = orchestrator_with(FakeEngine::new(), &user_data);
    restarted.open_project(folder.path()).unwrap();
    let presets = restarted.tool_presets("slab").unwrap();

    let result = restarted.create_slab(&slab(&RECTANGLE, presets)).unwrap();

    assert_accepted(&result);
    assert_eq!(result.notice, None);
    let parameters = &record(folder.path(), "slab-001")["parameters"];
    assert_eq!(parameters["cutContourPen"], 5);
    assert_eq!(parameters["cutContourLineTypeRef"], "line-type-002");
}

#[test]
fn a_line_type_of_the_presets_the_project_lacks_falls_back_to_the_first_solid_one() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .save_tool_presets(
            "slab",
            &[set("cutContourLineTypeRef", text("line-type-099"))],
        )
        .unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();

    let result = orchestrator
        .create_slab(&slab(&RECTANGLE, presets))
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Den Linientyp „line-type-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Kontur der Decke hat „Durchgezogen“."
        )
    );
    assert_eq!(
        record(folder.path(), "slab-001")["parameters"]["cutContourLineTypeRef"],
        "line-type-001"
    );
}

#[test]
fn a_new_slab_takes_the_surfaces_of_the_presets_and_one_the_project_lacks_falls_back() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    orchestrator
        .save_tool_presets(
            "slab",
            &[
                set("separateSides", Some(ParameterValue::Switch(true))),
                set("sideSurfaces.top", text("surface-002")),
                set("sideSurfaces.bottom", text("surface-099")),
            ],
        )
        .unwrap();
    let presets = orchestrator.tool_presets("slab").unwrap();

    let result = orchestrator
        .create_slab(&slab(&RECTANGLE, presets))
        .unwrap();

    assert_accepted(&result);
    assert_eq!(
        result.notice.as_deref(),
        Some(
            "Die Oberfläche „surface-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Seite zeigt die Oberfläche des Baustoffs."
        )
    );
    assert_eq!(
        record(folder.path(), "slab-001")["parameters"]["sideSurfaces"],
        serde_json::json!({ "top": "surface-002" })
    );
}
