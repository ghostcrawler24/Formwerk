//! Der Aufbau des Kontexts (#515) at Seam B (ADR 0001): der Systemtext, den der
//! [`ScriptedProvider`] bekommt, nennt nach den Regeln die Kataloge der CAD-Attribute mit ID
//! und Name, danach erst die Übersicht des Modells, und was vor der Übersicht steht, ändert
//! sich nicht, wenn sich nur ein Bauteil ändert.

use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    AiAccess, CadAttributeEdit, CadAttributeKind, Orchestrator, ParameterSetting, ParameterValue,
};
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with, wall_from,
};

const OVERVIEW: &str = "Übersicht des Modells (JSON):\n";

/// A new project, with the standard set of CAD Attributes.
fn new_project(user_data: &UserDataFolder) -> (Mutex<Orchestrator>, ProjectFixture) {
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    (Mutex::new(orchestrator), folder)
}

/// The system text of an order `text` in Approval on the project open in `orchestrator`.
fn system_text(orchestrator: &Mutex<Orchestrator>, text: &str) -> String {
    system_text_in(orchestrator, text, AiMode::Approval)
}

/// [`system_text`] of an order in `mode`.
fn system_text_in(orchestrator: &Mutex<Orchestrator>, text: &str, mode: AiMode) -> String {
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap());
    orchestrator
        .lock()
        .unwrap()
        .add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: Some("fake".to_string()),
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    provider.requests()[0].system.clone()
}

/// The part of `system` before the overview.
fn stable(system: &str) -> &str {
    system.split_once(OVERVIEW).expect("the overview").0
}

/// The line of the catalogue `name` in the part of `system` before the overview: what stands
/// before its entries, and the entries.
fn catalogue<'s>(system: &'s str, name: &str) -> (&'s str, Value) {
    let line = stable(system)
        .lines()
        .find(|line| {
            line.starts_with(&format!("{name}: ")) || line.starts_with(&format!("{name} ("))
        })
        .unwrap_or_else(|| panic!("the catalogue {name} in\n{system}"));
    let (head, entries) = line.split_once(": [").expect("the entries");
    (head, serde_json::from_str(&format!("[{entries}")).unwrap())
}

fn entries(system: &str, name: &str) -> Value {
    catalogue(system, name).1
}

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(value: &str) -> ParameterValue {
    ParameterValue::Text(value.to_string())
}

#[test]
fn the_system_text_names_the_catalogues_with_id_and_name() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);

    let system = system_text(&orchestrator, "Hallo");

    assert_eq!(entries(&system, "Layer"), json!([["layer-001", "Wand"]]));
    assert_eq!(
        entries(&system, "Aufbau"),
        json!([
            ["assembly-001", "Außenwand verputzt", "Dicke 0.36 m"],
            ["assembly-002", "Innenwand", "Dicke 0.135 m"],
        ])
    );
    assert_eq!(
        entries(&system, "Linientyp"),
        json!([
            ["line-type-001", "Durchgezogen"],
            ["line-type-002", "Gestrichelt"],
            ["line-type-003", "Fein gestrichelt"],
            ["line-type-004", "Strichpunkt"],
        ])
    );
    assert_eq!(
        entries(&system, "Stiftset"),
        json!([
            ["pen-set-001", "Standard"],
            ["pen-set-002", "Graustufen"],
            ["pen-set-003", "Entwurf"],
            ["pen-set-004", "Umbau"],
        ])
    );
    for (name, entry) in [
        ("Baustoff", json!(["material-001", "Beton"])),
        ("Oberfläche", json!(["surface-004", "Putz"])),
        ("Schraffur", json!(["hatch-003", "Schraffur 45°"])),
        ("Türtyp", json!("door-type-001")),
    ] {
        let entries = entries(&system, name);
        assert!(
            entries
                .as_array()
                .unwrap()
                .iter()
                .any(|found| *found == entry || found[0] == entry),
            "{name}: {entry} in {entries}"
        );
    }
}

/// What a Saved View names (#595): the Umbau-Filters and Modellansichtsoptionen of the project.
#[test]
fn the_system_text_names_what_a_saved_view_can_be_shown_with() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);

    let system = system_text(&orchestrator, "Hallo");

    let filters = entries(&system, "Umbau-Filter");
    assert_eq!(filters.as_array().unwrap().len(), 10, "{filters}");
    assert_eq!(
        filters[1],
        json!(["renovation-filter-002", "Neu und Bestand"])
    );
    assert_eq!(
        entries(&system, "Modellansichtsoptionen"),
        json!([
            ["model-view-options-001", "Detailliert"],
            ["model-view-options-002", "Übersicht"],
        ])
    );
}

/// The project of the Testaufträge (#564): an order for a slab with „Holz“ above and „Putz“
/// below finds both, and the Building Materials, in every mode without calling a tool.
#[test]
fn the_project_of_the_test_orders_names_its_surfaces_and_building_materials_in_every_mode() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let orchestrator = Mutex::new(orchestrator);

    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let system = system_text_in(&orchestrator, "Hallo", mode);

        assert_eq!(
            entries(&system, "Oberfläche"),
            json!([
                ["surface-plaster", "Putz"],
                ["surface-masonry", "Mauerwerk"],
                ["surface-wood", "Holz"],
            ]),
            "{mode:?}"
        );
        let materials = entries(&system, "Baustoff");
        for material in [
            json!(["material-kalkputz", "Kalkputz"]),
            json!(["material-kalksandstein", "Kalksandstein"]),
            json!(["material-mineralwolle", "Mineralwolle"]),
        ] {
            assert!(
                materials.as_array().unwrap().contains(&material),
                "{mode:?}: {material} in {materials}"
            );
        }
    }
}

/// Fields name a pen by its number; the 255 pens stand there as ranges of the same colour.
#[test]
fn the_pens_stand_there_with_their_numbers() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);

    let system = system_text(&orchestrator, "Hallo");

    let pens = entries(&system, "Stift");
    assert_eq!(pens[0], json!([1, "Kontur und Schraffur", "0.13 mm"]));
    assert_eq!(pens[4], json!([5, "Schnitt dick", "0.5 mm"]));
    assert_eq!(pens[10], json!(["11-17", "Grau sehr dunkel", "0.13-1 mm"]));
    // 10 single pens, then 35 colours with 7 widths each.
    assert_eq!(pens.as_array().unwrap().len(), 45);
    assert_eq!(pens[44][0], "249-255");
}

#[test]
fn a_new_window_type_stands_in_the_next_order() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);
    let before = entries(&system_text(&orchestrator, "Hallo"), "Fenstertyp");
    assert_eq!(
        before[0],
        json!(["window-type-001", "Holz-Metall 1-flüglig", "Kürzel F01"])
    );

    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .change_cad_attributes(&[CadAttributeEdit::Create {
                kind: CadAttributeKind::WindowType,
                settings: vec![set("name", text("Dachfenster"))],
            }])
            .unwrap(),
    );

    let after = entries(&system_text(&orchestrator, "Hallo"), "Fenstertyp");
    assert_eq!(after.as_array().unwrap().len(), 4);
    assert_eq!(
        after[3],
        json!(["window-type-004", "Dachfenster", "Kürzel F04"])
    );
}

#[test]
fn a_catalogue_says_what_limits_the_use_of_an_entry() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);
    let change = |id: &str, settings| CadAttributeEdit::Change {
        id: id.to_string(),
        settings,
    };
    let switch = ParameterValue::Switch;
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .change_cad_attributes(&[
                change(
                    "layer-001",
                    vec![
                        set("locked", switch(true)),
                        set("visible", switch(false)),
                        set("folder", text("Bestand")),
                    ],
                ),
                change("assembly-002", vec![set("useWith.roof", switch(false))]),
            ])
            .unwrap(),
    );

    let system = system_text(&orchestrator, "Hallo");

    assert_eq!(
        entries(&system, "Layer"),
        json!([[
            "layer-001",
            "Wand",
            "Ordner Bestand, gesperrt, ausgeblendet"
        ]])
    );
    assert_eq!(
        entries(&system, "Aufbau")[1],
        json!([
            "assembly-002",
            "Innenwand",
            "Dicke 0.135 m, nur für wall, slab"
        ])
    );
}

/// The provider can only reuse the front of the text while it is the same, character by
/// character.
#[test]
fn a_changed_component_leaves_the_text_before_the_overview_as_it_was() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);
    let first = system_text(&orchestrator, "Hallo");
    assert!(stable(&first).contains("layer-001"), "{first}");
    let mut previous = first.clone();
    let mut unchanged = |order: &str, what: &str| {
        let system = system_text(&orchestrator, order);
        assert_ne!(system, previous, "{what} should show");
        assert_eq!(stable(&system), stable(&first), "{what}");
        previous = system;
    };
    let wall = ["wall-001".to_string()];

    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );
    unchanged("Hallo", "a new wall");
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .change_object_parameters(&wall, &[set("height", ParameterValue::Number(3.1))])
            .unwrap(),
    );
    unchanged("Hallo", "a changed wall");
    unchanged("Was ist #wall-001?", "a referenced wall");
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .change_ai_access(&wall, AiAccess::Locked)
            .unwrap(),
    );
    assert_eq!(stable(&system_text(&orchestrator, "Hallo")), stable(&first));
    assert_accepted(&orchestrator.lock().unwrap().delete_objects(&wall).unwrap());
    unchanged("Hallo", "a deleted wall");
}

#[test]
fn the_parts_stand_in_the_order_from_stable_to_changing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = new_project(&user_data);
    assert_accepted(
        &orchestrator
            .lock()
            .unwrap()
            .create_wall(&wall_from([0.0, 0.0], [6.0, 0.0]))
            .unwrap(),
    );

    let system = system_text(&orchestrator, "Was ist #wall-001?");

    let places: Vec<usize> = [
        "Du bist der KI-Assistent",
        "Modus: Approval.",
        "Regeln:",
        "\nKataloge der CAD-Attribute",
        "\nÜbersicht des Modells (JSON):",
        "\nReferenziert im Auftrag",
    ]
    .iter()
    .map(|part| {
        system
            .find(part)
            .unwrap_or_else(|| panic!("{part} in\n{system}"))
    })
    .collect();
    assert!(places.is_sorted(), "{places:?}");
    // The rule that keeps the AI to the catalogues.
    assert!(
        stable(&system).contains("Du nennst nur Einträge aus den Katalogen unten"),
        "{system}"
    );
}

/// Writes `count` Surfaces into the project in `folder`.
fn write_surfaces(folder: &ProjectFixture, count: usize) {
    let entries: Vec<Value> = (1..=count)
        .map(|number| {
            json!({
                "id": format!("surface-{number:03}"), "name": format!("Farbe {number}"),
                "color": "#cccccc", "texture": null, "textureSize": [1.0, 1.0],
                "roughness": 0.5, "metalness": 0.0, "transparency": 0.0
            })
        })
        .collect();
    let file = json!({ "recordSchemaVersion": 1, "entries": entries });
    folder.write("cad/surfaces.json", file.to_string());
}

#[test]
fn a_large_catalogue_is_cut_and_says_where_the_rest_is() {
    let user_data = UserDataFolder::new();
    let (orchestrator, folder) = new_project(&user_data);
    write_surfaces(&folder, 60);
    orchestrator
        .lock()
        .unwrap()
        .open_project(folder.path())
        .unwrap();
    let system = system_text(&orchestrator, "Hallo");
    let (head, whole) = catalogue(&system, "Oberfläche");
    assert_eq!(head, "Oberfläche");
    assert_eq!(whole.as_array().unwrap().len(), 60);

    write_surfaces(&folder, 75);
    orchestrator
        .lock()
        .unwrap()
        .open_project(folder.path())
        .unwrap();
    let system = system_text(&orchestrator, "Hallo");
    let (head, cut) = catalogue(&system, "Oberfläche");
    assert_eq!(
        head,
        "Oberfläche (die ersten 60 von 75; alle liest du mit read_project_file in \
         cad/surfaces.json)"
    );
    // The first of the file, whichever are in use.
    assert_eq!(cut, whole);

    // Without the tool the text does not name it.
    orchestrator
        .lock()
        .unwrap()
        .set_ai_tool_limit(Some(&["overview"]));
    let system = system_text(&orchestrator, "Hallo");
    assert_eq!(
        catalogue(&system, "Oberfläche").0,
        "Oberfläche (die ersten 60 von 75)"
    );
    assert!(!system.contains("read_project_file"), "{system}");
}

#[test]
fn a_kind_without_entries_is_named_as_empty() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let orchestrator = Mutex::new(orchestrator);

    let system = system_text(&orchestrator, "Hallo");

    assert!(
        stable(&system).contains(
            "\nOhne Einträge: Stiftset, Layer-Kombination, Fenstertyp, Türtyp, Override-Regel\n"
        ),
        "{system}"
    );
}
