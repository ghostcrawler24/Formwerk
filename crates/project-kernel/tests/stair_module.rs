//! The stair (`stair`, #603) at Seam A (ADR 0001) and at the seam Component Module (ADR 0010):
//! the project `valid-stair` opens without a finding, and the module gives the risers, the
//! Kennwerte, the bounding box, the quantities and the cache key of its stair, reads and writes
//! its fields and finds it by criteria. The layout itself is tested in `stair_layout.rs`, its
//! Validation Errors in `validation_stairs.rs`.

use std::path::Path;

use project_kernel::{
    ChangeStatus, ComponentKind, Criterion, DerivedModel, ParameterSetting, ParameterValue,
    ProjectChange, ProjectSnapshot, StairConstruction, StairFace, StairPart, StairSides,
    apply_change, cad_attribute_usages, component_module, criterion_fields, derive_project_outputs,
    derive_stair_parameters, load_project, object_parameters, parameter_list, select_by_criteria,
    tool_standard_values, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");
const STOREYS: &str = include_str!("../../../fixtures/valid-stair/storeys.json");

/// The project `valid-stair`: `stair-001` from the ground storey up 2.8 m.
fn valid_stair() -> ProjectSnapshot {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-stair");
    load_project(folder).expect("fixture should load")
}

/// The project of `valid-stair` with the upper storey `height` above the ground and the record
/// of the stair as `change` leaves it, in a folder of its own.
fn stair_project(height: f64, change: impl FnOnce(&mut Value)) -> ProjectFixture {
    let mut stair: Value = serde_json::from_str(STAIR).unwrap();
    change(&mut stair);
    let mut storeys: Value = serde_json::from_str(STOREYS).unwrap();
    storeys["storeys"][1]["elevation"] = json!(height);
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", storeys.to_string());
    fixture.write("objects/stair-001/object.json", stair.to_string());
    fixture
}

fn load(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).expect("the project loads")
}

/// The value of the parameter `key` of `stair-001`.
fn value(snapshot: &ProjectSnapshot, key: &str) -> Option<ParameterValue> {
    object_parameters(snapshot, "stair-001")
        .expect("the stair has parameters")
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("no parameter {key}"))
        .value
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

fn text(text: &str) -> Option<ParameterValue> {
    Some(ParameterValue::Text(text.to_string()))
}

fn setting(key: &str, value: Option<ParameterValue>) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value,
    }
}

/// „Einstellungen ändern“ of `stair-001` in `fixture`.
fn change(fixture: &ProjectFixture, settings: Vec<ParameterSetting>) -> Result<Value, String> {
    let change = ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["stair-001".to_string()],
        settings,
    };
    let outcome = apply_change(fixture.path(), &change).map_err(|error| error.to_string())?;
    if outcome.status() != ChangeStatus::Accepted {
        return Err(format!("{:?}", outcome.report().diagnostics()));
    }
    let snapshot = load(fixture);
    let object = snapshot.first_object("stair-001").unwrap();
    let record = snapshot.record(object.record_path()).unwrap();
    Ok(record.json().unwrap().clone())
}

#[test]
fn the_project_with_a_stair_opens_without_a_finding() {
    let snapshot = valid_stair();

    let object = snapshot.first_object("stair-001").expect("the stair");
    assert_eq!(object.kind().display_name(), "Treppe");
    let diagnostics = validate_project(&snapshot).diagnostics().to_vec();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn the_risers_follow_the_height_of_the_storeys() {
    let at = |height: f64| {
        let snapshot = load(&stair_project(height, |_| {}));
        let model = DerivedModel::of(&snapshot);
        let key = model.stair("stair-001").unwrap().metadata().cache_key();
        (
            [
                "totalHeight",
                "riserCount",
                "riserHeight",
                "going",
                "runLength",
            ]
            .map(|key| value(&snapshot, key)),
            key.to_string(),
        )
    };
    let (low, low_key) = at(2.8);
    let (high, high_key) = at(3.4);

    assert_eq!(low, [2.8, 16.0, 0.175, 0.28, 4.2].map(number));
    // 3.4 / 0.175 = 19.4; 19 treads on 4.2 m.
    assert_eq!(high, [3.4, 20.0, 0.17, 0.221052632, 4.2].map(number));
    assert_ne!(low_key, high_key);
}

#[test]
fn the_offsets_of_both_storeys_count_to_the_height() {
    let snapshot = load(&stair_project(2.8, |stair| {
        stair["parameters"]["baseOffset"] = json!(0.1);
        stair["parameters"]["topOffset"] = json!(-0.2);
    }));

    assert_eq!(value(&snapshot, "totalHeight"), number(2.5));
    let outputs = derive_project_outputs(&snapshot);
    let bounds = outputs.bounding_geometry()[0].bounding_box();
    // From the nosing of the first tread, 3 cm before the Antritt (#605).
    assert_eq!(bounds.min(), &[0.97, 1.5, 0.1]);
    assert_eq!(bounds.max(), &[5.2, 2.5, 2.6]);
}

#[test]
fn the_quantities_name_risers_length_of_the_runs_and_area_of_the_treads() {
    let quantities = |snapshot: &ProjectSnapshot| {
        let outputs = derive_project_outputs(snapshot);
        let summary = &outputs.quantity_summaries()[0];
        [
            "count",
            "riserCount",
            "runLength",
            "treadArea",
            "landingArea",
            "height",
        ]
        .map(|name| summary.quantity(name).unwrap())
    };
    assert_eq!(quantities(&valid_stair()), [1.0, 16.0, 4.2, 4.2, 0.0, 2.8]);
    // 1.2 m wide round a corner: 0.6 m of either piece is landing, the runs keep 2 m each.
    let corner = load(&stair_project(2.8, |stair| {
        stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [2.6, 0.0], [2.6, 2.6]]);
        stair["parameters"]["width"] = json!(1.2);
    }));
    assert_eq!(quantities(&corner), [1.0, 16.0, 4.0, 4.8, 1.44, 2.8]);
}

#[test]
fn the_volume_is_that_of_steps_landings_and_waist() {
    let volume = |snapshot: &ProjectSnapshot| {
        derive_project_outputs(snapshot).quantity_summaries()[0].quantity("volume")
    };
    // 15 treads of 0.31 × 0.04 m, 14 of them 2 cm further under the next riser board, make
    // 0.1972 m³; 15 boards of 0.135 × 0.02 m and the last one of 0.175 × 0.02 m make 0.044 m³.
    // The raw steps from x = 0.02 to 4.2 m enclose 5.6603 m² with the floor, less the triangle
    // under the soffit, 2.360235 m high at its slope of 0.625, 4.456569 m²: 1.203731 m³.
    assert_eq!(volume(&valid_stair()), Some(1.444931));
    // Two such runs of 7 treads and a landing of 1 × 1 × 0.2 m. The waist of the first runs on
    // under the landing, that of the second begins at the height of its underside.
    let corner = |parameters: Value| {
        load(&stair_project(2.8, |stair| {
            stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
            for (key, value) in parameters.as_object().unwrap() {
                stair["parameters"][key] = value.clone();
            }
        }))
    };
    assert_eq!(volume(&corner(json!({}))), Some(1.587731));
}

#[test]
fn a_handrail_adds_its_volume_and_stands_above_the_upper_floor() {
    let derived = |line: Value, handrail: Value| {
        let snapshot = load(&stair_project(2.8, |stair| {
            stair["placement"]["walkingLine"] = line;
            stair["parameters"]["handrail"] = handrail;
        }));
        let outputs = derive_project_outputs(&snapshot);
        let volume = outputs.quantity_summaries()[0].quantity("volume");
        let bounds = outputs.bounding_geometry()[0].bounding_box();
        (volume.unwrap(), *bounds.min(), *bounds.max())
    };
    let straight = json!([[1.0, 2.0], [5.2, 2.0]]);
    // A tube of 0.042 m has 0.00138544 m² of section. From the nosing 3 cm before the Antritt to
    // the Austritt it is 4.23 × √(1 + 0.625²) = 4.988217 m long: 0.006911 m³ on either side.
    // Its upper edge ends 0.9 m above the front edges, 0.03 × 0.625 m above the upper floor.
    assert_eq!(
        derived(straight.clone(), json!({ "enabled": true })),
        (1.458753, [0.97, 1.5, 0.0], [5.2, 2.5, 3.71875])
    );
    for side in ["left", "right"] {
        let (volume, ..) = derived(straight.clone(), json!({ "enabled": true, "side": side }));
        assert_eq!(volume, 1.451842, "{side}");
    }
    // The other values of a handrail that is off count for nothing.
    assert_eq!(
        derived(straight, json!({ "enabled": false, "height": 1.0 })),
        (1.444931, [0.97, 1.5, 0.0], [5.2, 2.5, 2.8])
    );
    // Round a corner to the left. The axis of either rail bends 0.021 × (√(1 + 0.625²) - 1) /
    // 0.625 = 0.006023 m after the nosing. The right one: 1.966023 m of run, 0.952977 m and
    // 0.625023 m level round the outer corner, 2.263977 m of run. The left one: 1.966023 m of
    // run, 0.094977 m level to the inner corner, 0.145611 m upright, 2.031 m of run. The runs
    // times 1.179248, both together 11.520285 m.
    let corner = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
    let (volume, ..) = derived(corner, json!({ "enabled": true }));
    assert_eq!(volume, 1.603692);
}

/// The sum over no landing is -0 in Rust, and the list showed „-0,00 m²“.
#[test]
fn a_stair_without_a_landing_has_a_landing_area_of_plain_zero() {
    let outputs = derive_project_outputs(&load(&stair_project(2.8, |_| {})));
    let area = outputs.quantity_summaries()[0].quantity("landingArea");
    assert_eq!(
        area.map(|area| (area, area.is_sign_positive())),
        Some((0.0, true))
    );
}

#[test]
fn the_quantities_of_a_stair_with_stringers_are_those_of_the_steps_between_them() {
    let quantities = |stringer: Value| {
        let snapshot = load(&stair_project(2.8, |stair| {
            stair["parameters"]["construction"] = json!("stringer");
            stair["parameters"]["stringer"] = stringer;
        }));
        let outputs = derive_project_outputs(&snapshot);
        let summary = &outputs.quantity_summaries()[0];
        ["runLength", "treadArea", "volume"].map(|name| summary.quantity(name).unwrap())
    };
    // Treads and boards of a run 1 m wide have 0.2412 m³. A stringer upright from x = -0.03 to
    // 4.2 m: its upper edge rises by 0.625 from 0.228762 to 2.872512 m and encloses 6.559195 m²
    // with the floor, less 0.004206 m² above the upper floor and less the triangle under its
    // lower edge, 2.518738 m high, 5.075232 m²: 1.479756 m², 0.05 m thick.
    assert_eq!(quantities(json!({})), [4.2, 3.78, 0.365056]);
    for side in ["left", "right"] {
        assert_eq!(quantities(json!({ "side": side })), [4.2, 3.99, 0.303128]);
    }
    // A landing of 1 × 1 m with 5 cm less all round, but open to both runs.
    let corner = load(&stair_project(2.8, |stair| {
        stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
        stair["parameters"]["construction"] = json!("stringer");
    }));
    let outputs = derive_project_outputs(&corner);
    let area = outputs.quantity_summaries()[0].quantity("landingArea");
    assert_eq!(area, Some(0.9));
}

/// Low stringers begin after a landing above it. At the inner edge the left one stands on the
/// landing with a foot, so that its post and the first riser board do not touch in a line only.
#[test]
fn a_low_stringer_stands_on_the_landing_it_leaves() {
    let snapshot = load(&stair_project(2.8, |stair| {
        stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
        stair["parameters"]["construction"] = json!("stringer");
        stair["parameters"]["stringer"] = json!({ "height": 0.1, "thickness": 0.02 });
    }));
    let stairs = derive_stair_parameters(&snapshot);
    let parts = stairs[0].parts();
    let second_run: Vec<Vec<[f64; 2]>> = parts
        .iter()
        .filter_map(|part| match part {
            StairPart::Section(section)
                if section.sides == StairFace::StringerLeft && section.origin[1] > 0.4 =>
            {
                Some(section.corners.iter().map(|&(corner, _)| corner).collect())
            }
            _ => None,
        })
        .collect();

    let [corners] = &second_run[..] else {
        panic!("one left stringer along the second run: {second_run:?}");
    };
    // The landing lies at 1.4 m, the lower edge of the stringer rises by 0.625 from 1.411663 m.
    let expected = [[0.0, 1.4], [0.02, 1.4], [0.02, 1.424163]];
    for (corner, expected) in corners.iter().zip(expected) {
        assert!(
            (corner[0] - expected[0]).abs() < 1e-6 && (corner[1] - expected[1]).abs() < 1e-6,
            "{corners:?} should begin with {expected:?}"
        );
    }
}

#[test]
fn the_kennwerte_name_storeys_walking_line_and_riser_ratio() {
    let snapshot = valid_stair();
    let object = snapshot.first_object("stair-001").unwrap();
    let json = snapshot
        .record(object.record_path())
        .and_then(|record| record.json())
        .unwrap();
    let values = component_module(object.kind())
        .unwrap()
        .key_values(&snapshot, json);

    let values: serde_json::Map<String, Value> = values
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
    assert_eq!(
        Value::Object(values),
        json!({
            "baseStorey": "storey-ground",
            "topStorey": "storey-upper",
            "walkingLine": [[1.0, 2.0], [5.2, 2.0]],
            "walkingLineSide": "center",
            "form": "landing",
            "construction": "solid",
            "width": 1.0,
            "totalHeight": 2.8,
            "riserCount": 16,
            "riserHeight": 0.175,
            "going": 0.28,
            "runLength": 4.2,
            "landings": 0,
            "cutContourPen": 1
        })
    );
}

#[test]
fn criteria_find_the_stair_by_its_kind_and_its_height() {
    let snapshot = valid_stair();
    let hits = |field: &str, operator: &str, value: Value| {
        let criterion = Criterion {
            field: field.to_string(),
            operator: operator.to_string(),
            value,
        };
        select_by_criteria(&snapshot, &[criterion], None).unwrap()
    };
    assert_eq!(hits("type", "is", json!("stair")), ["stair-001"]);
    let above = |height: f64| hits("height", "greaterThan", json!(height));
    assert_eq!(above(2.7), ["stair-001"]);
    assert!(above(2.9).is_empty());
    assert_eq!(
        criterion_fields([&ComponentKind::Stair]),
        [
            "type",
            "layer",
            "buildingMaterial",
            "storey",
            "height",
            "name",
            "renovationStatus",
            "block",
            "id",
            "insideArea",
            "touchesArea"
        ]
    );
}

/// A U with a half landing: runs from x 0 to 2.5 at y -0.5 to 0.5 and at y 1 to 2, the landing
/// from x 2.5 to 3.5, and the eye between the runs.
#[test]
fn criteria_find_the_stair_by_where_its_runs_and_landings_lie() {
    let fixture = stair_project(2.8, |stair| {
        stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [3.0, 0.0], [3.0, 1.5], [0.0, 1.5]]);
    });
    let snapshot = load(&fixture);
    let hit = |field: &str, area: Value| {
        let criterion = Criterion {
            field: field.to_string(),
            operator: "is".to_string(),
            value: area,
        };
        !select_by_criteria(&snapshot, &[criterion], None)
            .unwrap()
            .is_empty()
    };

    assert!(!hit("touchesArea", json!([[0.5, 0.6], [2.0, 0.9]])), "eye");
    assert!(hit("touchesArea", json!([[0.5, 0.4], [2.0, 0.9]])), "run");
    assert!(
        hit("touchesArea", json!([[3.2, 0.6], [3.4, 0.9]])),
        "landing"
    );
    // With the nosing of the first tread, 0.03 m before its riser.
    assert!(hit("insideArea", json!([[-0.03, -0.5], [3.5, 2.0]])));
    assert!(!hit("insideArea", json!([[-0.02, -0.5], [3.5, 2.0]])));
    assert!(!hit("insideArea", json!([[-0.03, -0.5], [3.4, 2.0]])));
}

#[test]
fn a_new_stair_starts_with_the_usual_values_of_a_dwelling() {
    let snapshot = valid_stair();
    let values = tool_standard_values(&snapshot, "stair").expect("a stair has a list");
    let of = |key: &str| {
        values
            .iter()
            .find(|setting| setting.key == key)
            .unwrap_or_else(|| panic!("no standard value of {key}"))
            .value
            .clone()
    };
    for (key, value) in [
        ("width", 1.0),
        ("targetRiser", 0.175),
        ("stepRule", 0.63),
        ("waist.thickness", 0.18),
        ("stringer.height", 0.3),
        ("stringer.thickness", 0.05),
        ("tread.thickness", 0.04),
        ("tread.nosing", 0.03),
        ("riser.thickness", 0.02),
        ("landing.thickness", 0.2),
        ("handrail.height", 0.9),
        ("handrail.wallOffset", 0.05),
    ] {
        assert_eq!(of(key), number(value), "{key}");
    }
    assert_eq!(of("form"), text("landing"));
    assert_eq!(of("riserMode"), text("targetRiser"));
    assert_eq!(of("construction"), text("solid"));
    assert_eq!(of("riser.closed"), Some(ParameterValue::Switch(true)));
    assert_eq!(of("handrail.enabled"), Some(ParameterValue::Switch(false)));
    assert_eq!(of("landing.length"), None);
    assert_eq!(of("layerRef"), text("layer-001"));
    // Computed values are no presets.
    assert!(values.iter().all(|setting| setting.key != "riserCount"));
}

#[test]
fn every_value_of_the_record_is_written_where_the_module_says() {
    let fixture = stair_project(2.8, |_| {});
    let json = change(
        &fixture,
        vec![
            setting("width", number(1.2)),
            setting("construction", text("stringer")),
            setting("stringer.side", text("left")),
            setting("stringer.height", number(0.28)),
            setting("riserMode", text("stepRule")),
            setting("stepRule", number(0.64)),
            setting("riserCountOverride", number(17.0)),
            setting("riser.closed", Some(ParameterValue::Switch(false))),
            setting("landing.length", number(1.4)),
            setting("handrail.enabled", Some(ParameterValue::Switch(true))),
            setting("handrail.side", text("right")),
            setting("plan.numbers", Some(ParameterValue::Switch(true))),
            setting("topOffset", number(0.02)),
        ],
    )
    .expect("the change is valid");

    assert_eq!(
        json["parameters"],
        json!({
            "form": "landing",
            "walkingLineSide": "center",
            "width": 1.2,
            "riserMode": "stepRule",
            "targetRiser": 0.175,
            "construction": "stringer",
            "topOffset": 0.02,
            "stepRule": 0.64,
            "riserCountOverride": 17,
            "stringer": { "side": "left", "height": 0.28 },
            "riser": { "closed": false },
            "landing": { "length": 1.4 },
            "handrail": { "enabled": true, "side": "right" },
            "plan": { "numbers": true }
        })
    );
    // Typed for body and plan, what the record lacks with its standard value.
    let model = DerivedModel::of(&load(&fixture));
    let stair = model.stair("stair-001").unwrap();
    let StairConstruction::Stringer(stringer) = stair.construction() else {
        panic!("stringers: {:?}", stair.construction());
    };
    assert_eq!(
        (stringer.sides, stringer.height, stringer.thickness),
        (StairSides::Left, 0.28, 0.05)
    );
    assert_eq!(stair.riser_thickness(), None);
    assert_eq!(stair.handrail().unwrap().sides, StairSides::Right);
    assert!(stair.plan_numbers());
    assert_eq!(stair.layout().riser_count(), 17);
}

#[test]
fn a_setting_that_does_not_apply_or_is_computed_is_refused() {
    let refused = |key: &str, value: Option<ParameterValue>| {
        change(&stair_project(2.8, |_| {}), vec![setting(key, value)]).unwrap_err()
    };
    for (key, value, message) in [
        (
            "stringer.height",
            number(0.3),
            "stringer.height does not apply to stair-001 with construction solid",
        ),
        (
            "stepRule",
            number(0.6),
            "stepRule does not apply to stair-001 with riserMode targetRiser",
        ),
        (
            "riserCount",
            number(15.0),
            "riserCount of a stair is computed and cannot be set",
        ),
        (
            "topStorey",
            text("storey-ground"),
            "stair stair-001 must have a Top Storey above its Base Storey",
        ),
        (
            "spiral.angle",
            number(270.0),
            "spiral.angle does not apply to stair-001 with form landing",
        ),
    ] {
        let error = refused(key, value);
        assert!(error.contains(message), "{key}: {error}");
    }
}

#[test]
fn mirroring_swaps_the_sides_of_walking_line_stringer_and_handrail() {
    let mut stair = json!({
        "type": "stair",
        "parameters": {
            "walkingLineSide": "left",
            "stringer": { "side": "right" },
            "handrail": { "side": "both" }
        }
    });
    let kind = project_kernel::ComponentKind::from_record_text("stair");
    component_module(&kind).unwrap().mirror(&mut stair);
    assert_eq!(
        stair["parameters"],
        json!({
            "walkingLineSide": "right",
            "stringer": { "side": "left" },
            "handrail": { "side": "both" }
        })
    );
}

#[test]
fn every_parameter_stands_in_the_record_or_is_computed() {
    let kind = project_kernel::ComponentKind::from_record_text("stair");
    let module = component_module(&kind).unwrap();
    let computed: Vec<String> = module
        .parameter_list()
        .unwrap()
        .into_iter()
        .filter(|parameter| module.record_path(&parameter.key).is_none())
        .inspect(|parameter| assert!(parameter.read_only, "{}", parameter.key))
        .map(|parameter| parameter.key)
        .collect();
    assert_eq!(
        computed,
        [
            "totalHeight",
            "riserCount",
            "riserHeight",
            "going",
            "runLength"
        ]
    );
    let of = |key: &str| module.record_path(key);
    assert_eq!(of("topStorey").as_deref(), Some("references.topStorey"));
    assert_eq!(
        of("tread.nosing").as_deref(),
        Some("parameters.tread.nosing")
    );
    assert_eq!(of("layerRef").as_deref(), Some("layerRef"));
    assert!(parameter_list("stair").is_some());
}

#[test]
fn a_building_material_of_a_part_counts_as_used_once_per_stair() {
    let fixture = stair_project(2.8, |stair| {
        stair["parameters"]["tread"] = json!({ "materialRef": "material-001" });
        stair["parameters"]["waist"] = json!({ "materialRef": "material-001" });
    });
    fixture.write(
        "cad/building-materials.json",
        json!({
            "recordSchemaVersion": 1,
            "entries": [{ "id": "material-001", "name": "Beton" }]
        })
        .to_string(),
    );
    let usages = cad_attribute_usages(&load(&fixture));
    assert_eq!(usages.get("material-001"), Some(&1));
}

/// The project of `valid-stair` with its stair along `line` and the parameters `parameters`.
fn stair_with(line: Value, parameters: Value) -> ProjectFixture {
    stair_project(2.8, |stair| {
        stair["placement"]["walkingLine"] = line;
        for (key, value) in parameters.as_object().unwrap() {
            stair["parameters"][key] = value.clone();
        }
    })
}

/// The quantities `names` of `stair-001` in `fixture`.
fn quantities_of<const N: usize>(fixture: &ProjectFixture, names: [&str; N]) -> [f64; N] {
    let outputs = derive_project_outputs(&load(fixture));
    names.map(|name| outputs.quantity_summaries()[0].quantity(name).unwrap())
}

const QUANTITIES: [&str; 5] = [
    "riserCount",
    "runLength",
    "treadArea",
    "landingArea",
    "volume",
];

#[test]
fn a_stair_with_winders_has_no_landing_and_the_volume_worked_out_by_hand() {
    let bare = json!({
        "form": "winder", "construction": "stringer",
        "tread": { "nosing": 0.0 }, "riser": { "closed": false }
    });
    let fixture = stair_with(json!([[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]]), bare);

    // 15 treads between the stringers cover 0.9 × 5 m, 0.04 m thick: 0.18 m³. A stringer is
    // 0.3 × √(1 + 0.525²) = 0.338831 m high upright, its upper edge 0.061915 m above the front
    // edges of the steps, cut off at both floors. Along its inner side the right one is 5.9 m long,
    // the left one 4 m, each 0.05 m thick; round the corner either has a square of 0.05 m more.
    // Added up from these lines alone, step by step along either inner side: 0.099278 m³ and
    // 0.067089 m³ of stringers, 0.000847 m³ and 0.001202 m³ at the corner.
    assert_eq!(
        quantities_of(&fixture, QUANTITIES),
        [16.0, 5.0, 4.5, 0.0, 0.348416]
    );
    let bounds = derive_project_outputs(&load(&fixture));
    let bounds = bounds.bounding_geometry()[0].bounding_box();
    assert_eq!(
        (*bounds.min(), *bounds.max()),
        ([0.0, -0.5, 0.0], [3.0, 2.5, 2.8])
    );
}

#[test]
fn the_box_is_that_of_the_body_and_not_of_the_storeys() {
    let bounds = |line: Value, parameters: Value| {
        let outputs = derive_project_outputs(&load(&stair_with(line, parameters)));
        let bounds = outputs.bounding_geometry()[0].bounding_box();
        (*bounds.min(), *bounds.max())
    };
    // Without a board at the last riser a solid stair ends at its last tread, 0.175 m below.
    let straight = json!([[1.0, 2.0], [5.2, 2.0]]);
    assert_eq!(
        bounds(straight, json!({ "riser": { "closed": false } })),
        ([0.97, 1.5, 0.0], [5.2, 2.5, 2.625])
    );
    // It begins with the landing: the inner rail has no room for its mitre before the corner and
    // begins there, inside the stair.
    let (min, max) = bounds(
        json!([[0.0, 0.0], [0.5, 0.0], [0.5, 4.7]]),
        json!({ "tread": { "nosing": 0.0 }, "handrail": { "enabled": true, "wallOffset": 0.0 } }),
    );
    assert_eq!((min, [max[0], max[1]]), ([0.0, -0.5, 0.0], [1.0, 4.7]));
}

#[test]
fn the_winders_together_are_the_corner_they_fill_times_the_thickness_of_a_tread() {
    let fixture = stair_with(
        json!([[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]]),
        json!({
            "form": "winder", "construction": "stringer",
            "tread": { "nosing": 0.0 }, "riser": { "closed": false }
        }),
    );
    let snapshot = load(&fixture);
    let model = DerivedModel::of(&snapshot);
    let treads: Vec<f64> = model.stairs()[0]
        .parts()
        .iter()
        .filter(|part| matches!(part, StairPart::Level(level) if level.top == StairFace::Tread))
        .map(StairPart::volume)
        .collect();

    // The five winders lie between x = 5 / 3 and the same place after the corner. Between the
    // stringers that corner is 2.95 - 5 / 3 m by 0.9 m and, beside it, 0.9 m by
    // 5 / 6 - 0.45 m: together 1.5 m². Every other tread is 0.9 m by 1 / 3 m.
    assert_eq!(treads.len(), 15);
    let winders: f64 = treads[5..10].iter().sum();
    assert!((winders - 1.5 * 0.04).abs() < 1e-6, "{winders}");
    for tread in treads[..5].iter().chain(&treads[10..]) {
        assert!((tread - 0.3 * 0.04).abs() < 1e-6, "{tread}");
    }
}

#[test]
fn a_spiral_stair_has_a_column_and_the_volume_worked_out_by_hand() {
    let line = json!([[0.0, 0.0], [0.0, 0.7]]);
    // The stringer would stand at the column, which carries the steps there: none is left. The
    // treads are 12 × sin 15° × (1.2² - 0.2²) m² × 0.04 m, the column 12 × sin 15° × 0.2² × 2.8 m.
    let open = stair_with(
        line.clone(),
        json!({
            "form": "spiral", "construction": "stringer", "stringer": { "side": "left" },
            "tread": { "nosing": 0.0 }, "riser": { "closed": false }
        }),
    );
    assert_eq!(
        quantities_of(&open, QUANTITIES),
        [16.0, 4.39823, 4.34816, 0.0, 0.521779]
    );
    // 24 treads, each on one side of the 24-sided column, with a waist 0.18 × √(1 + 0.611155²) m
    // high upright: 1.162615 m³ of waist, 0.173926 m³ of treads and 0.347853 m³ of column. The
    // underside of a step is two triangles, cut from its lower outer to its upper inner corner.
    let volume = |turn: &str| {
        let solid = stair_with(
            line.clone(),
            json!({
                "form": "spiral", "spiral": { "turn": turn }, "riserCountOverride": 25,
                "tread": { "nosing": 0.0 }, "riser": { "closed": false }
            }),
        );
        quantities_of(&solid, ["volume"])
    };
    assert_eq!(volume("left"), [1.684394]);
    assert_eq!(
        volume("right"),
        volume("left"),
        "mirrored it is the same stair"
    );
}

#[test]
fn a_spiral_stair_is_written_with_turn_and_angle_and_mirroring_turns_it_the_other_way() {
    let fixture = stair_with(json!([[0.0, 0.0], [0.0, 0.7]]), json!({}));
    let mut json = change(
        &fixture,
        vec![
            setting("form", text("spiral")),
            setting("spiral.angle", number(270.0)),
        ],
    )
    .expect("the change is valid");
    assert_eq!(json["parameters"]["spiral"], json!({ "angle": 270.0 }));
    let snapshot = load(&fixture);
    assert_eq!(value(&snapshot, "spiral.turn"), text("left"));
    // Three quarters round: the box is that of the steps.
    let outputs = derive_project_outputs(&snapshot);
    let bounds = outputs.bounding_geometry()[0].bounding_box();
    assert_eq!((bounds.min()[1], bounds.max()[1]), (-0.5, 1.9));

    let kind = project_kernel::ComponentKind::from_record_text("stair");
    let module = component_module(&kind).unwrap();
    json["parameters"]["spiral"]["turn"] = json!("left");
    module.mirror(&mut json);
    assert_eq!(json["parameters"]["spiral"]["turn"], json!("right"));
}

/// A record that does not say how its spiral turns turns to the left, so mirrored it has to say
/// that it turns to the right; any other stair stays without a turn.
#[test]
fn mirroring_a_spiral_stair_that_does_not_say_how_it_turns_writes_the_other_way() {
    let kind = project_kernel::ComponentKind::from_record_text("stair");
    let module = component_module(&kind).unwrap();
    let mirrored = |parameters: Value| {
        let mut stair = json!({ "type": "stair", "parameters": parameters });
        module.mirror(&mut stair);
        stair["parameters"].clone()
    };

    assert_eq!(
        mirrored(json!({ "form": "spiral" })),
        json!({ "form": "spiral", "spiral": { "turn": "right" } })
    );
    assert_eq!(
        mirrored(json!({ "form": "spiral", "spiral": { "angle": 270.0 } })),
        json!({ "form": "spiral", "spiral": { "angle": 270.0, "turn": "right" } })
    );
    let landing = json!({ "form": "landing" });
    assert_eq!(mirrored(landing.clone()), landing);
}
