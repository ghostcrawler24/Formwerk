//! The new components of every tool with Werkzeug-Voreinstellungen at Seam B (ADR 0001, #551):
//! what wall, slab, window, door and stair get from their saved presets, with every reference in the
//! project and with references the project lacks, and the notice that names each fallback.

use std::path::Path;

use application_orchestrator::{
    CadAttributeEdit, ChangeResult, NewDoor, NewSlab, NewStair, NewWall, NewWindow, OpeningAnchor,
    Orchestrator, OutlinePoint, ParameterSetting, ParameterValue, StoreyEntry, WallSide,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(key: &str, value: &str) -> ParameterSetting {
    set(key, ParameterValue::Text(value.to_string()))
}

fn number(key: &str, value: f64) -> ParameterSetting {
    set(key, ParameterValue::Number(value))
}

/// The tool `tool` makes its component with `parameters`, as the UI sends them: the wall and
/// the slab on the ground Storey, the window and the door in `wall-001`, the stair from the ground
/// Storey up to `storey-001`.
fn create(
    orchestrator: &mut Orchestrator,
    tool: &str,
    parameters: Vec<ParameterSetting>,
) -> ChangeResult {
    let base_storey = "storey-ground".to_string();
    let host_ref = "wall-001".to_string();
    match tool {
        "wall" => orchestrator.create_wall(&NewWall {
            base_storey,
            start: [0.0, 5.0],
            end: [4.0, 5.0],
            parameters,
            connections: Default::default(),
        }),
        "slab" => orchestrator.create_slab(&NewSlab {
            base_storey,
            outline: [[0.0, 10.0], [4.0, 10.0], [4.0, 13.0], [0.0, 13.0]]
                .map(|point| OutlinePoint {
                    point,
                    bulge: 0.0,
                    edge_angle: None,
                })
                .to_vec(),
            parameters,
        }),
        "window" => orchestrator.create_window(&NewWindow {
            host_ref,
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters,
        }),
        "door" => orchestrator.create_door(&NewDoor {
            host_ref,
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters,
        }),
        "stair" => orchestrator.create_stair(&NewStair {
            base_storey,
            top_storey: "storey-001".to_string(),
            walking_line: vec![[1.0, 2.0], [5.2, 2.0]],
            parameters,
        }),
        _ => panic!("{tool} is no tool with presets"),
    }
    .unwrap()
}

/// A new project of two Storeys with `wall-001`, in which the Assembly `assembly-002` is for roofs only; the
/// presets `presets` saved for the tool `tool`, and then its component made with them: what of
/// its record comes from the presets, and the notice.
fn component_from_presets(tool: &str, presets: &[ParameterSetting]) -> (Value, Option<String>) {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 2.8,
    };
    assert_accepted(
        &orchestrator
            .change_storeys(&[
                storey(Some("storey-ground"), "Erdgeschoss", 0.0),
                storey(None, "Obergeschoss", 2.8),
            ])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Change {
                id: "assembly-002".to_string(),
                settings: ["wall", "slab"]
                    .map(|kind| set(&format!("useWith.{kind}"), ParameterValue::Switch(false)))
                    .to_vec(),
            }])
            .unwrap(),
    );
    orchestrator.save_tool_presets(tool, presets).unwrap();
    let presets = orchestrator.tool_presets(tool).unwrap();

    let result = create(&mut orchestrator, tool, presets);

    assert_accepted(&result);
    let path = match tool {
        "wall" => "objects/wall-002/object.json",
        "slab" => "objects/slab-001/object.json",
        "stair" => "objects/stair-001/object.json",
        "window" => "objects/wall-001/window-001.json",
        _ => "objects/wall-001/door-001.json",
    };
    (from_presets(folder.path(), path), result.notice)
}

/// The fields of the record at `path` that a tool fills from its presets.
fn from_presets(folder: &Path, path: &str) -> Value {
    let record: Value =
        serde_json::from_str(&std::fs::read_to_string(folder.join(path)).unwrap()).unwrap();
    json!({
        "layerRef": record["layerRef"],
        "renovationStatus": record["renovationStatus"],
        "references": record["references"],
        "parameters": record["parameters"],
    })
}

/// „Den Layer „layer-099“ der Voreinstellung gibt es im Projekt nicht“, for `what` „Den Layer“
/// and `id` `layer-099`.
fn missing(what: &str, id: &str) -> String {
    format!("{what} „{id}“ der Voreinstellung gibt es im Projekt nicht")
}

/// What the presets of the wall and the slab name that the project lacks, beside an Assembly.
fn missing_references() -> Vec<ParameterSetting> {
    vec![
        text("materialRef", "material-099"),
        text("layerRef", "layer-099"),
        text("cutContourLineTypeRef", "line-type-099"),
        set("separateSides", ParameterValue::Switch(true)),
        text("sideSurfaces.top", "surface-099"),
        text("sideSurfaces.bottom", "surface-002"),
        text("renovationStatus", "existing"),
    ]
}

#[test]
fn a_new_wall_takes_the_presets_and_says_which_reference_fell_back() {
    let mut presets = missing_references();
    presets.extend([
        number("height", 3.0),
        number("thickness", 0.3),
        text("topStorey", "storey-099"),
    ]);

    let (wall, notice) = component_from_presets("wall", &presets);

    assert_eq!(
        wall,
        json!({
            "layerRef": "layer-001",
            "renovationStatus": "existing",
            "references": { "baseStorey": "storey-ground" },
            "parameters": {
                "height": 3.0,
                "referenceSide": "center",
                "baseOffset": 0.0,
                "thickness": 0.3,
                "cutContourPen": 1,
                "cutContourLineTypeRef": "line-type-001",
                "sideSurfaces": { "bottom": "surface-002" }
            }
        })
    );
    assert_eq!(
        notice,
        Some(format!(
            "{}; die Wand hat kein oberes Geschoss. {}; die Wand hat keinen Baustoff. \
             {}; die Wand liegt auf „Wand“. {}; die Kontur der Wand hat „Durchgezogen“. \
             {}; die Seite zeigt die Oberfläche des Baustoffs.",
            missing("Das Geschoss", "storey-099"),
            missing("Den Baustoff", "material-099"),
            missing("Den Layer", "layer-099"),
            missing("Den Linientyp", "line-type-099"),
            missing("Die Oberfläche", "surface-099"),
        ))
    );
}

#[test]
fn a_new_slab_takes_the_presets_and_says_which_reference_fell_back() {
    let mut presets = missing_references();
    presets.extend([number("thickness", 0.3), text("function", "baseSlab")]);

    let (slab, notice) = component_from_presets("slab", &presets);

    assert_eq!(
        slab,
        json!({
            "layerRef": "layer-001",
            "renovationStatus": "existing",
            "references": { "baseStorey": "storey-ground" },
            "parameters": {
                "referenceSide": "top",
                "baseOffset": 0.0,
                "function": "baseSlab",
                "thickness": 0.3,
                "cutContourPen": 1,
                "cutContourLineTypeRef": "line-type-001",
                "sideSurfaces": { "bottom": "surface-002" }
            }
        })
    );
    assert_eq!(
        notice,
        Some(format!(
            "{}; die Decke hat keinen Baustoff. {}; die Decke liegt auf „Wand“. \
             {}; die Kontur der Decke hat „Durchgezogen“. \
             {}; die Seite zeigt die Oberfläche des Baustoffs.",
            missing("Den Baustoff", "material-099"),
            missing("Den Layer", "layer-099"),
            missing("Den Linientyp", "line-type-099"),
            missing("Die Oberfläche", "surface-099"),
        ))
    );
}

/// An Assembly the project lacks gives the standard thickness of the kind; one that is not for
/// the kind the thickness of the presets to a wall, the standard one to a slab.
#[test]
fn an_assembly_of_the_presets_that_cannot_be_used_leaves_a_thickness_without_material() {
    for (tool, assembly, thickness, expected) in [
        (
            "wall",
            "assembly-099",
            0.24,
            "Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Wand hat die Dicke 0,24 m ohne Baustoff.",
        ),
        (
            "wall",
            "assembly-002",
            0.3,
            "Der Aufbau „assembly-002“ der Voreinstellung ist nicht für Wände; \
             die Wand hat die Dicke 0,30 m ohne Baustoff.",
        ),
        (
            "slab",
            "assembly-099",
            0.25,
            "Den Aufbau „assembly-099“ der Voreinstellung gibt es im Projekt nicht; \
             die Decke hat die Dicke 0,25 m ohne Baustoff.",
        ),
        (
            "slab",
            "assembly-002",
            0.25,
            "Der Aufbau „assembly-002“ der Voreinstellung ist nicht für Decken; \
             die Decke hat die Dicke 0,25 m ohne Baustoff.",
        ),
    ] {
        let (component, notice) = component_from_presets(
            tool,
            &[
                text("structure", "assembly"),
                text("assemblyRef", assembly),
                number("thickness", 0.3),
            ],
        );

        let parameters = &component["parameters"];
        assert_eq!(parameters["thickness"], json!(thickness), "{tool}");
        assert_eq!(parameters.get("assemblyRef"), None, "{tool}");
        assert_eq!(parameters.get("materialRef"), None, "{tool}");
        assert_eq!(notice.as_deref(), Some(expected));
    }
}

/// Layer and type fall back as the page of the tool says (fenster-tuer.md, Voreinstellung); the
/// Building Material of a part falls back to none, since it must exist (#638).
#[test]
fn a_new_window_and_a_new_door_take_the_presets_and_replace_material_layer_and_type() {
    for (tool, part, type_id, name, without) in [
        (
            "window",
            "frame",
            "window-type-099",
            "das Fenster",
            "das Fenster hat keinen „Baustoff Rahmen“.",
        ),
        (
            "door",
            "leaf",
            "door-type-099",
            "die Tür",
            "die Tür hat keinen „Baustoff Türblatt“.",
        ),
    ] {
        let (opening, notice) = component_from_presets(
            tool,
            &[
                number("width", 1.1),
                text(&format!("{part}.materialRef"), "material-099"),
                text("layerRef", "layer-099"),
                text("typeRef", type_id),
                text("renovationStatus", "demolish"),
            ],
        );

        assert_eq!(opening["layerRef"], "layer-001");
        assert_eq!(opening["renovationStatus"], "demolish");
        assert_eq!(opening["references"], json!({ "hostRef": "wall-001" }));
        let parameters = &opening["parameters"];
        assert_eq!(parameters["opening"]["width"], json!(1.1));
        assert_eq!(parameters[part].get("materialRef"), None);
        let material = format!("{}; {without}", missing("Den Baustoff", "material-099"));
        let layer = format!(
            "{}; {name} liegt auf „Wand“.",
            missing("Den Layer", "layer-099")
        );
        let of_type = format!(
            "{}; {name} trägt seine Werte selbst.",
            missing("Den Typ", type_id)
        );
        assert_eq!(notice, Some(format!("{material} {layer} {of_type}")));
    }
}

/// The Building Material of a part falls to none with a notice that names the part (#604), a
/// part the stair does not have keeps the standard one without a notice; the Top Storey is the one of the tool.
#[test]
fn a_new_stair_takes_the_presets_and_says_which_reference_fell_back() {
    let (stair, notice) = component_from_presets(
        "stair",
        &[
            number("width", 1.2),
            text("tread.materialRef", "material-099"),
            text("handrail.materialRef", "material-098"),
            text("topStorey", "storey-099"),
            text("layerRef", "layer-099"),
            text("cutContourLineTypeRef", "line-type-099"),
            text("renovationStatus", "existing"),
        ],
    );

    assert_eq!(stair["layerRef"], "layer-001");
    assert_eq!(stair["renovationStatus"], "existing");
    assert_eq!(
        stair["references"],
        json!({ "baseStorey": "storey-ground", "topStorey": "storey-001" })
    );
    let parameters = &stair["parameters"];
    assert_eq!(parameters["width"], json!(1.2));
    assert_eq!(parameters["tread"].get("materialRef"), None);
    // The handrail is off, so the preset has no say and it keeps the standard one, like the waist.
    let standard = &parameters["waist"]["materialRef"];
    assert!(standard.is_string(), "{stair}");
    assert_eq!(&parameters["handrail"]["materialRef"], standard);
    assert_eq!(
        notice,
        Some(format!(
            "{}; die Treppe hat keinen „Baustoff Stufe“. {}; die Treppe liegt auf „Wand“. \
             {}; die Kontur der Treppe hat „Durchgezogen“.",
            missing("Den Baustoff", "material-099"),
            missing("Den Layer", "layer-099"),
            missing("Den Linientyp", "line-type-099"),
        ))
    );
}

#[test]
fn a_window_and_a_door_with_a_type_of_the_project_take_its_values_without_a_notice() {
    for (tool, part, type_id) in [
        ("window", "frame", "window-type-001"),
        ("door", "leaf", "door-type-001"),
    ] {
        let (opening, notice) = component_from_presets(tool, &[text("typeRef", type_id)]);

        assert_eq!(opening["references"]["typeRef"], type_id);
        assert_eq!(opening["parameters"].get(part), None, "{opening}");
        assert_eq!(notice, None);
    }
}
