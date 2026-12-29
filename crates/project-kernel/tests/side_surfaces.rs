//! Oberfläche pro Seite der Wand (#187): `parameters.sideSurfaces` gives a side of a wall
//! (`left`, `right`, `start`, `end`, `top`, `bottom`) a Surface of its own instead of the
//! Surfaces of its layers' Building Materials. The parameter list, the record with one line
//! per side, validation, the count of usages, „Spiegeln“ and the typed wall parameters, at
//! Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, NewWall, ObjectTransform,
    ParameterCondition, ParameterGroup, ParameterKind, ParameterSetting, ParameterValue,
    ProjectChange, Transformation, ValidationSeverity, WallParameters, apply_change,
    cad_attribute_usages, derive_wall_parameters, load_project, object_parameters, parameter_list,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL_001: &str = "objects/wall-001/object.json";

/// The Surfaces of `valid-thickness-rules` (`surface-concrete`, `surface-plaster`) and
/// `surface-wood`, which no Building Material uses.
const SURFACES: &str = r##"{
  "recordSchemaVersion": 1,
  "entries": [
    { "id": "surface-concrete", "name": "Beton", "color": "#a6a6a6", "texture": null, "textureSize": [1.0, 1.0], "roughness": 0.9, "metalness": 0.0, "transparency": 0.0 },
    { "id": "surface-plaster", "name": "Putz", "color": "#f5f5f0", "texture": null, "textureSize": [1.0, 1.0], "roughness": 0.8, "metalness": 0.0, "transparency": 0.0 },
    { "id": "surface-wood", "name": "Holz", "color": "#a0703c", "texture": "builtin:holz", "textureSize": [1.0, 1.0], "roughness": 0.7, "metalness": 0.0, "transparency": 0.0 }
  ]
}
"##;

/// `wall-001` from (0, 0) to (4, 0) with the Assembly `assembly-exterior-wall` (plaster,
/// concrete, plaster) and the parameters `extra`, as the kernel writes a record.
fn wall_record(extra: Value) -> String {
    let mut parameters = json!({ "height": 2.8, "assemblyRef": "assembly-exterior-wall" });
    for (key, value) in extra.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    let mut text = serde_json::to_string_pretty(&json!({
        "id": "wall-001",
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
        },
        "parameters": parameters
    }))
    .unwrap();
    text.push('\n');
    text
}

/// The empty project with the CAD Attributes of `valid-thickness-rules`, the Surfaces of
/// [`SURFACES`] and `wall-001` with the parameters `extra` (see [`wall_record`]).
fn project_with_wall(extra: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for (path, text) in [
        (
            "cad/assemblies.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/assemblies.json"),
        ),
        (
            "cad/building-materials.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/building-materials.json"),
        ),
        (
            "cad/hatch-patterns.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/hatch-patterns.json"),
        ),
        (
            "cad/pen-sets.json",
            include_str!("../../../fixtures/valid-thickness-rules/cad/pen-sets.json"),
        ),
        ("cad/surfaces.json", SURFACES),
    ] {
        fixture.write(path, text);
    }
    fixture.write(WALL_001, wall_record(extra));
    fixture
}

fn read(fixture: &ProjectFixture, path: &str) -> String {
    std::fs::read_to_string(fixture.path().join(path)).unwrap()
}

/// „Einstellungen ändern“ of `wall-001`: the side `side` gets the Surface `surface`, or
/// none.
fn set_side(side: &str, surface: Option<&str>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["wall-001".to_string()],
        settings: vec![ParameterSetting {
            key: format!("sideSurfaces.{side}"),
            value: surface.map(|surface| ParameterValue::Text(surface.to_string())),
        }],
    }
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

/// The lines that differ between `before` and `after`, which have as many lines.
#[track_caller]
fn changed_lines<'a>(before: &'a str, after: &'a str) -> Vec<(&'a str, &'a str)> {
    assert_eq!(before.lines().count(), after.lines().count());
    before
        .lines()
        .zip(after.lines())
        .filter(|(before, after)| before != after)
        .collect()
}

/// The Validation Errors of the project, by message.
fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn the_wall(fixture: &ProjectFixture) -> WallParameters {
    let walls = derive_wall_parameters(&load_project(fixture.path()).unwrap());
    let [wall] = walls.as_slice() else {
        panic!("the project should have one wall with typed parameters: {walls:?}");
    };
    wall.clone()
}

#[test]
fn the_wall_has_a_group_surfaces_with_all_sides_a_switch_and_one_optional_surface_per_side() {
    let list = parameter_list("wall").unwrap();

    let surfaces: Vec<(&str, &str)> = list
        .iter()
        .filter(|parameter| parameter.group == ParameterGroup::Surfaces)
        .map(|parameter| (parameter.key.as_str(), parameter.label.as_str()))
        .collect();
    assert_eq!(
        surfaces,
        [
            ("surface", "Alle Seiten"),
            ("separateSides", "Seiten einzeln"),
            ("sideSurfaces.left", "Links"),
            ("sideSurfaces.right", "Rechts"),
            ("sideSurfaces.start", "Anfang"),
            ("sideSurfaces.end", "Ende"),
            ("sideSurfaces.top", "Oben"),
            ("sideSurfaces.bottom", "Unten"),
        ],
        "the group comes last: all sides, the switch (#196), a field per side"
    );
    assert_eq!(
        list.iter()
            .rev()
            .find(|parameter| !matches!(parameter.key.as_str(), "description" | "renovationStatus"))
            .map(|parameter| parameter.key.as_str()),
        Some("sideSurfaces.bottom")
    );
    let separate = |negated| {
        Some(ParameterCondition {
            key: "separateSides".to_string(),
            values: vec![Some(ParameterValue::Switch(true))],
            negated,
        })
    };
    for parameter in list
        .iter()
        .filter(|parameter| parameter.group == ParameterGroup::Surfaces)
    {
        if parameter.key == "separateSides" {
            assert_eq!(parameter.kind, ParameterKind::Switch);
            assert!(!parameter.optional);
            assert_eq!(parameter.condition, None);
            continue;
        }
        assert_eq!(
            parameter.kind,
            ParameterKind::CadAttribute(CadAttributeKind::Surface)
        );
        assert!(parameter.optional, "empty is the Surface of the material");
        let expected = if parameter.key == "surface" {
            separate(true)
        } else {
            separate(false)
        };
        assert_eq!(parameter.condition, expected, "{}", parameter.key);
    }
}

#[test]
fn an_override_outside_changes_only_the_line_of_its_side_in_the_component_file() {
    let fixture = project_with_wall(json!({}));
    let original = read(&fixture, WALL_001);

    accept(&fixture, &set_side("left", Some("surface-wood")));

    let first = read(&fixture, WALL_001);
    assert_eq!(
        first,
        original.replace(
            "    \"assemblyRef\": \"assembly-exterior-wall\"\n",
            "    \"assemblyRef\": \"assembly-exterior-wall\",\n    \"sideSurfaces\": {\n      \"left\": \"surface-wood\"\n    }\n",
        ),
        "the first override brings the object of the sides with one line for its side"
    );
    let values = object_parameters(&load_project(fixture.path()).unwrap(), "wall-001").unwrap();
    let side = |key: &str| {
        values
            .iter()
            .find(|setting| setting.key == key)
            .and_then(|setting| setting.value.clone())
    };
    assert_eq!(
        side("sideSurfaces.left"),
        Some(ParameterValue::Text("surface-wood".to_string()))
    );
    assert_eq!(
        side("sideSurfaces.right"),
        None,
        "from the Building Material"
    );

    accept(&fixture, &set_side("left", Some("surface-concrete")));

    assert_eq!(
        changed_lines(&first, &read(&fixture, WALL_001)),
        [(
            "      \"left\": \"surface-wood\"",
            "      \"left\": \"surface-concrete\""
        )],
        "Git shows exactly the side that changed"
    );

    accept(&fixture, &set_side("left", None));

    assert_eq!(
        read(&fixture, WALL_001),
        original,
        "without overrides the record is as before"
    );
}

#[test]
fn the_sides_stand_in_their_order_whichever_is_set_first() {
    let fixture = project_with_wall(json!({}));

    accept(&fixture, &set_side("top", Some("surface-wood")));
    accept(&fixture, &set_side("right", Some("surface-plaster")));
    accept(&fixture, &set_side("left", Some("surface-concrete")));

    let record: Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    let sides: Vec<&str> = record["parameters"]["sideSurfaces"]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(sides, ["left", "right", "top"]);
}

#[test]
fn an_unknown_side_or_a_reference_to_anything_but_a_surface_is_a_validation_error() {
    let fixture = project_with_wall(json!({
        "sideSurfaces": {
            "left": "surface-wood",
            "front": "surface-wood",
            "right": "material-concrete",
            "start": "surface-missing",
            "top": 7
        }
    }));

    assert_eq!(
        errors(&fixture),
        [
            "wall wall-001 parameters.sideSurfaces.front is no side of a wall: left, right, start, end, top or bottom",
            "wall wall-001 parameters.sideSurfaces.right references missing Surface material-concrete",
            "wall wall-001 parameters.sideSurfaces.start references missing Surface surface-missing",
            "wall wall-001 parameters.sideSurfaces.top must be the ID of a Surface",
        ]
    );

    fixture.write(
        WALL_001,
        wall_record(json!({ "sideSurfaces": "surface-wood" })),
    );
    assert_eq!(
        errors(&fixture),
        ["wall wall-001 parameters.sideSurfaces must be an object with a Surface per side"]
    );

    fixture.write(
        WALL_001,
        wall_record(
            json!({ "sideSurfaces": { "left": "surface-wood", "bottom": "surface-plaster" } }),
        ),
    );
    assert_eq!(errors(&fixture), Vec::<String>::new());
}

#[test]
fn a_surface_used_only_by_a_side_counts_as_used_and_cannot_be_deleted() {
    let fixture = project_with_wall(json!({
        "sideSurfaces": { "left": "surface-wood", "right": "surface-wood", "top": "surface-concrete" }
    }));
    let snapshot = load_project(fixture.path()).unwrap();

    let usages = cad_attribute_usages(&snapshot);

    assert_eq!(usages.get("surface-wood"), Some(&1), "once per component");
    assert_eq!(
        usages.get("surface-concrete"),
        Some(&2),
        "the wall and the Building Material concrete"
    );

    let before = read(&fixture, "cad/surfaces.json");
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete {
            id: "surface-wood".to_string(),
        }]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    let messages: Vec<&str> = outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message())
        .collect();
    assert!(
        messages.contains(
            &"wall wall-001 parameters.sideSurfaces.left references missing Surface surface-wood"
        ),
        "{messages:?}"
    );
    assert_eq!(read(&fixture, "cad/surfaces.json"), before);
}

#[test]
fn mirroring_swaps_start_and_end_and_left_and_right_stay_with_their_layers() {
    let fixture = project_with_wall(json!({
        "sideSurfaces": { "left": "surface-wood", "start": "surface-concrete", "top": "surface-plaster" }
    }));

    accept(
        &fixture,
        &ProjectChange::TransformObjects(ObjectTransform {
            entity_ids: vec!["wall-001".to_string()],
            transformation: Transformation::Mirror {
                axis: [[0.0, 0.0], [1.0, 0.0]],
            },
            copies: 0,
        }),
    );

    // The axis now runs from (4, 0) to (0, 0): its start is where its end was. The layers
    // keep their order, so the first one, on the left, keeps its override.
    let record: Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    assert_eq!(
        record["placement"]["axis"],
        json!([[4.0, 0.0, 0.0], [0.0, 0.0, 0.0]])
    );
    let sides: Vec<(&str, &str)> = record["parameters"]["sideSurfaces"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(side, surface)| (side.as_str(), surface.as_str().unwrap()))
        .collect();
    assert_eq!(
        sides,
        [
            ("left", "surface-wood"),
            ("end", "surface-concrete"),
            ("top", "surface-plaster"),
        ]
    );
}

#[test]
fn the_typed_wall_parameters_carry_the_surface_of_each_side() {
    let fixture = project_with_wall(json!({
        "sideSurfaces": { "left": "surface-wood", "end": "surface-concrete" }
    }));

    let wall = the_wall(&fixture);

    let sides = [
        "left",
        "right",
        "start",
        "end",
        "top",
        "bottom",
        "boundary-1",
    ]
    .map(|side| (side, wall.side_surface(side)));
    assert_eq!(
        sides,
        [
            ("left", Some("surface-wood")),
            ("right", None),
            ("start", None),
            ("end", Some("surface-concrete")),
            ("top", None),
            ("bottom", None),
            ("boundary-1", None),
        ],
        "a side without override and an inner face take the Surface of their layer"
    );
    assert_eq!(
        wall.layers()
            .iter()
            .map(|layer| layer.surface())
            .collect::<Vec<_>>(),
        [
            Some("surface-plaster"),
            Some("surface-concrete"),
            Some("surface-plaster")
        ],
        "the layers keep the Surfaces of their Building Materials"
    );

    fixture.write(
        WALL_001,
        wall_record(json!({ "sideSurfaces": { "left": "surface-missing" } })),
    );
    assert_eq!(
        the_wall(&fixture).side_surface("left"),
        None,
        "a Surface that does not exist overrides nothing"
    );
}

#[test]
fn the_cache_key_changes_with_an_override_and_with_the_surface_it_names() {
    let fixture = project_with_wall(json!({}));
    let original = the_wall(&fixture).metadata().cache_key().to_string();

    accept(&fixture, &set_side("left", Some("surface-wood")));
    let overridden = the_wall(&fixture).metadata().cache_key().to_string();

    fixture.write(
        "cad/surfaces.json",
        SURFACES.replace("\"surface-wood\"", "\"surface-oak\""),
    );
    let surface_gone = the_wall(&fixture).metadata().cache_key().to_string();

    assert_ne!(overridden, original);
    assert_ne!(
        surface_gone, overridden,
        "without its Surface the side shows the material again"
    );
}

/// „Einstellungen ändern“ of `wall-001` with `settings`, each a key and a Surface, a switch
/// (`"true"`/`"false"`) or none.
fn settings(settings: &[(&str, Option<&str>)]) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["wall-001".to_string()],
        settings: settings
            .iter()
            .map(|(key, value)| ParameterSetting {
                key: key.to_string(),
                value: value.map(|value| match value {
                    "true" => ParameterValue::Switch(true),
                    "false" => ParameterValue::Switch(false),
                    surface => ParameterValue::Text(surface.to_string()),
                }),
            })
            .collect(),
    }
}

/// The value of the parameter `key` of `wall-001`.
fn value_of(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    object_parameters(&load_project(fixture.path()).unwrap(), "wall-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .and_then(|setting| setting.value)
}

/// The sides of a wall and a face inside it.
const FACES: [&str; 7] = [
    "left",
    "right",
    "start",
    "end",
    "top",
    "bottom",
    "boundary-1",
];

#[test]
fn a_surface_for_all_sides_is_one_line_and_a_side_goes_before_it() {
    let fixture = project_with_wall(json!({}));
    let original = read(&fixture, WALL_001);
    assert_eq!(
        value_of(&fixture, "separateSides"),
        Some(ParameterValue::Switch(false)),
        "a wall without overrides has all sides alike"
    );

    accept(&fixture, &settings(&[("surface", Some("surface-wood"))]));

    assert_eq!(
        read(&fixture, WALL_001),
        original.replace(
            "    \"assemblyRef\": \"assembly-exterior-wall\"\n",
            "    \"assemblyRef\": \"assembly-exterior-wall\",\n    \"surface\": \"surface-wood\"\n",
        )
    );
    assert_eq!(
        value_of(&fixture, "surface"),
        Some(ParameterValue::Text("surface-wood".to_string()))
    );
    let wall = the_wall(&fixture);
    assert_eq!(
        FACES.map(|face| wall.side_surface(face)),
        [
            Some("surface-wood"),
            Some("surface-wood"),
            Some("surface-wood"),
            Some("surface-wood"),
            Some("surface-wood"),
            Some("surface-wood"),
            None,
        ],
        "every side shows it, a face inside the wall its Building Material"
    );

    // Written by hand: a side goes before all sides, all sides before the material.
    fixture.write(
        WALL_001,
        wall_record(json!({
            "surface": "surface-wood",
            "sideSurfaces": { "top": "surface-concrete" }
        })),
    );
    let wall = the_wall(&fixture);
    assert_eq!(wall.side_surface("top"), Some("surface-concrete"));
    assert_eq!(wall.side_surface("left"), Some("surface-wood"));
    assert_eq!(wall.side_surface("boundary-1"), None);
}

#[test]
fn switching_to_separate_sides_drops_all_sides_and_back_drops_the_sides() {
    let fixture = project_with_wall(json!({ "surface": "surface-wood" }));
    let original = read(&fixture, WALL_001);

    // The dialog fills the sides with the common value; one is set apart.
    accept(
        &fixture,
        &settings(&[
            ("separateSides", Some("true")),
            ("sideSurfaces.left", Some("surface-concrete")),
            ("sideSurfaces.right", Some("surface-wood")),
        ]),
    );

    let record: Value = serde_json::from_str(&read(&fixture, WALL_001)).unwrap();
    assert_eq!(record["parameters"].get("surface"), None);
    assert_eq!(
        record["parameters"]["sideSurfaces"],
        json!({ "left": "surface-concrete", "right": "surface-wood" })
    );
    assert_eq!(
        value_of(&fixture, "separateSides"),
        Some(ParameterValue::Switch(true))
    );
    assert_eq!(
        the_wall(&fixture).side_surface("top"),
        None,
        "a side left empty shows its Building Material"
    );

    accept(
        &fixture,
        &settings(&[
            ("surface", Some("surface-wood")),
            ("separateSides", Some("false")),
        ]),
    );

    assert_eq!(
        read(&fixture, WALL_001),
        original,
        "back to all sides, the sides are gone"
    );
}

#[test]
fn an_override_outside_with_separate_sides_is_still_one_line_of_its_side() {
    let fixture = project_with_wall(json!({}));
    let original = read(&fixture, WALL_001);

    accept(
        &fixture,
        &settings(&[
            ("separateSides", Some("true")),
            ("sideSurfaces.left", Some("surface-wood")),
        ]),
    );

    assert_eq!(
        read(&fixture, WALL_001),
        original.replace(
            "    \"assemblyRef\": \"assembly-exterior-wall\"\n",
            "    \"assemblyRef\": \"assembly-exterior-wall\",\n    \"sideSurfaces\": {\n      \"left\": \"surface-wood\"\n    }\n",
        ),
        "the demo of M3.4 (#190)"
    );

    accept(
        &fixture,
        &settings(&[("sideSurfaces.top", Some("surface-concrete"))]),
    );
    // Emptying every side at once leaves the wall with its Building Materials.
    accept(
        &fixture,
        &settings(&[("sideSurfaces.left", None), ("sideSurfaces.top", None)]),
    );
    assert_eq!(read(&fixture, WALL_001), original);
}

#[test]
fn all_sides_are_validated_and_counted_like_a_side() {
    let fixture = project_with_wall(json!({ "surface": "material-concrete" }));
    assert_eq!(
        errors(&fixture),
        ["wall wall-001 parameters.surface references missing Surface material-concrete"]
    );
    fixture.write(WALL_001, wall_record(json!({ "surface": 7 })));
    assert_eq!(
        errors(&fixture),
        ["wall wall-001 parameters.surface must be the ID of a Surface"]
    );

    fixture.write(
        WALL_001,
        wall_record(json!({
            "surface": "surface-wood",
            "sideSurfaces": { "left": "surface-wood" }
        })),
    );
    assert_eq!(errors(&fixture), Vec::<String>::new());
    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());
    assert_eq!(usages.get("surface-wood"), Some(&1), "once per component");
    fixture.write(WALL_001, wall_record(json!({ "surface": "surface-wood" })));
    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());
    assert_eq!(usages.get("surface-wood"), Some(&1), "all sides alone");
}

#[test]
fn the_cache_key_changes_with_all_sides_and_with_the_surface_it_names() {
    let fixture = project_with_wall(json!({}));
    let original = the_wall(&fixture).metadata().cache_key().to_string();

    accept(&fixture, &settings(&[("surface", Some("surface-wood"))]));
    let overridden = the_wall(&fixture).metadata().cache_key().to_string();

    fixture.write(
        "cad/surfaces.json",
        SURFACES.replace("\"Holz\"", "\"Eiche\""),
    );
    let renamed = the_wall(&fixture).metadata().cache_key().to_string();

    assert_ne!(overridden, original);
    assert_ne!(
        renamed, overridden,
        "the entry of the Surface is part of it"
    );
}

/// „Seiten einzeln“ of the Werkzeug-Voreinstellungen without a Surface for any side, as they
/// send it, also after the only one fell back because the project lacks it: the wall shows its
/// Building Materials (#478).
#[test]
fn a_new_wall_with_separate_sides_that_are_all_empty_is_accepted_without_surfaces() {
    let fixture = project_with_wall(json!({}));
    let setting = |key: &str, value: Option<ParameterValue>| ParameterSetting {
        key: key.to_string(),
        value,
    };
    let parameters = vec![
        ParameterSetting::number("height", 2.8),
        ParameterSetting::number("thickness", 0.24),
        setting("separateSides", Some(ParameterValue::Switch(true))),
        setting("sideSurfaces.left", None),
        setting("sideSurfaces.right", None),
    ];

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 5.0],
            end: [4.0, 5.0],
            parameters,
            connections: Default::default(),
        }),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let record: Value =
        serde_json::from_str(&read(&fixture, "objects/wall-002/object.json")).unwrap();
    assert_eq!(record["parameters"].get("sideSurfaces"), None);
}
