//! Oberflächen der Decke (#478): `parameters.surface` gives every side of a slab the same
//! Surface, `parameters.sideSurfaces` its `top`, its `bottom` and all its edges (`edge`) one
//! of their own, with the keys of the wall (`side_surfaces.rs`). The parameter list, the
//! record, validation with the sides of each kind, the count of usages, the Change Summary
//! and the typed slab parameters, at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, ChangeOperation, ChangeStatus, ComponentKind, NewSlab, OutlinePoint,
    ParameterGroup, ParameterSetting, ParameterState, ParameterValue, ProjectChange,
    SlabParameters, ValidationSeverity, apply_change, cad_attribute_usages, component_module,
    create_project, derive_slab_parameters, load_project, object_parameters, parameter_list,
    summarize_project_change, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SLAB_001: &str = "objects/slab-001/object.json";

/// A new project with its standard CAD Attributes and the triangular slab `slab-001`, 0.25 m
/// thick, with the parameters `extra`, as the kernel writes a record.
fn project_with_slab(extra: Value) -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    write_object(&fixture, "slab-001", "slab", extra);
    fixture
}

/// Writes the 3D Object `id` of the kind `kind` with the parameters `extra`.
fn write_object(fixture: &ProjectFixture, id: &str, kind: &str, extra: Value) {
    let mut parameters = json!({ "thickness": 0.25 });
    for (key, value) in extra.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    let mut text = serde_json::to_string_pretty(&json!({
        "id": id, "recordSchemaVersion": 1, "type": kind, "role": "block",
        "layerRef": "layer-001", "references": { "baseStorey": "storey-ground" },
        "placement": { "coordinateFrame": "project", "outline": [
            { "point": [0.0, 0.0], "bulge": 0.0 },
            { "point": [4.0, 0.0], "bulge": 0.0 },
            { "point": [4.0, 3.0], "bulge": 0.0 }
        ] },
        "parameters": parameters
    }))
    .unwrap();
    text.push('\n');
    fixture.write(&format!("objects/{id}/object.json"), text);
}

fn read(fixture: &ProjectFixture) -> String {
    std::fs::read_to_string(fixture.path().join(SLAB_001)).unwrap()
}

/// `parameters` of the record of `slab-001`.
fn parameters(fixture: &ProjectFixture) -> Value {
    serde_json::from_str::<Value>(&read(fixture)).unwrap()["parameters"].clone()
}

fn surface(key: &str, id: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(id.to_string())),
    }
}

fn none(key: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: None,
    }
}

fn separate(on: bool) -> ParameterSetting {
    ParameterSetting {
        key: "separateSides".to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

/// „Einstellungen ändern“ of `slab-001` with `settings`, accepted.
#[track_caller]
fn change(fixture: &ProjectFixture, settings: Vec<ParameterSetting>) {
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeObjectParameters {
            entity_ids: vec!["slab-001".to_string()],
            settings,
        },
    )
    .unwrap();
    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
}

/// The value of the parameter `key` of `slab-001`.
fn value_of(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    object_parameters(&load_project(fixture.path()).unwrap(), "slab-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .and_then(|setting| setting.value)
}

/// The Validation Errors of the project, by message.
fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

fn the_slab(fixture: &ProjectFixture) -> SlabParameters {
    let slabs = derive_slab_parameters(&load_project(fixture.path()).unwrap());
    let [slab] = slabs.as_slice() else {
        panic!("the project should have one slab with typed parameters: {slabs:?}");
    };
    slab.clone()
}

#[test]
fn each_kind_names_the_sides_that_can_have_a_surface() {
    let sides = |kind: ComponentKind| {
        component_module(&kind)
            .unwrap()
            .surface_sides()
            .iter()
            .map(|side| side.name)
            .collect::<Vec<_>>()
    };

    assert_eq!(
        sides(ComponentKind::Wall),
        ["left", "right", "start", "end", "top", "bottom"]
    );
    assert_eq!(sides(ComponentKind::Slab), ["top", "bottom", "edge"]);
    assert_eq!(sides(ComponentKind::Freeform), Vec::<&str>::new());
    assert_eq!(sides(ComponentKind::GenericObject), Vec::<&str>::new());
    assert_eq!(sides(ComponentKind::Stair), Vec::<&str>::new());
}

#[test]
fn the_slab_has_the_group_surfaces_of_the_wall_with_its_own_sides() {
    let surfaces = |kind: &str| {
        parameter_list(kind)
            .unwrap()
            .into_iter()
            .filter(|parameter| parameter.group == ParameterGroup::Surfaces)
            .collect::<Vec<_>>()
    };

    let slab = surfaces("slab");

    assert_eq!(
        slab.iter()
            .map(|parameter| (parameter.key.as_str(), parameter.label.as_str()))
            .collect::<Vec<_>>(),
        [
            ("surface", "Alle Seiten"),
            ("separateSides", "Seiten einzeln"),
            ("sideSurfaces.top", "Oben"),
            ("sideSurfaces.bottom", "Unten"),
            ("sideSurfaces.edge", "Kanten"),
        ]
    );
    // The fields both have are the same, with their conditions.
    let wall = surfaces("wall");
    for parameter in slab.iter().filter(|field| field.key != "sideSurfaces.edge") {
        assert!(wall.contains(parameter), "{}", parameter.key);
    }
}

#[test]
fn an_older_slab_without_surfaces_is_valid_and_is_not_rewritten() {
    let fixture = project_with_slab(json!({}));
    let before = fixture.files();

    assert_eq!(errors(&fixture), Vec::<String>::new());
    assert_eq!(value_of(&fixture, "surface"), None);
    assert_eq!(
        value_of(&fixture, "separateSides"),
        Some(ParameterValue::Switch(false))
    );
    let slab = the_slab(&fixture);
    assert_eq!(
        ["top", "bottom", "edge-1"].map(|face| slab.side_surface(face)),
        [None, None, None]
    );
    // What opening the project writes.
    apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();
    assert_eq!(fixture.files(), before);
}

#[test]
fn a_surface_on_top_is_one_line_and_the_summary_names_only_it() {
    let fixture = project_with_slab(json!({ "sideSurfaces": { "bottom": "surface-001" } }));
    let original = read(&fixture);
    let before = load_project(fixture.path()).unwrap();

    change(&fixture, vec![surface("sideSurfaces.top", "surface-002")]);

    assert_eq!(
        read(&fixture),
        original.replace(
            "    \"sideSurfaces\": {\n",
            "    \"sideSurfaces\": {\n      \"top\": \"surface-002\",\n",
        ),
        "one line, in the order of the sides"
    );
    let summary = summarize_project_change(&before, &load_project(fixture.path()).unwrap());
    let [entry] = summary.entries() else {
        panic!("only the slab changed: {summary:?}");
    };
    assert_eq!(entry.entity_id(), "slab-001");
    assert_eq!(entry.operation(), ChangeOperation::Updated);
    assert_eq!(
        entry
            .parameter_changes()
            .iter()
            .map(|change| (change.path(), change.after().clone()))
            .collect::<Vec<_>>(),
        [(
            "parameters.sideSurfaces.top",
            ParameterState::Set(json!("surface-002"))
        )]
    );

    change(&fixture, vec![none("sideSurfaces.top")]);
    assert_eq!(read(&fixture), original);
}

#[test]
fn separate_sides_drop_the_surface_of_all_sides_and_back_drops_the_sides() {
    let fixture = project_with_slab(json!({}));

    change(&fixture, vec![surface("surface", "surface-001")]);
    assert_eq!(
        parameters(&fixture),
        json!({ "thickness": 0.25, "surface": "surface-001" })
    );

    change(
        &fixture,
        vec![
            separate(true),
            surface("sideSurfaces.edge", "surface-003"),
            surface("sideSurfaces.top", "surface-002"),
        ],
    );
    assert_eq!(
        parameters(&fixture),
        json!({
            "thickness": 0.25,
            "sideSurfaces": { "top": "surface-002", "edge": "surface-003" }
        })
    );
    assert_eq!(
        value_of(&fixture, "separateSides"),
        Some(ParameterValue::Switch(true))
    );
    assert_eq!(
        value_of(&fixture, "sideSurfaces.edge"),
        Some(ParameterValue::Text("surface-003".to_string()))
    );

    change(&fixture, vec![separate(false)]);
    assert_eq!(parameters(&fixture), json!({ "thickness": 0.25 }));
}

#[test]
fn a_side_of_another_kind_and_a_missing_surface_are_messages() {
    let fixture = project_with_slab(json!({
        "sideSurfaces": { "top": "surface-001", "bottom": "surface-002" }
    }));
    assert_eq!(errors(&fixture), Vec::<String>::new());

    write_object(
        &fixture,
        "slab-001",
        "slab",
        json!({
            "surface": "surface-098",
            "sideSurfaces": { "left": "surface-001", "edge": "surface-099" }
        }),
    );
    assert_eq!(
        errors(&fixture),
        [
            "slab slab-001 parameters.surface references missing Surface surface-098",
            "slab slab-001 parameters.sideSurfaces.left is no side of a slab: top, bottom or edge",
            "slab slab-001 parameters.sideSurfaces.edge references missing Surface surface-099",
        ]
    );
}

#[test]
fn a_surface_a_slab_uses_is_counted_once_and_cannot_be_deleted() {
    let fixture = project_with_slab(json!({}));
    let usages = |id: &str| {
        cad_attribute_usages(&load_project(fixture.path()).unwrap())
            .get(id)
            .copied()
            .unwrap_or(0)
    };
    let before = usages("surface-002");

    change(
        &fixture,
        vec![
            surface("sideSurfaces.top", "surface-002"),
            surface("sideSurfaces.edge", "surface-002"),
        ],
    );

    assert_eq!(usages("surface-002"), before + 1, "once per component");
    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete {
            id: "surface-002".to_string(),
        }]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
}

#[test]
fn the_typed_slab_gives_each_face_the_surface_of_its_side() {
    const FACES: [&str; 8] = [
        "top",
        "bottom",
        "edge-1",
        "edge-12",
        "cutout-2-edge-3",
        "boundary-1",
        "slope-divider",
        "notch",
    ];
    let fixture = project_with_slab(json!({
        "surface": "surface-001",
        "sideSurfaces": { "bottom": "surface-002", "edge": "surface-003" }
    }));

    let slab = the_slab(&fixture);

    assert_eq!(
        FACES.map(|face| slab.side_surface(face)),
        [
            Some("surface-001"),
            Some("surface-002"),
            Some("surface-003"),
            Some("surface-003"),
            Some("surface-003"),
            None,
            None,
            None,
        ],
        "its side, else all sides; a face inside the slab shows its Building Material"
    );

    // A Surface the project lacks overrides nothing.
    write_object(
        &fixture,
        "slab-001",
        "slab",
        json!({ "sideSurfaces": { "top": "surface-099" } }),
    );
    let broken = the_slab(&fixture);
    assert_eq!(broken.side_surface("top"), None);
    assert_ne!(
        broken.metadata().cache_key(),
        slab.metadata().cache_key(),
        "the bodies are built again"
    );
}

/// „Seiten einzeln“ of the Werkzeug-Voreinstellungen without a Surface for any side, as they
/// send it, also after the only one fell back because the project lacks it: the slab shows its
/// Building Material, and its record has no Surfaces.
#[test]
fn a_new_slab_with_separate_sides_that_are_all_empty_is_accepted_without_surfaces() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    let corner = |point| OutlinePoint {
        point,
        bulge: 0.0,
        edge_angle: None,
    };

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateSlab(NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: vec![corner([0.0, 0.0]), corner([4.0, 0.0]), corner([4.0, 3.0])],
            parameters: vec![
                ParameterSetting::number("thickness", 0.25),
                separate(true),
                none("sideSurfaces.top"),
                none("sideSurfaces.bottom"),
                none("sideSurfaces.edge"),
            ],
        }),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(parameters(&fixture).get("sideSurfaces"), None);
    assert_eq!(
        value_of(&fixture, "separateSides"),
        Some(ParameterValue::Switch(false))
    );
}
