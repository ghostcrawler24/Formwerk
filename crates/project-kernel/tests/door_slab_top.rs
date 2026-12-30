//! Schwelle der Tür ab Oberkante der Decke (#348): with `heightReference` `slabTop` the
//! threshold of a door is measured from the top of the slab below it, the one of its Storey
//! whose outline holds the centre of the opening in plan and whose top there (with its slope)
//! lies nearest the foot of the wall; without one from the foot of the wall. The slab is not
//! stored: it stands in the cache key of the door and of its wall, at Seam A (ADR 0001).

use std::collections::BTreeMap;
use std::path::PathBuf;

use project_kernel::{
    ChangeOutcome, ChangeStatus, NewDoor, OpeningAnchor, ParameterSetting, ParameterValue,
    ProjectChange, ValidationSeverity, WallSide, apply_change, derive_opening_parameters,
    derive_wall_parameters, load_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the CAD Attributes of the fixture `valid-thickness-rules` and the
/// Layers `layer-001` (group 1) and `layer-none` (group 0), the wall `wall-001` of 0.24 m
/// plaster from (0.5, 1) to (3.5, 1) at z = 0, 2.8 m high on the ground Storey, and two slabs
/// of the Assembly „Bodenplatte“ (0.25 m of concrete) whose top lies at 0.1 m: `slab-001`
/// 4 × 3 m from (0, 0), below the wall, and `slab-002` 10 m away.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    for kind in [
        "pen-sets",
        "hatch-patterns",
        "surfaces",
        "building-materials",
        "assemblies",
    ] {
        let path = format!("cad/{kind}.json");
        let text = std::fs::read_to_string(fixture_path().join(&path))
            .expect("fixture file should be readable");
        fixture.write(&path, text);
    }
    write_json(
        &fixture,
        "cad/layers.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [
                { "id": "layer-001", "name": "Wand", "visible": true },
                { "id": "layer-none", "name": "Möbel", "visible": true, "intersectionGroup": 0 }
            ]
        }),
    );
    write_json(
        &fixture,
        "objects/wall-001/object.json",
        json!({
            "id": "wall-001",
            "recordSchemaVersion": 1,
            "type": "wall",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": {
                "coordinateFrame": "project",
                "axis": [[0.5, 1.0, 0.0], [3.5, 1.0, 0.0]]
            },
            "parameters": {
                "height": 2.8,
                "thickness": 0.24,
                "materialRef": "material-white-plaster"
            }
        }),
    );
    write_slab(&fixture, "slab-001", 0.0, json!({}));
    write_slab(&fixture, "slab-002", 10.0, json!({}));
    fixture
}

fn fixture_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-thickness-rules")
}

fn write_json(fixture: &ProjectFixture, path: &str, value: Value) {
    fixture.write(path, serde_json::to_string_pretty(&value).unwrap());
}

/// The slab `id` of the Assembly „Bodenplatte“ on the Layer `layer-001`, 4 × 3 m from
/// (`x`, 0), its Reference Side at the bottom 0.15 m below the Storey, so that its top lies
/// at 0.1 m, with the parameters `extra` over these.
fn write_slab(fixture: &ProjectFixture, id: &str, x: f64, extra: Value) {
    let outline: Vec<Value> = [[x, 0.0], [x + 4.0, 0.0], [x + 4.0, 3.0], [x, 3.0]]
        .iter()
        .map(|point| json!({ "point": point, "bulge": 0.0 }))
        .collect();
    let mut parameters = json!({
        "assemblyRef": "assembly-floor-slab",
        "referenceSide": "bottom",
        "baseOffset": -0.15
    });
    for (key, value) in extra.as_object().unwrap() {
        parameters[key] = value.clone();
    }
    write_json(
        fixture,
        &format!("objects/{id}/object.json"),
        json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": "slab",
            "role": "block",
            "layerRef": "layer-001",
            "references": { "baseStorey": "storey-ground" },
            "placement": { "coordinateFrame": "project", "outline": outline },
            "parameters": parameters
        }),
    );
}

/// The Assembly „Bodenplatte“ 0.3 m thick instead of 0.25.
fn thicker_floor_slab(fixture: &ProjectFixture) {
    let assemblies = std::fs::read_to_string(fixture_path().join("cad/assemblies.json")).unwrap();
    let from = r#""thickness": 0.25, "kind""#;
    assert_eq!(assemblies.matches(from).count(), 1);
    fixture.write(
        "cad/assemblies.json",
        assemblies.replace(from, r#""thickness": 0.3, "kind""#),
    );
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

/// „Tür anlegen“ in `wall-001` with its centre 1.5 m along it, at (2, 1) in plan, 0.9 × 2.1 m,
/// with `parameters` over these.
fn create_door(fixture: &ProjectFixture, parameters: Vec<ParameterSetting>) -> ChangeOutcome {
    let mut settings = vec![
        ParameterSetting::number("width", 0.9),
        ParameterSetting::number("height", 2.1),
    ];
    settings.extend(parameters);
    accepted(
        fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 1.5,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: settings,
        }),
    )
}

/// The height of the bottom of `door-001` above the foot of its wall.
fn threshold(fixture: &ProjectFixture) -> f64 {
    let snapshot = load_project(fixture.path()).unwrap();
    derive_opening_parameters(&snapshot)
        .into_iter()
        .find(|opening| opening.entity_id() == "door-001")
        .expect("the door has typed parameters")
        .bottom()
}

fn assert_near(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{actual} instead of {expected}"
    );
}

/// The cache keys of the door `door-001` and of the wall `wall-001` of `fixture`.
fn cache_keys(fixture: &ProjectFixture) -> BTreeMap<&'static str, String> {
    let snapshot = load_project(fixture.path()).unwrap();
    let door = derive_opening_parameters(&snapshot)
        .into_iter()
        .find(|opening| opening.entity_id() == "door-001")
        .unwrap();
    let wall = derive_wall_parameters(&snapshot)
        .into_iter()
        .find(|wall| wall.entity_id() == "wall-001")
        .unwrap();
    BTreeMap::from([
        ("door", door.metadata().cache_key().to_string()),
        ("wall", wall.metadata().cache_key().to_string()),
    ])
}

#[test]
fn a_new_door_measures_its_threshold_from_the_top_of_the_slab_below_it() {
    let fixture = project();

    let outcome = create_door(
        &fixture,
        vec![ParameterSetting::number("thresholdHeight", 0.02)],
    );

    assert!(
        outcome
            .report()
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.severity() != ValidationSeverity::Error),
        "{:?}",
        outcome.report().diagnostics()
    );
    let record: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("objects/wall-001/door-001.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(record["parameters"]["heightReference"], json!("slabTop"));
    assert_near(threshold(&fixture), 0.12);
}

#[test]
fn a_sloped_slab_gives_its_top_at_the_centre_of_the_door() {
    let fixture = project();
    // Falling 2 % from x = 0 towards +x: at the centre of the door, x = 2, 4 cm lower.
    write_slab(
        &fixture,
        "slab-001",
        0.0,
        json!({ "slopes": [{ "start": [0.0, 1.5], "direction": [1.0, 0.0], "slope": 0.02 }] }),
    );

    create_door(&fixture, Vec::new());

    assert_near(threshold(&fixture), 0.06);
}

#[test]
fn without_a_slab_below_it_the_threshold_is_measured_from_the_foot_of_the_wall() {
    let fixture = project();
    write_slab(&fixture, "slab-001", 2.5, json!({}));

    create_door(
        &fixture,
        vec![ParameterSetting::number("thresholdHeight", 0.02)],
    );

    assert_near(threshold(&fixture), 0.02);
}

#[test]
fn of_two_slabs_below_the_door_the_one_whose_top_lies_nearest_the_foot_of_the_wall_counts() {
    let fixture = project();
    // A second slab below, its top 0.6 m below the foot of the wall.
    write_slab(&fixture, "slab-003", 0.0, json!({ "baseOffset": -0.85 }));

    create_door(&fixture, Vec::new());

    assert_near(threshold(&fixture), 0.1);
}

/// `slab-001` with the outline through `points`, each with the bulge of the piece after it.
fn reshape_slab(fixture: &ProjectFixture, points: &[([f64; 2], f64)]) {
    let path = "objects/slab-001/object.json";
    let text = std::fs::read_to_string(fixture.path().join(path)).unwrap();
    let mut slab: Value = serde_json::from_str(&text).unwrap();
    slab["placement"]["outline"] = points
        .iter()
        .map(|(point, bulge)| json!({ "point": point, "bulge": bulge }))
        .collect();
    write_json(fixture, path, slab);
}

#[test]
fn a_slab_counts_where_only_its_arc_reaches_the_door() {
    let fixture = project();
    create_door(&fixture, vec![]);
    let up_to_the_wall = |bulge| {
        [
            ([0.0, -3.0], 0.0),
            ([4.0, -3.0], 0.0),
            ([4.0, 0.0], bulge),
            ([0.0, 0.0], 0.0),
        ]
    };

    // The corners end 1 m before the door at (2, 1), the half circle over them reaches y = 2.
    reshape_slab(&fixture, &up_to_the_wall(1.0));
    assert_near(threshold(&fixture), 0.1);

    reshape_slab(&fixture, &up_to_the_wall(0.0));
    assert_near(threshold(&fixture), 0.0);
}

#[test]
fn a_slab_counts_where_the_centre_of_the_door_lies_on_its_edge() {
    let fixture = project();
    create_door(&fixture, vec![]);
    let up_to = |y: f64| {
        [
            ([0.0, -3.0], 0.0),
            ([4.0, -3.0], 0.0),
            ([4.0, y], 0.0),
            ([0.0, y], 0.0),
        ]
    };

    reshape_slab(&fixture, &up_to(1.0));
    assert_near(threshold(&fixture), 0.1);

    reshape_slab(&fixture, &up_to(0.999));
    assert_near(threshold(&fixture), 0.0);
}

#[test]
fn a_slab_over_the_room_does_not_count_and_the_door_stands_on_the_slab_below_it() {
    let fixture = project();
    // A slab over the room, drawn before the door: its bottom on the top of the wall.
    write_slab(&fixture, "slab-003", 0.0, json!({ "baseOffset": 2.8 }));

    create_door(&fixture, Vec::new());

    assert_near(threshold(&fixture), 0.1);
}

#[test]
fn without_a_slab_below_it_a_slab_over_the_room_does_not_count_either() {
    let fixture = project();
    write_slab(&fixture, "slab-001", 2.5, json!({}));
    // The only slab at the door lies over the room, its top 3.05 m above the foot of the
    // wall of 2.8 m.
    write_slab(&fixture, "slab-003", 0.0, json!({ "baseOffset": 2.8 }));

    create_door(
        &fixture,
        vec![ParameterSetting::number("thresholdHeight", 0.02)],
    );

    assert_near(threshold(&fixture), 0.02);
}

#[test]
fn changing_the_build_up_of_the_slab_below_moves_the_door() {
    let fixture = project();
    create_door(&fixture, Vec::new());
    assert_near(threshold(&fixture), 0.1);

    // 5 cm more concrete on the same bottom.
    thicker_floor_slab(&fixture);

    assert_near(threshold(&fixture), 0.15);
}

#[test]
fn the_cache_key_of_the_door_follows_the_slab_below_it_and_not_another_slab() {
    let fixture = project();
    create_door(&fixture, Vec::new());
    let original = cache_keys(&fixture);

    // The far slab gets thicker.
    write_slab(&fixture, "slab-002", 10.0, json!({ "thickness": 0.3 }));
    let far_changed = cache_keys(&fixture);
    // The slab below the door is raised by 1 cm.
    write_slab(&fixture, "slab-001", 0.0, json!({ "baseOffset": -0.14 }));
    let below_changed = cache_keys(&fixture);

    assert_eq!(far_changed["door"], original["door"]);
    assert_ne!(below_changed["door"], far_changed["door"]);
}

#[test]
fn the_cache_key_of_the_wall_follows_the_slab_below_its_door_where_they_do_not_meet() {
    let fixture = project();
    // On the Layer of intersection group 0 the slab does not meet the wall.
    let on_layer_none = |fixture: &ProjectFixture, offset: f64| {
        write_slab(fixture, "slab-001", 0.0, json!({ "baseOffset": offset }));
        let path = fixture.path().join("objects/slab-001/object.json");
        let mut record: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        record["layerRef"] = json!("layer-none");
        write_json(fixture, "objects/slab-001/object.json", record);
    };
    on_layer_none(&fixture, -0.15);
    create_door(&fixture, Vec::new());
    let snapshot = load_project(fixture.path()).unwrap();
    assert!(
        derive_wall_parameters(&snapshot)[0]
            .intersected_slabs()
            .is_empty()
    );
    let original = cache_keys(&fixture);

    on_layer_none(&fixture, -0.14);

    assert_near(threshold(&fixture), 0.11);
    assert_ne!(cache_keys(&fixture)["wall"], original["wall"]);
}

#[test]
fn a_door_measured_from_the_wall_base_ignores_the_slab_below_it() {
    let fixture = project();

    create_door(
        &fixture,
        vec![ParameterSetting {
            key: "heightReference".to_string(),
            value: Some(ParameterValue::Text("wallBase".to_string())),
        }],
    );

    assert_near(threshold(&fixture), 0.0);
}

#[test]
fn fitting_a_door_into_its_wall_writes_the_threshold_from_the_top_of_the_slab() {
    let fixture = project();
    // Bottom at 0.1 + 0.9 = 1.0 m, top at 3.1 m: 0.3 m beyond the wall of 2.8 m. No change
    // makes that since #352, so the door is made to fit and then edited by hand.
    create_door(
        &fixture,
        vec![ParameterSetting::number("thresholdHeight", 0.1)],
    );
    let door_path = fixture.path().join("objects/wall-001/door-001.json");
    let mut door: Value =
        serde_json::from_str(&std::fs::read_to_string(&door_path).unwrap()).unwrap();
    door["parameters"]["thresholdHeight"] = json!(0.9);
    std::fs::write(&door_path, serde_json::to_string_pretty(&door).unwrap()).unwrap();
    assert_near(threshold(&fixture), 1.0);

    accepted(
        &fixture,
        ProjectChange::FitOpenings(vec!["door-001".to_string()]),
    );

    // Shifted down to a bottom of 0.7 m: 0.6 m over the slab, the height stays.
    assert_near(threshold(&fixture), 0.7);
    let record: Value = serde_json::from_str(
        &std::fs::read_to_string(fixture.path().join("objects/wall-001/door-001.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(record["parameters"]["heightReference"], json!("slabTop"));
    assert_near(
        record["parameters"]["thresholdHeight"].as_f64().unwrap(),
        0.6,
    );
    assert_near(
        record["parameters"]["opening"]["height"].as_f64().unwrap(),
        2.1,
    );
}
