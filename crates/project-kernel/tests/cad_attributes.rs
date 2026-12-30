//! CAD Attributes as Project Records under `cad/` (Seam A): the Project Index, their
//! Validation Errors, the required `layerRef` of every 3D Object, the standard set of a new
//! project and the completion of a project from M1 or M2.

use std::path::Path;

use project_kernel::{
    BUILTIN_TEXTURES, CadAttributeKind, ChangeStatus, EntityKind, ProjectChange, ProjectSnapshot,
    ValidationSeverity, apply_change, complete_loaded_project, create_project, load_project,
    validate_project,
};
use serde_json::Value;

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The six files of CAD Attributes with the kind of their entries.
const CAD_FILES: [(&str, CadAttributeKind); 6] = [
    ("cad/layers.json", CadAttributeKind::Layer),
    ("cad/pen-sets.json", CadAttributeKind::PenSet),
    ("cad/hatch-patterns.json", CadAttributeKind::HatchPattern),
    ("cad/surfaces.json", CadAttributeKind::Surface),
    (
        "cad/building-materials.json",
        CadAttributeKind::BuildingMaterial,
    ),
    ("cad/assemblies.json", CadAttributeKind::Assembly),
];

fn read_json(root: &Path, relative_path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(root.join(relative_path)).unwrap()).unwrap()
}

fn entries(root: &Path, relative_path: &str) -> Vec<Value> {
    read_json(root, relative_path)["entries"]
        .as_array()
        .unwrap()
        .clone()
}

fn names(entries: &[Value]) -> Vec<&str> {
    entries
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect()
}

/// Errors of the project in `root`, as `(path, message)`.
fn errors(root: &Path) -> Vec<(String, String)> {
    validate_project(&load_project(root).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic
                    .path()
                    .map(|path| path.display().to_string().replace('\\', "/"))
                    .unwrap_or_default(),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

// --- New project --------------------------------------------------------------------

#[test]
fn a_new_project_writes_the_standard_set_of_cad_attributes_with_ids_from_the_counters() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");

    let snapshot = create_project(fixture.path()).unwrap();

    let paths = fixture
        .files()
        .into_iter()
        .map(|(path, _)| path)
        .collect::<Vec<_>>();
    assert_eq!(
        paths,
        [
            "branch-codes.json",
            "cad/assemblies.json",
            "cad/building-materials.json",
            "cad/door-types.json",
            "cad/hatch-patterns.json",
            "cad/layers.json",
            "cad/line-types.json",
            "cad/model-view-options.json",
            "cad/pen-sets.json",
            "cad/renovation-filters.json",
            "cad/surfaces.json",
            "cad/window-types.json",
            "id-counters.json",
            "project.json",
            "storeys.json",
            "views/view-001/view.json",
        ]
    );
    let root = fixture.path();

    let layers = entries(root, "cad/layers.json");
    assert_eq!(names(&layers), ["Wand"]);
    assert_eq!(layers[0]["id"], "layer-001");
    assert_eq!(layers[0]["visible"], true);

    // The four supplied Pen Sets, each with the pens 1–255, every pen with a description
    // (#184, #327); „Standard“ keeps its ID and its pens 1–10 from M3.
    let pen_sets = entries(root, "cad/pen-sets.json");
    assert_eq!(
        names(&pen_sets),
        ["Standard", "Graustufen", "Entwurf", "Umbau"]
    );
    // Only „Umbau“ draws by the Renovation Status instead of by its pens (#327).
    let colored_by = |set: usize| pen_sets[set].get("colorBy").and_then(Value::as_str);
    assert_eq!(
        (0..4).map(colored_by).collect::<Vec<_>>(),
        [None, None, None, Some("renovationStatus")]
    );
    assert_eq!(pen_sets[0]["id"], "pen-set-001");
    let pens = |set: usize| pen_sets[set]["pens"].as_array().unwrap();
    for set in 0..4 {
        let pen_numbers = pens(set)
            .iter()
            .map(|pen| pen["number"].as_u64().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(pen_numbers, (1..=255).collect::<Vec<_>>(), "set {set}");
        assert!(
            pens(set).iter().all(|pen| pen["description"]
                .as_str()
                .is_some_and(|text| !text.is_empty())),
            "set {set}"
        );
    }
    let first_ten = pens(0)[..10]
        .iter()
        .map(|pen| {
            (
                pen["number"].as_u64().unwrap(),
                pen["color"].as_str().unwrap(),
                pen["width"].as_f64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        first_ten,
        [
            (1, "#000000", 0.13),
            (2, "#000000", 0.18),
            (3, "#000000", 0.25),
            (4, "#000000", 0.35),
            (5, "#000000", 0.5),
            (6, "#000000", 0.7),
            (7, "#808080", 0.13),
            (8, "#808080", 0.25),
            (9, "#ffffff", 0.1),
            (10, "#d9d9d9", 0.1),
        ]
    );
    let is_grey = |pen: &Value| {
        let color = pen["color"].as_str().unwrap();
        color[1..3] == color[3..5] && color[3..5] == color[5..7]
    };
    assert!(
        pens(0).iter().any(|pen| !is_grey(pen)),
        "Standard has colour groups"
    );
    assert!(pens(1).iter().all(is_grey), "Graustufen is all grey");
    assert!(
        pens(2)[..8].iter().all(|pen| !is_grey(pen)),
        "Entwurf draws in colour"
    );
    for set in 1..4 {
        let widths = |set: usize| {
            pens(set)
                .iter()
                .map(|pen| pen["width"].as_f64().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            widths(set),
            widths(0),
            "set {set} has the widths of Standard"
        );
    }

    let hatches = entries(root, "cad/hatch-patterns.json");
    let kinds = hatches
        .iter()
        .map(|hatch| hatch["kind"].as_str().unwrap())
        .collect::<Vec<_>>();
    assert!(
        kinds.contains(&"solid") && kinds.contains(&"lines"),
        "{kinds:?}"
    );

    let materials = entries(root, "cad/building-materials.json");
    assert_eq!(
        names(&materials),
        [
            "Beton",
            "Mauerwerk",
            "Dämmung",
            "Putz",
            "Holz",
            "Allgemein",
            "Glas"
        ]
    );
    let priorities = materials
        .iter()
        .map(|material| material["priority"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert!(
        priorities.iter().all(|priority| *priority <= 999),
        "{priorities:?}"
    );
    assert_eq!(materials[0]["id"], "material-001");
    // Putz cuts with „Vollfläche hell“ in the light pen 10 of „Standard“, not in black.
    let plaster = &materials[3];
    let light = hatches
        .iter()
        .find(|hatch| hatch["name"] == "Vollfläche hell")
        .unwrap();
    assert_eq!(plaster["cutHatchRef"], light["id"]);
    assert_eq!(plaster["cutForegroundPen"], 10);
    assert_eq!(
        materials
            .iter()
            .map(|material| material["cutForegroundPen"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [1, 1, 1, 10, 1, 9, 10]
    );

    // Each Surface of the standard set has the supplied texture of its Building Material,
    // so „voll gerendert“ shows textures at once.
    let surfaces = entries(root, "cad/surfaces.json");
    let textures = surfaces
        .iter()
        .map(|surface| {
            (
                surface["name"].as_str().unwrap(),
                surface["texture"].as_str().unwrap_or("none"),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        textures,
        [
            ("Beton", "builtin:beton"),
            ("Mauerwerk", "builtin:ziegel"),
            ("Dämmung", "builtin:daemmung"),
            ("Putz", "builtin:putz"),
            ("Holz", "builtin:holz"),
            ("Weiß", "none"),
            ("Glas", "none"),
        ]
    );

    let assemblies = entries(root, "cad/assemblies.json");
    assert_eq!(names(&assemblies), ["Außenwand verputzt", "Innenwand"]);
    assert_eq!(
        assemblies[0]["id"], "assembly-001",
        "IDs are given out from the counters"
    );
    // Plaster is a finish, masonry the core, insulation another layer (#179).
    let layer_kinds = |assembly: &Value| {
        assembly["layers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|layer| layer["kind"].as_str().unwrap_or("none").to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        layer_kinds(&assemblies[0]),
        ["finish", "core", "other", "finish"]
    );
    assert_eq!(layer_kinds(&assemblies[1]), ["finish", "core", "finish"]);

    let counters = &read_json(root, "id-counters.json")["counters"];
    assert_eq!(counters["layer"], 1);
    assert_eq!(counters["pen-set"], 4);
    assert_eq!(counters["material"], 7);
    assert_eq!(counters["assembly"], 2);

    let report = validate_project(&snapshot);
    assert!(
        report.diagnostics().is_empty(),
        "{:?}",
        report.diagnostics()
    );
}

#[test]
fn each_pen_stands_on_one_line_of_the_pen_set_file() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");

    create_project(fixture.path()).unwrap();

    let text = std::fs::read_to_string(fixture.path().join("cad/pen-sets.json")).unwrap();
    assert!(
        text.starts_with(
            r##"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "pen-set-001",
      "name": "Standard",
      "pens": [
        { "number": 1, "color": "#000000", "width": 0.13, "description": "Kontur und Schraffur" },
        { "number": 2, "color": "#000000", "width": 0.18, "description": "Linie fein" },
"##
        ),
        "{}",
        &text[..600]
    );
    let pen_lines = text
        .lines()
        .filter(|line| line.contains("\"number\""))
        .collect::<Vec<_>>();
    assert_eq!(pen_lines.len(), 4 * 255);
    assert!(
        pen_lines
            .iter()
            .all(|line| line.starts_with("        { \"number\": ")
                && line.contains("\"description\": ")
                && line.trim_end_matches(',').ends_with(" }")),
        "{pen_lines:?}"
    );
    assert!(
        text.ends_with("    }\n  ]\n}\n"),
        "{}",
        &text[text.len() - 200..]
    );
}

// --- Project Index --------------------------------------------------------------------

#[test]
fn every_entry_of_a_cad_file_stands_in_the_project_index_with_its_kind_and_path() {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();

    let snapshot = load_project(fixture.path()).unwrap();

    for (path, kind) in CAD_FILES {
        let ids = entries(fixture.path(), path)
            .iter()
            .map(|entry| entry["id"].as_str().unwrap().to_string())
            .collect::<Vec<_>>();
        assert!(!ids.is_empty(), "{path}");
        for id in ids {
            let entry = snapshot
                .index()
                .entity(&id)
                .unwrap_or_else(|| panic!("{id} is indexed"));
            assert_eq!(entry.kind(), EntityKind::CadAttribute(kind), "{id}");
            assert_eq!(entry.record_path(), Path::new(path), "{id}");
        }
    }
}

#[test]
fn a_change_summary_names_only_the_changed_entry_of_a_cad_file() {
    let fixture = new_project();
    let before = load_project(fixture.path()).unwrap();
    edit(&fixture, "cad/building-materials.json", |json| {
        json["entries"][1]["priority"] = 750.into();
    });
    let after = load_project(fixture.path()).unwrap();

    let summary = project_kernel::summarize_project_change(&before, &after);

    let changed = summary
        .entries()
        .iter()
        .map(|entry| (entry.entity_id(), entry.summary()))
        .collect::<Vec<_>>();
    assert_eq!(
        changed,
        [("material-002", "Updated Building Material material-002")]
    );
}

// --- Wand anlegen -----------------------------------------------------------------------

#[test]
fn a_new_wall_goes_on_the_layer_wand() {
    let fixture = new_project();
    edit(&fixture, "cad/layers.json", |json| {
        json["entries"].as_array_mut().unwrap().insert(
            0,
            serde_json::json!({ "id": "layer-007", "name": "Möbel", "visible": true }),
        );
    });

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::CreateWall(project_kernel::NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                project_kernel::ParameterSetting::number("height", 2.8),
                project_kernel::ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    )
    .unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let wall =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap();
    assert!(
        wall.contains("  \"name\": \"Wand\",\n  \"layerRef\": \"layer-001\",\n  \"references\": {"),
        "{wall}"
    );
}

// --- Projects from M1 and M2 -------------------------------------------------------------

/// A wall as M1 and M2 wrote it: without `layerRef`, with a field the kernel does not know.
const OLD_WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Reference Wall",
  "comment": "drawn in M1",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
"#;

/// The same wall after the completion: `layerRef` beside `references`, the rest unchanged,
/// written in the kernel's format.
const COMPLETED_WALL: &str = r#"{
  "id": "wall-001",
  "recordSchemaVersion": 1,
  "type": "wall",
  "role": "block",
  "name": "Reference Wall",
  "comment": "drawn in M1",
  "layerRef": "layer-001",
  "references": {
    "baseStorey": "storey-ground"
  },
  "placement": {
    "coordinateFrame": "project",
    "axis": [
      [
        0.0,
        0.0,
        0.0
      ],
      [
        4.0,
        0.0,
        0.0
      ]
    ]
  },
  "parameters": {
    "height": 2.8,
    "thickness": 0.24
  }
}
"#;

#[test]
fn completing_a_project_without_cad_writes_the_standard_set_and_a_layer_for_every_3d_object() {
    let fixture = ProjectFixture::empty_folder("Altbau");
    fixture.write(
        "project.json",
        include_str!("../../../fixtures/minimal-valid-project/project.json"),
    );
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/minimal-valid-project/storeys.json"),
    );
    fixture.write("objects/wall-001/object.json", OLD_WALL);
    assert!(
        !errors(fixture.path()).is_empty(),
        "an M1 wall lacks its layer"
    );

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap(),
        COMPLETED_WALL
    );
    for (path, _) in CAD_FILES {
        assert!(fixture.path().join(path).is_file(), "{path}");
    }
    assert_eq!(names(&entries(fixture.path(), "cad/layers.json")), ["Wand"]);
    assert_eq!(
        read_json(fixture.path(), "id-counters.json")["counters"]["layer"],
        1
    );
    assert_eq!(errors(fixture.path()), Vec::<(String, String)>::new());
}

#[test]
fn completing_a_project_with_other_validation_errors_still_completes_it_and_keeps_only_those() {
    let fixture = ProjectFixture::empty_folder("Altbau");
    fixture.write(
        "project.json",
        include_str!("../../../fixtures/minimal-valid-project/project.json"),
    );
    fixture.write(
        "storeys.json",
        include_str!("../../../fixtures/minimal-valid-project/storeys.json"),
    );
    fixture.write("objects/wall-001/object.json", OLD_WALL);
    // An error the completion does not mend: a wall of no thickness.
    fixture.write(
        "objects/wall-002/object.json",
        OLD_WALL
            .replace("wall-001", "wall-002")
            .replace("\"thickness\": 0.24", "\"thickness\": 0.0"),
    );
    let before = errors(fixture.path());

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap(),
        COMPLETED_WALL
    );
    for (path, _) in CAD_FILES {
        assert!(fixture.path().join(path).is_file(), "{path}");
    }
    let after = errors(fixture.path());
    assert!(!after.is_empty(), "the wall of no thickness stays wrong");
    assert!(after.len() < before.len(), "{before:?} -> {after:?}");
    for error in &after {
        assert_eq!(error.0, "objects/wall-002/object.json", "{error:?}");
        assert!(before.contains(error), "a new error: {error:?}");
    }
}

#[test]
fn completing_a_project_that_has_its_cad_attributes_and_layers_changes_nothing() {
    let fixture = new_project();
    fixture.write(
        "objects/wall-001/object.json",
        wall_record(serde_json::json!({ "height": 2.8, "thickness": 0.24 })),
    );
    let before = fixture.files();

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.changed_records(), []);
    assert_eq!(fixture.files(), before);
}

/// For a caller that loaded the project itself (#498): what it writes and the state after it,
/// which is the one on disk, with its validation.
#[test]
fn completing_a_loaded_project_gives_the_state_after_it_as_it_loads_from_disk() {
    let fixture = ProjectFixture::empty_folder("Altbau");
    for (path, text) in [
        (
            "project.json",
            include_str!("../../../fixtures/minimal-valid-project/project.json"),
        ),
        (
            "storeys.json",
            include_str!("../../../fixtures/minimal-valid-project/storeys.json"),
        ),
        ("objects/wall-001/object.json", OLD_WALL),
    ] {
        fixture.write(path, text);
    }

    let completion = complete_loaded_project(&load_project(fixture.path()).unwrap())
        .unwrap()
        .expect("a project from M1 lacks its CAD Attributes");

    let (outcome, after) = completion.into_parts();
    let after = after.expect("the completion is accepted");
    let loaded = load_project(fixture.path()).unwrap();
    let records = |snapshot: &ProjectSnapshot| {
        snapshot
            .records()
            .iter()
            .map(|record| {
                (
                    record.relative_path().to_path_buf(),
                    record.text().to_string(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(records(&after), records(&loaded));
    assert_eq!(outcome.report(), &validate_project(&loaded));
    assert_eq!(
        std::fs::read_to_string(fixture.path().join("objects/wall-001/object.json")).unwrap(),
        COMPLETED_WALL
    );

    assert!(
        complete_loaded_project(&loaded).unwrap().is_none(),
        "it lacks nothing any more"
    );
}

#[test]
fn completing_a_project_from_m3_replaces_core_by_the_layer_kind_in_its_place() {
    let fixture = new_project();
    let path = "cad/assemblies.json";
    // The Assemblies as M3 wrote them, with `core`; one layer has a field of a later version
    // after it, one has it first.
    edit(&fixture, path, |json| {
        json["entries"] = serde_json::json!([
            {
                "id": "assembly-001", "name": "Außenwand verputzt",
                "layers": [
                    { "materialRef": "material-004", "thickness": 0.015, "core": false, "future": [1, 2] },
                    { "materialRef": "material-002", "thickness": 0.175, "core": true }
                ]
            },
            {
                "id": "assembly-002", "name": "Innenwand",
                "layers": [{ "core": true, "materialRef": "material-002", "thickness": 0.115 }]
            }
        ]);
    });
    let m3 = std::fs::read_to_string(fixture.path().join(path)).unwrap();

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let changed = outcome
        .changed_records()
        .iter()
        .map(|record| record.path().to_path_buf())
        .collect::<Vec<_>>();
    assert_eq!(changed, [Path::new(path)]);
    assert_eq!(
        std::fs::read_to_string(fixture.path().join(path)).unwrap(),
        m3.replace("\"core\": false", "\"kind\": \"other\"")
            .replace("\"core\": true", "\"kind\": \"core\""),
        "`kind` takes the place of `core`, everything else stays"
    );
    assert_eq!(errors(fixture.path()), Vec::<(String, String)>::new());
}

#[test]
fn completing_adds_the_pen_set_umbau_once_to_a_project_without_it() {
    let fixture = new_project();
    let before = entries(fixture.path(), "cad/pen-sets.json");
    let umbau = before[3].clone();
    assert_eq!(umbau["name"], "Umbau");
    // A project from before #327: the three older Pen Sets, one of them renamed by the user.
    let mut json = read_json(fixture.path(), "cad/pen-sets.json");
    json["entries"].as_array_mut().unwrap().truncate(3);
    json["entries"][2]["name"] = "Mein Entwurf".into();
    fixture.write(
        "cad/pen-sets.json",
        serde_json::to_string_pretty(&json).unwrap()
            + "
",
    );

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let pen_sets = entries(fixture.path(), "cad/pen-sets.json");
    assert_eq!(
        names(&pen_sets),
        ["Standard", "Graustufen", "Mein Entwurf", "Umbau"]
    );
    // The supplied one, at the end, with the next ID of the counters (the 4th was given out).
    let added = &pen_sets[3];
    assert_eq!(added["id"], "pen-set-005");
    assert_eq!(added["colorBy"], "renovationStatus");
    assert_eq!(added["pens"], umbau["pens"]);
    assert_eq!(errors(fixture.path()), Vec::<(String, String)>::new());

    // Once: it is found by its marker, not by its name.
    let mut json = read_json(fixture.path(), "cad/pen-sets.json");
    json["entries"][3]["name"] = "Bauphasen".into();
    fixture.write(
        "cad/pen-sets.json",
        serde_json::to_string_pretty(&json).unwrap()
            + "
",
    );
    let again = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();
    assert_eq!(again.changed_records(), []);
}

#[test]
fn completing_fills_each_pen_set_up_to_255_pens_from_standard_and_keeps_the_pens_it_has() {
    let fixture = new_project();
    let standard = entries(fixture.path(), "cad/pen-sets.json")[0]["pens"]
        .as_array()
        .unwrap()
        .clone();
    // The Pen Sets of a project from M3: „Standard“ with its pens 1–10, one more with two
    // pens of its own, a field the kernel does not know and a pen out of order.
    let pen = |number: u64, color: &str, width: f64| serde_json::json!({ "number": number, "color": color, "width": width });
    let m3_standard = [
        pen(1, "#000000", 0.13),
        pen(2, "#000000", 0.18),
        pen(3, "#000000", 0.25),
        pen(4, "#000000", 0.35),
        pen(5, "#000000", 0.5),
        pen(6, "#000000", 0.7),
        pen(7, "#808080", 0.13),
        pen(8, "#808080", 0.25),
        pen(9, "#ffffff", 0.1),
        pen(10, "#d9d9d9", 0.1),
    ];
    fixture.write(
        "cad/pen-sets.json",
        serde_json::to_string_pretty(&serde_json::json!({
            "recordSchemaVersion": 1,
            "entries": [
                { "id": "pen-set-001", "name": "Standard", "pens": m3_standard },
                {
                    "id": "pen-set-002", "name": "Plot", "plotter": "A0",
                    "pens": [pen(3, "#ff0000", 0.5), pen(1, "#0000ff", 0.25)]
                }
            ]
        }))
        .unwrap()
            + "\n",
    );
    assert!(
        !errors(fixture.path()).is_empty(),
        "an M3 Pen Set lacks pens"
    );

    let outcome = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();

    assert_eq!(
        outcome.status(),
        ChangeStatus::Accepted,
        "{:?}",
        outcome.report()
    );
    let pen_sets = entries(fixture.path(), "cad/pen-sets.json");
    let mut filled = m3_standard.to_vec();
    filled.extend_from_slice(&standard[10..]);
    assert_eq!(
        pen_sets[0],
        serde_json::json!({ "id": "pen-set-001", "name": "Standard", "pens": filled })
    );
    // Each missing pen goes before the first pen with a higher number, else at the end.
    let mut plot = vec![
        standard[1].clone(),
        pen(3, "#ff0000", 0.5),
        pen(1, "#0000ff", 0.25),
    ];
    plot.extend_from_slice(&standard[3..]);
    assert_eq!(pen_sets[1]["pens"], serde_json::json!(plot));
    assert_eq!(
        pen_sets[1].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["id", "name", "plotter", "pens"]
    );
    assert_eq!(errors(fixture.path()), Vec::<(String, String)>::new());

    let again = apply_change(fixture.path(), &ProjectChange::CompleteCadAttributes).unwrap();
    assert_eq!(again.changed_records(), []);
}

// --- Validation -----------------------------------------------------------------------

/// A new project in a fresh folder, with the standard set.
fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

/// Rewrites the record at `relative_path` of `fixture` with `edit` applied to its JSON.
fn edit(fixture: &ProjectFixture, relative_path: &str, edit: impl FnOnce(&mut Value)) {
    let mut json = read_json(fixture.path(), relative_path);
    edit(&mut json);
    fixture.write(
        relative_path,
        serde_json::to_string_pretty(&json).unwrap() + "\n",
    );
}

/// `objects/wall-001/object.json`: a wall on the Layer `layer-001` with `parameters`.
fn wall_record(parameters: Value) -> String {
    serde_json::to_string_pretty(&serde_json::json!({
        "id": "wall-001",
        "recordSchemaVersion": 1,
        "type": "wall",
        "role": "block",
        "name": "Wand",
        "layerRef": "layer-001",
        "references": { "baseStorey": "storey-ground" },
        "placement": {
            "coordinateFrame": "project",
            "axis": [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]]
        },
        "parameters": parameters
    }))
    .unwrap()
}

fn error_messages(fixture: &ProjectFixture) -> Vec<String> {
    errors(fixture.path())
        .into_iter()
        .map(|(_, message)| message)
        .collect()
}

#[test]
fn a_cad_file_needs_schema_version_1_and_an_entries_array() {
    let fixture = new_project();
    fixture.write("cad/layers.json", r#"{ "recordSchemaVersion": 2 }"#);

    assert_eq!(
        errors(fixture.path()),
        [
            (
                "cad/layers.json".to_string(),
                "cad/layers.json recordSchemaVersion must be integer 1".to_string()
            ),
            (
                "cad/layers.json".to_string(),
                "cad/layers.json must contain an entries array".to_string()
            ),
        ]
    );
}

#[test]
fn every_entry_is_checked_for_the_format_of_its_kind() {
    let fixture = new_project();
    edit(&fixture, "cad/layers.json", |json| {
        json["entries"][0]["visible"] = "ja".into();
        json["entries"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({ "name": "ohne ID", "visible": true }));
    });
    edit(&fixture, "cad/pen-sets.json", |json| {
        let pens = json["entries"][0]["pens"].as_array_mut().unwrap();
        pens[1]["number"] = 1.into();
        pens[2]["color"] = "black".into();
        pens[3]["width"] = 0.into();
        pens[4]["number"] = 256.into();
    });
    edit(&fixture, "cad/hatch-patterns.json", |json| {
        let hatches = json["entries"].as_array_mut().unwrap();
        hatches[0]["kind"] = "dots".into();
        hatches[1]["opacity"] = 120.into();
        hatches[1]["backgroundPen"] = "none".into();
        hatches[2]["lines"] = serde_json::json!([]);
        hatches[3]["scale"] = "sheet".into();
    });
    edit(&fixture, "cad/surfaces.json", |json| {
        let surfaces = json["entries"].as_array_mut().unwrap();
        surfaces[0]["color"] = "#abc".into();
        surfaces[1]["texture"] = "beton.jpg".into();
        surfaces[2]["textureSize"] = serde_json::json!([1.0]);
        surfaces[3]["roughness"] = 1.5.into();
    });
    edit(&fixture, "cad/building-materials.json", |json| {
        let materials = json["entries"].as_array_mut().unwrap();
        materials[0]["priority"] = 1000.into();
        materials[1]["physical"] = serde_json::json!({ "density": -1.0 });
        materials[2]["cutForegroundPen"] = "1".into();
    });
    edit(&fixture, "cad/assemblies.json", |json| {
        let assemblies = json["entries"].as_array_mut().unwrap();
        assemblies[0]["layers"][1]["thickness"] = 0.into();
        assemblies[0]["layers"][2]["kind"] = "nein".into();
        assemblies[1]["layers"] = serde_json::json!([]);
    });

    assert_eq!(
        error_messages(&fixture),
        [
            "Layer layer-001 visible must be true or false",
            "Layer entries in cad/layers.json must contain stable id fields",
            "Pen Set pen-set-001 pen number 1 is used twice",
            "Pen Set pen-set-001 pen 3 color must be #rrggbb",
            "Pen Set pen-set-001 pen 4 width must be a number greater than zero",
            "Pen Set pen-set-001 pen number must be an integer from 1 to 255",
            "Pen Set pen-set-001 lacks pen numbers 2, 5 (every Pen Set has the pens 1 to 255)",
            "Hatch Pattern hatch-001 kind must be solid or lines",
            "Hatch Pattern hatch-002 backgroundPen must be a pen number or null",
            "Hatch Pattern hatch-002 opacity must be a number from 0 to 100",
            "Hatch Pattern hatch-003 lines must be a non-empty array of line families with angle, spacing greater than zero and offset",
            "Hatch Pattern hatch-004 scale must be paper or model",
            "Surface surface-001 color must be #rrggbb",
            "Surface surface-002 texture must be null or builtin:<name>",
            "Surface surface-003 textureSize must be two numbers greater than zero",
            "Surface surface-004 roughness must be a number from 0 to 1",
            "Building Material material-001 priority must be an integer from 0 to 999",
            "Building Material material-002 physical values must be numbers of at least 0",
            "Building Material material-003 cutForegroundPen must be a pen number",
            "Assembly assembly-001 layer 2 thickness must be a number greater than zero",
            "Assembly assembly-001 layer 3 kind must be core, other or finish",
            "Assembly assembly-002 layers must contain at least one layer",
        ]
    );
}

#[test]
fn a_layer_with_core_instead_of_kind_is_an_error() {
    let fixture = new_project();
    edit(&fixture, "cad/assemblies.json", |json| {
        let layer = json["entries"][1]["layers"][1].as_object_mut().unwrap();
        layer.remove("kind");
        layer.insert("core".to_string(), true.into());
    });

    assert_eq!(
        error_messages(&fixture),
        ["Assembly assembly-002 layer 2 has core instead of kind (core, other or finish)"]
    );
}

#[test]
fn a_surface_may_name_only_a_supplied_texture_the_kernel_knows() {
    assert_eq!(
        BUILTIN_TEXTURES,
        [
            "beton",
            "ziegel",
            "putz",
            "holz",
            "daemmung",
            "metall",
            "lochblech",
            "gitterrost"
        ]
    );
    let fixture = new_project();
    edit(&fixture, "cad/surfaces.json", |json| {
        let surfaces = json["entries"].as_array_mut().unwrap();
        surfaces[0]["texture"] = "builtin:lochblech".into();
        surfaces[1]["texture"] = "builtin:gitterrost".into();
        surfaces[2]["texture"] = "builtin:marmor".into();
        surfaces[3]["texture"] = "builtin:".into();
    });

    assert_eq!(
        error_messages(&fixture),
        [
            "Surface surface-003 texture builtin:marmor is no supplied texture (beton, ziegel, putz, holz, daemmung, metall, lochblech, gitterrost)",
            "Surface surface-004 texture must be null or builtin:<name>",
        ]
    );
}

#[test]
fn a_layer_shows_as_wireframe_with_wireframe_true_or_false_and_without_it_as_before() {
    let fixture = new_project();
    // The standard set writes no wireframe: a layer without it stays valid (#172).
    assert_eq!(error_messages(&fixture), Vec::<String>::new());

    edit(&fixture, "cad/layers.json", |json| {
        json["entries"][0]["wireframe"] = true.into();
    });
    assert_eq!(error_messages(&fixture), Vec::<String>::new());

    edit(&fixture, "cad/layers.json", |json| {
        json["entries"][0]["wireframe"] = "ja".into();
    });
    assert_eq!(
        error_messages(&fixture),
        ["Layer layer-001 wireframe must be true or false"]
    );
}

#[test]
fn emission_and_texture_alpha_of_a_surface_are_optional_and_checked() {
    let fixture = new_project();
    assert_eq!(
        error_messages(&fixture),
        Vec::<String>::new(),
        "the Surfaces of the standard set have neither"
    );
    edit(&fixture, "cad/surfaces.json", |json| {
        let surfaces = json["entries"].as_array_mut().unwrap();
        surfaces[0]["textureAlpha"] = true.into();
        surfaces[0]["emission"] = serde_json::json!({ "color": "#ffcc00", "strength": 0 });
        surfaces[1]["emission"] = serde_json::json!({ "color": "gelb", "strength": 2.5 });
        surfaces[2]["emission"] = serde_json::json!({ "color": "#ffffff", "strength": -1 });
        surfaces[3]["textureAlpha"] = "ja".into();
        surfaces[4]["emission"] = "hell".into();
    });

    assert_eq!(
        error_messages(&fixture),
        [
            "Surface surface-002 emission.color must be #rrggbb",
            "Surface surface-003 emission.strength must be a number of at least 0",
            "Surface surface-004 textureAlpha must be true or false",
            "Surface surface-005 emission must be an object with color and strength",
        ]
    );
}

#[test]
fn a_cad_error_names_the_entry_as_its_project_entity() {
    let fixture = new_project();
    edit(&fixture, "cad/layers.json", |json| {
        json["entries"][0]["visible"] = "ja".into();
    });

    let report = validate_project(&load_project(fixture.path()).unwrap());

    let diagnostic = report
        .diagnostics_of(ValidationSeverity::Error)
        .next()
        .unwrap();
    assert_eq!(diagnostic.project_entity_id(), Some("layer-001"));
}

#[test]
fn an_id_used_twice_across_cad_files_or_by_another_project_entity_is_an_error() {
    let fixture = new_project();
    edit(&fixture, "cad/surfaces.json", |json| {
        json["entries"][4]["id"] = "layer-001".into();
    });
    edit(&fixture, "cad/assemblies.json", |json| {
        json["entries"][1]["id"] = "storey-ground".into();
    });

    let messages = error_messages(&fixture);

    assert!(
        messages.contains(
            &"Project Entity ID layer-001 is already used by cad/layers.json".to_string()
        ),
        "{messages:?}"
    );
    assert!(
        messages.contains(
            &"Project Entity ID storey-ground is already used by storeys.json".to_string()
        ),
        "{messages:?}"
    );
}

#[test]
fn references_between_cad_attributes_must_resolve_to_an_entry_of_their_kind() {
    let fixture = new_project();
    edit(&fixture, "cad/building-materials.json", |json| {
        json["entries"][0]["cutHatchRef"] = "hatch-999".into();
        json["entries"][1]["surfaceRef"] = "layer-001".into();
    });
    edit(&fixture, "cad/assemblies.json", |json| {
        json["entries"][0]["layers"][1]["materialRef"] = "material-999".into();
    });

    assert_eq!(
        error_messages(&fixture),
        [
            "Building Material material-001 cutHatchRef references missing Hatch Pattern hatch-999",
            "Building Material material-002 surfaceRef references missing Surface layer-001",
            "Assembly assembly-001 layer 2 materialRef references missing Building Material material-999",
        ]
    );
}

#[test]
fn pen_numbers_are_whole_numbers_from_1_to_255() {
    let fixture = new_project();
    edit(&fixture, "cad/building-materials.json", |json| {
        json["entries"][0]["cutForegroundPen"] = 255.into();
    });
    edit(&fixture, "cad/hatch-patterns.json", |json| {
        json["entries"][2]["foregroundPen"] = 42.into();
        json["entries"][2]["backgroundPen"] = 0.into();
    });
    fixture.write(
        "objects/wall-001/object.json",
        wall_record(serde_json::json!({ "height": 2.8, "thickness": 0.24, "cutContourPen": 256 })),
    );

    assert_eq!(
        error_messages(&fixture),
        [
            "Hatch Pattern hatch-003 backgroundPen must be a pen number or null",
            "wall wall-001 parameters.cutContourPen must be a pen number",
        ]
    );
}

#[test]
fn every_pen_set_has_each_pen_from_1_to_255_once_with_a_description_as_text() {
    let fixture = new_project();
    edit(&fixture, "cad/pen-sets.json", |json| {
        let standard = json["entries"][0]["pens"].as_array_mut().unwrap();
        standard.retain(|pen| ![42, 100, 101, 102].contains(&pen["number"].as_u64().unwrap()));
        json["entries"][1]["pens"][2]["description"] = 5.into();
        let draft = json["entries"][2]["pens"].as_array_mut().unwrap();
        draft.push(serde_json::json!({ "number": 7, "color": "#000000", "width": 0.25 }));
        draft.push(serde_json::json!({ "number": 256, "color": "#000000", "width": 0.25 }));
    });
    // Pen 42 is missing in the first Pen Set, but a pen number only needs to be 1–255.
    edit(&fixture, "cad/building-materials.json", |json| {
        json["entries"][0]["cutForegroundPen"] = 42.into();
    });

    assert_eq!(
        error_messages(&fixture),
        [
            "Pen Set pen-set-001 lacks pen numbers 42, 100-102 (every Pen Set has the pens 1 to 255)",
            "Pen Set pen-set-002 pen 3 description must be a string",
            "Pen Set pen-set-003 pen number 7 is used twice",
            "Pen Set pen-set-003 pen number must be an integer from 1 to 255",
        ]
    );
}

#[test]
fn a_project_with_pen_sets_keeps_at_least_one() {
    let fixture = new_project();
    edit(&fixture, "cad/pen-sets.json", |json| {
        json["entries"] = serde_json::json!([]);
    });

    assert_eq!(
        errors(fixture.path()),
        [(
            "cad/pen-sets.json".to_string(),
            "cad/pen-sets.json must contain at least one Pen Set".to_string()
        )]
    );
}

#[test]
fn material_and_assembly_of_a_wall_must_resolve() {
    let fixture = new_project();
    fixture.write(
        "objects/wall-001/object.json",
        wall_record(serde_json::json!({ "height": 2.8, "assemblyRef": "assembly-999" })),
    );
    fixture.write(
        "objects/wall-002/object.json",
        wall_record(serde_json::json!({
            "height": 2.8, "thickness": 0.24, "materialRef": "assembly-001"
        }))
        .replace("wall-001", "wall-002"),
    );

    assert_eq!(
        error_messages(&fixture),
        [
            "wall wall-001 parameters.assemblyRef references missing Assembly assembly-999",
            "wall wall-002 parameters.materialRef references missing Building Material assembly-001",
        ]
    );

    fixture.write(
        "objects/wall-001/object.json",
        wall_record(serde_json::json!({ "height": 2.8, "assemblyRef": "assembly-001" })),
    );
    fixture.write(
        "objects/wall-002/object.json",
        wall_record(serde_json::json!({
            "height": 2.8, "thickness": 0.24, "materialRef": "material-002"
        }))
        .replace("wall-001", "wall-002"),
    );
    assert_eq!(error_messages(&fixture), Vec::<String>::new());
}

#[test]
fn every_3d_object_needs_a_layer_ref_that_names_a_layer() {
    let fixture = new_project();
    let without_layer = wall_record(serde_json::json!({ "height": 2.8, "thickness": 0.24 }))
        .replace("  \"layerRef\": \"layer-001\",\n", "");
    fixture.write("objects/wall-001/object.json", without_layer);
    fixture.write(
        "objects/wall-002/object.json",
        wall_record(serde_json::json!({ "height": 2.8, "thickness": 0.24 }))
            .replace("wall-001", "wall-002")
            .replace(
                "\"layerRef\": \"layer-001\"",
                "\"layerRef\": \"material-001\"",
            ),
    );
    fixture.write(
        "objects/wall-002/window-001.json",
        r#"{
  "id": "window-001",
  "recordSchemaVersion": 1,
  "type": "window",
  "role": "subblock",
  "name": "Fenster",
  "references": { "hostRef": "wall-002" },
  "placement": { "coordinateFrame": "host" },
  "parameters": {
    "opening": { "centerDistanceAlongHost": 2.0, "width": 1.0, "height": 1.2 },
    "sillHeight": 0.9
  }
}
"#,
    );

    assert_eq!(
        errors(fixture.path()),
        [
            (
                "objects/wall-001/object.json".to_string(),
                "3D Object wall-001 must declare layerRef".to_string()
            ),
            (
                "objects/wall-002/object.json".to_string(),
                "3D Object wall-002 layerRef references missing Layer material-001".to_string()
            ),
            (
                "objects/wall-002/window-001.json".to_string(),
                "3D Object window-001 must declare layerRef".to_string()
            ),
        ]
    );
}
