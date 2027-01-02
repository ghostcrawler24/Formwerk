//! The module of each Component Kind (Bauteilart) at their common interface (#261): its
//! parameter list, reading and writing values, its check, bounding box and quantities. The
//! registry finds the module of a kind; validation, the Derived Outputs and the parameter
//! list go through it.

use std::collections::BTreeMap;

use project_kernel::{
    BoundingBox, ComponentKind, ComponentModule, ComponentRole, CriteriaValues, DerivedModel,
    ParameterSetting, ParameterValue, ProjectRecord, ProjectSnapshot, component_module,
    load_project, opening_details,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json");
const WINDOW: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json");
const DOOR: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json");

/// The project of the wall `wall-001`, 4 m long, 2.80 m high and 0.24 m thick about its
/// axis, with the window `window-001` and the door `door-001` in it, each record as given.
fn project(wall: &str, window: &str, door: &str) -> (ProjectFixture, ProjectSnapshot) {
    let fixture = ProjectFixture::empty_project();
    fixture.write("objects/wall-001/object.json", wall);
    fixture.write("objects/wall-001/window-001.json", window);
    fixture.write("objects/wall-001/door-001.json", door);
    let snapshot = load_project(fixture.path()).expect("fixture should load");
    (fixture, snapshot)
}

fn record<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> (&'s ProjectRecord, &'s Value) {
    let object = snapshot
        .objects()
        .iter()
        .find(|object| object.id() == id)
        .expect("the object is in the project");
    let record = snapshot
        .record(object.record_path())
        .expect("the object has a record");
    (record, record.json().expect("the record is JSON"))
}

fn module(kind: ComponentKind) -> &'static dyn ComponentModule {
    component_module(&kind).expect("a known kind has a module")
}

/// The messages of the validation of the entity `id`, without the hint „schmale Tür“ (#347):
/// the door of the fixture is 0.9 m wide, which is narrow, and is no subject of these tests.
fn messages(module: &dyn ComponentModule, snapshot: &ProjectSnapshot, id: &str) -> Vec<String> {
    let (record, json) = record(snapshot, id);
    module
        .validate(snapshot, record, json)
        .iter()
        .filter(|diagnostic| diagnostic.code() != Some("narrowDoor"))
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

/// `bounding_box` as `[min, max]`, each coordinate rounded to 1e-9 m.
fn corners(bounding_box: &BoundingBox) -> [[f64; 3]; 2] {
    let round = |point: &[f64; 3]| point.map(|value| (value * 1e9).round() / 1e9 + 0.0);
    [round(bounding_box.min()), round(bounding_box.max())]
}

fn quantities(entries: &[(&str, f64)]) -> BTreeMap<String, f64> {
    entries
        .iter()
        .map(|(name, value)| (name.to_string(), *value))
        .collect()
}

#[test]
fn the_registry_has_a_module_for_every_known_kind_and_none_for_an_unknown_one() {
    for kind in [
        ComponentKind::Wall,
        ComponentKind::Slab,
        ComponentKind::Window,
        ComponentKind::Door,
        ComponentKind::Freeform,
        ComponentKind::GenericObject,
        ComponentKind::Part,
    ] {
        assert_eq!(module(kind.clone()).kind(), kind);
    }
    assert!(component_module(&ComponentKind::Other("chair".to_string())).is_none());
}

#[test]
fn the_wall_lists_its_parameters_and_reads_their_values_from_its_record() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let wall = module(ComponentKind::Wall);
    let (_, json) = record(&snapshot, "wall-001");

    let keys = wall
        .parameter_list()
        .expect("the wall has a parameter list")
        .into_iter()
        .map(|parameter| parameter.key)
        .collect::<Vec<_>>();
    assert_eq!(
        keys[..3],
        ["height", "referenceSide", "referenceLayerBoundary"]
    );
    assert!(keys.contains(&"thickness".to_string()));

    assert_eq!(
        wall.read(&snapshot, json, "thickness"),
        Some(ParameterValue::Number(0.24))
    );
    // Without a field, the Reference Side is the centre and the wall stands upright.
    assert_eq!(
        wall.read(&snapshot, json, "referenceSide"),
        Some(ParameterValue::Text("center".to_string()))
    );
    assert_eq!(
        wall.read(&snapshot, json, "inclination"),
        Some(ParameterValue::Number(0.0))
    );
    assert_eq!(wall.read(&snapshot, json, "materialRef"), None);
}

#[test]
fn writing_a_value_of_the_wall_changes_its_record_only() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let wall = module(ComponentKind::Wall);

    let records = wall
        .write(
            &snapshot,
            &["wall-001".to_string()],
            &[ParameterSetting::number("thickness", 0.3)],
        )
        .expect("the thickness fits the wall");

    assert_eq!(records.len(), 1);
    assert_eq!(
        records[0].path().to_string_lossy().replace('\\', "/"),
        "objects/wall-001/object.json"
    );
    let after: Value =
        serde_json::from_str(records[0].after().expect("the wall stays")).expect("JSON");
    assert_eq!(after["parameters"]["thickness"], 0.3);
    assert_eq!(after["parameters"]["height"], 2.8);
}

#[test]
fn the_wall_checks_its_own_fields() {
    let without_height = WALL.replace("\"height\": 2.8,", "");
    let (_fixture, snapshot) = project(&without_height, WINDOW, DOOR);

    assert_eq!(
        messages(module(ComponentKind::Wall), &snapshot, "wall-001"),
        ["wall wall-001 must declare parameters.height"]
    );
}

#[test]
fn the_wall_has_its_bounding_box_and_quantities() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let wall = module(ComponentKind::Wall);
    let (_, json) = record(&snapshot, "wall-001");

    let bounding_box = wall.bounding_box(&snapshot, json).expect("a readable wall");
    assert_eq!(
        corners(&bounding_box),
        [[0.0, -0.12, 0.0], [4.0, 0.12, 2.8]]
    );
    assert_eq!(
        wall.quantities(&snapshot, json, &DerivedModel::of(&snapshot)),
        quantities(&[
            ("grossSideArea", 11.2),
            ("height", 2.8),
            ("length", 4.0),
            ("thickness", 0.24),
            ("volume", 2.688),
        ])
    );
}

#[test]
fn a_window_has_a_parameter_list_and_checks_that_it_touches_its_wall() {
    let window = module(ComponentKind::Window);
    // Since #331 the window has fields of its own, beginning with its rough opening.
    let keys: Vec<String> = window
        .parameter_list()
        .expect("the window has a parameter list")
        .into_iter()
        .map(|parameter| parameter.key)
        .collect();
    assert_eq!(keys[..2], ["width", "height"]);

    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    assert!(messages(window, &snapshot, "window-001").is_empty());

    // Reaching beyond the height or the length of the wall is allowed (ADR 0018).
    let too_high = WINDOW.replace("\"sillHeight\": 0.9", "\"sillHeight\": 2.0");
    let beyond_the_end = WINDOW.replace(
        "\"centerDistanceAlongHost\": 2.0",
        "\"centerDistanceAlongHost\": 3.8",
    );
    for record in [too_high, beyond_the_end] {
        let (_fixture, snapshot) = project(WALL, &record, DOOR);
        assert!(messages(window, &snapshot, "window-001").is_empty());
    }

    // Wholly above or beyond it, it no longer touches the wall.
    let above = WINDOW.replace("\"sillHeight\": 0.9", "\"sillHeight\": 3.0");
    let past_the_end = WINDOW.replace(
        "\"centerDistanceAlongHost\": 2.0",
        "\"centerDistanceAlongHost\": 5.0",
    );
    for record in [above, past_the_end] {
        let (_fixture, snapshot) = project(WALL, &record, DOOR);
        assert_eq!(
            messages(window, &snapshot, "window-001"),
            ["window opening window-001 does not touch its host wall wall-001"]
        );
    }
}

#[test]
fn a_window_has_its_bounding_box_in_the_wall_and_its_quantities() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let window = module(ComponentKind::Window);
    let (_, json) = record(&snapshot, "window-001");

    let bounding_box = window
        .bounding_box(&snapshot, json)
        .expect("a window in a readable wall");
    assert_eq!(
        corners(&bounding_box),
        [[1.5, -0.12, 0.9], [2.5, 0.12, 2.1]]
    );
    assert_eq!(
        window.quantities(&snapshot, json, &DerivedModel::of(&snapshot)),
        quantities(&[
            ("frameHeight", 1.18),
            ("frameShare", 0.272),
            ("frameWidth", 0.98),
            ("glassArea", 0.8736),
            ("height", 1.2),
            ("hostCount", 1.0),
            ("openingArea", 1.2),
            ("revealAreaExterior", 0.528),
            ("revealAreaInterior", 0.528),
            ("roughArea", 1.2),
            ("roughHeight", 1.2),
            ("roughWidth", 1.0),
            ("width", 1.0),
        ])
    );
}

#[test]
fn a_door_stands_on_its_threshold_height_not_on_a_sill() {
    let door = module(ComponentKind::Door);
    // Since #335 the door has fields of its own, beginning with its rough opening.
    let keys: Vec<String> = door
        .parameter_list()
        .expect("the door has a parameter list")
        .into_iter()
        .map(|parameter| parameter.key)
        .collect();
    assert_eq!(keys[..2], ["width", "height"]);

    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    assert!(messages(door, &snapshot, "door-001").is_empty());

    let on_a_sill = DOOR.replace("\"thresholdHeight\"", "\"sillHeight\"");
    let (_fixture, snapshot) = project(WALL, WINDOW, &on_a_sill);
    assert_eq!(
        messages(door, &snapshot, "door-001"),
        ["door opening door-001 must declare parameters.thresholdHeight"]
    );
}

#[test]
fn a_door_has_its_bounding_box_in_the_wall_and_its_quantities() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let door = module(ComponentKind::Door);
    let (_, json) = record(&snapshot, "door-001");

    let bounding_box = door
        .bounding_box(&snapshot, json)
        .expect("a door in a readable wall");
    assert_eq!(
        corners(&bounding_box),
        [[0.25, -0.12, 0.0], [1.15, 0.12, 2.1]]
    );
    assert_eq!(
        door.quantities(&snapshot, json, &DerivedModel::of(&snapshot)),
        quantities(&[
            ("clearHeight", 2.04),
            ("clearWidth", 0.78),
            ("frameHeight", 2.08),
            ("frameShare", 1.0),
            ("frameWidth", 0.88),
            ("glassArea", 0.0),
            ("height", 2.1),
            ("hostCount", 1.0),
            ("openingArea", 1.89),
            ("revealAreaExterior", 0.612),
            ("revealAreaInterior", 0.612),
            ("roughArea", 1.89),
            ("roughHeight", 2.1),
            ("roughWidth", 0.9),
            ("width", 0.9),
        ])
    );
}

#[test]
fn every_known_kind_names_its_checks_across_records_as_short_sentences() {
    assert_eq!(ComponentKind::KNOWN.len(), 8);
    for kind in ComponentKind::KNOWN {
        let rules = module(kind.clone()).rules();
        assert!(!rules.is_empty(), "{kind:?} names no rule");
        for rule in rules {
            assert!(
                rule.ends_with('.') && !rule.contains('\n') && !rule.contains("  "),
                "{kind:?}: {rule}"
            );
        }
    }
    let wall = module(ComponentKind::Wall).rules().join(" ");
    assert!(wall.contains("Base Storey"), "{wall}");
    let window = module(ComponentKind::Window).rules().join(" ");
    assert!(
        window.contains("darf über Länge und Höhe ihrer Wand hinausragen"),
        "{window}"
    );
    assert!(window.contains("subblockDetached"), "{window}");
}

/// The known kinds whose module meets `holds`, in their order.
fn kinds_where(holds: impl Fn(&dyn ComponentModule) -> bool) -> Vec<ComponentKind> {
    ComponentKind::KNOWN
        .into_iter()
        .filter(|kind| holds(module(kind.clone())))
        .collect()
}

#[test]
fn every_kind_names_its_roles_its_connections_and_whether_the_list_shows_its_quantities() {
    assert_eq!(
        kinds_where(|module| module.roles() == [ComponentRole::Subblock]),
        [
            ComponentKind::Window,
            ComponentKind::Door,
            ComponentKind::Part
        ]
    );
    assert_eq!(
        kinds_where(|module| module.roles() == [ComponentRole::Block]),
        [
            ComponentKind::Wall,
            ComponentKind::Slab,
            ComponentKind::Stair
        ]
    );
    assert_eq!(
        kinds_where(|module| { module.roles() == [ComponentRole::Block, ComponentRole::Subblock] }),
        [ComponentKind::Freeform, ComponentKind::GenericObject]
    );
    assert_eq!(
        kinds_where(|module| module.has_connections()),
        [ComponentKind::Wall]
    );
    // The hole of an opening is in the shape of its wall (#640), a promoted detail in that of
    // its opening (#643).
    assert_eq!(
        kinds_where(|module| module.shapes_host()),
        [
            ComponentKind::Window,
            ComponentKind::Door,
            ComponentKind::Part
        ]
    );
    // Its Layer, Storey and Renovation Status are those of its host.
    assert_eq!(
        kinds_where(|module| module.inherits_from_host()),
        [ComponentKind::Part]
    );
    assert_eq!(
        kinds_where(|module| module.lists_quantities()),
        [
            ComponentKind::Slab,
            ComponentKind::Window,
            ComponentKind::Door,
            ComponentKind::Stair
        ]
    );
}

#[test]
fn a_kind_says_where_a_reference_of_the_presets_falls_back_differently() {
    assert_eq!(
        kinds_where(|module| module.keeps_preset_thickness()),
        [ComponentKind::Wall]
    );
}

#[test]
fn every_kind_names_the_sides_with_a_surface_of_their_own_and_their_labels() {
    let sides = |kind: ComponentKind| {
        module(kind)
            .surface_sides()
            .iter()
            .map(|side| (side.name, side.label))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        sides(ComponentKind::Slab),
        [("top", "Oben"), ("bottom", "Unten"), ("edge", "Kanten")]
    );
    assert_eq!(
        sides(ComponentKind::Wall)[..2],
        [("left", "Links"), ("right", "Rechts")]
    );
    assert!(sides(ComponentKind::Window).is_empty());
}

#[test]
fn a_kind_gives_the_criteria_only_the_values_it_has() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let (_, wall) = record(&snapshot, "wall-001");
    let values = module(ComponentKind::Wall).criteria_values(&snapshot, wall);
    assert_eq!((values.height, values.thickness), (Some(2.8), Some(0.24)));
    assert_eq!(values.function, None);

    let slab = |parameters: Value| json!({ "type": "slab", "parameters": parameters });
    let of_slab = |json: &Value| {
        let values = module(ComponentKind::Slab).criteria_values(&snapshot, json);
        (
            values.height,
            values.thickness,
            values.function.map(str::to_string),
        )
    };
    assert_eq!(
        of_slab(&slab(json!({ "thickness": 0.2 }))),
        (None, Some(0.2), Some("floor".to_string()))
    );
    assert_eq!(
        of_slab(&slab(json!({ "function": "flatRoof" }))),
        (None, None, Some("flatRoof".to_string()))
    );

    // The height of an opening is a value of its own, not the height of the criteria.
    for (kind, id) in [
        (ComponentKind::Window, "window-001"),
        (ComponentKind::Door, "door-001"),
    ] {
        let (_, json) = record(&snapshot, id);
        assert_eq!(
            module(kind).criteria_values(&snapshot, json),
            CriteriaValues::default()
        );
    }
}

#[test]
fn a_generic_object_names_the_asset_it_refers_to_and_no_other_kind_does() {
    let json = json!({
        "parameters": { "kind": "assetReference", "assetRef": "asset-chair-001" }
    });
    for kind in ComponentKind::KNOWN {
        let expected: &[&str] = match kind {
            ComponentKind::GenericObject => &["asset-chair-001"],
            _ => &[],
        };
        assert_eq!(module(kind).asset_references(&json), expected);
    }
    let primitive = json!({ "parameters": { "kind": "primitive", "assetRef": "asset-001" } });
    assert!(
        module(ComponentKind::GenericObject)
            .asset_references(&primitive)
            .is_empty()
    );
}

#[test]
fn mirroring_turns_the_axis_of_a_wall_and_the_bulges_of_a_slab() {
    let mut wall = json!({
        "type": "wall",
        "placement": { "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]] },
        "parameters": { "sideSurfaces": { "left": "surface-001", "start": "surface-002" } }
    });
    module(ComponentKind::Wall).mirror(&mut wall);
    assert_eq!(
        wall,
        json!({
            "type": "wall",
            "placement": { "axis": [[4.0, 0.0, 0.0], [0.0, 0.0, 0.0]] },
            "parameters": { "sideSurfaces": { "left": "surface-001", "end": "surface-002" } }
        })
    );

    let slab = |bulge: f64| {
        json!({
            "type": "slab",
            "placement": { "outline": [
                { "point": [0.0, 0.0], "bulge": bulge },
                { "point": [4.0, 0.0], "bulge": 0.0 }
            ] }
        })
    };
    let mut mirrored = slab(0.5);
    module(ComponentKind::Slab).mirror(&mut mirrored);
    assert_eq!(mirrored, slab(-0.5));
}

#[test]
fn an_opening_counts_from_the_new_start_of_its_mirrored_wall() {
    let (_fixture, snapshot) = project(WALL, WINDOW, DOOR);
    let (_, wall) = record(&snapshot, "wall-001");
    let centre = "/parameters/opening/centerDistanceAlongHost";
    let (_, door) = record(&snapshot, "door-001");
    assert_eq!(door.pointer(centre), Some(&json!(0.7)));

    for kind in [ComponentKind::Window, ComponentKind::Door] {
        let mirrored = module(kind.clone())
            .mirror_hosted(&snapshot, door, wall)
            .expect("an opening with a readable centre");
        let mut expected = door.clone();
        *expected.pointer_mut(centre).expect("the centre") = json!(3.3);
        // It is mirrored itself, a door without a hinge side has its hinge on the left (#654).
        expected["parameters"]["hingeSide"] = json!("right");
        assert_eq!(mirrored, expected);

        // Without a readable centre or length it stays, for validation to report.
        assert_eq!(
            module(kind.clone()).mirror_hosted(&snapshot, &json!({}), wall),
            None
        );
        assert_eq!(
            module(kind).mirror_hosted(&snapshot, door, &json!({})),
            None
        );
    }
    assert_eq!(
        module(ComponentKind::GenericObject).mirror_hosted(&snapshot, door, wall),
        None
    );
}

/// The rule texts name each detail a window or door can promote, from its entry (ADR 0022).
#[test]
fn the_rules_name_every_detail_with_its_label() {
    let part_rules = module(ComponentKind::Part).rules().join(" ");
    for detail in opening_details() {
        let named = format!("{} ({})", detail.name(), detail.label());
        let host_rules = module(detail.host().clone()).rules().join(" ");
        assert!(host_rules.contains(&named), "{host_rules}");
        assert!(part_rules.contains(&named), "{part_rules}");
    }
}
