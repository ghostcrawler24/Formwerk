//! Türblatt mit Kassetten (#444): the kind of leaf `panelled` with its panels
//! (`leaf.panels`: rows, columns, stile width, depth on each face), their condition and
//! bounds, the error `panelsDoNotFit`, the panels of a Door Type and the glass area of such a
//! door. At Seam A (ADR 0001).

use project_kernel::{
    ChangeOutcome, ChangeStatus, LeafKind, NewDoor, NewWall, OpeningAnchor, ParameterCondition,
    ParameterKind, ParameterSetting, ParameterValue, ProjectChange, WallSide, apply_change,
    derive_opening_parameters, derive_project_outputs, load_project, object_parameters,
    parameter_list,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// An empty project with the wall `wall-001` from (0, 0) to (4, 0), 0.24 m thick and 2.8 m
/// high, and in it `door-001` centred 2 m along it, 0.9 m wide and 2.1 m high, with the
/// standard values and `parameters`: its leaf 0.78 m wide and, above 1 cm of undercut,
/// 2.03 m high, 4 cm thick.
fn door(parameters: Vec<ParameterSetting>) -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    accepted(
        &fixture,
        ProjectChange::CreateWall(NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 0.0],
            end: [4.0, 0.0],
            parameters: vec![
                ParameterSetting::number("height", 2.8),
                ParameterSetting::number("thickness", 0.24),
            ],
            connections: Default::default(),
        }),
    );
    let mut settings = vec![
        ParameterSetting::number("width", 0.9),
        ParameterSetting::number("height", 2.1),
    ];
    settings.extend(parameters);
    accepted(
        &fixture,
        ProjectChange::CreateDoor(NewDoor {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            hinge_side: WallSide::Left,
            swing_side: WallSide::Left,
            parameters: settings,
        }),
    );
    fixture
}

/// `change` applied to `fixture`, which must be accepted.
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

/// „Einstellungen ändern“ of `door-001` with `settings`.
fn change(settings: Vec<ParameterSetting>) -> ProjectChange {
    ProjectChange::ChangeObjectParameters {
        entity_ids: vec!["door-001".to_string()],
        settings,
    }
}

/// The value of the parameter `key` of `door-001` in the project of `fixture`.
fn value(fixture: &ProjectFixture, key: &str) -> Option<ParameterValue> {
    let snapshot = load_project(fixture.path()).unwrap();
    object_parameters(&snapshot, "door-001")
        .unwrap()
        .into_iter()
        .find(|setting| setting.key == key)
        .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
        .value
}

/// `parameters` of the record of `door-001` in the project of `fixture`.
fn parameters(fixture: &ProjectFixture) -> Value {
    let text =
        std::fs::read_to_string(fixture.path().join("objects/wall-001/door-001.json")).unwrap();
    serde_json::from_str::<Value>(&text).unwrap()["parameters"].clone()
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn number(value: f64) -> Option<ParameterValue> {
    Some(ParameterValue::Number(value))
}

#[test]
fn the_panels_apply_only_to_a_panelled_leaf_and_are_written_into_it() {
    let list = parameter_list("door").expect("the door has a parameter list");
    let parameter = |key: &str| {
        list.iter()
            .find(|parameter| parameter.key == key)
            .unwrap_or_else(|| panic!("{key} is a parameter of the door"))
            .clone()
    };
    let leaf_kind = parameter("leaf.kind");
    let ParameterKind::Choice(options) = &leaf_kind.kind else {
        panic!("leaf.kind is a choice");
    };
    let panelled = options
        .iter()
        .find(|option| option.value == "panelled")
        .expect("a leaf with panels");
    assert_eq!(panelled.label, "Kassetten");
    let only_panelled = Some(ParameterCondition {
        key: "leaf.kind".to_string(),
        values: vec![Some(ParameterValue::Text("panelled".to_string()))],
        negated: false,
    });
    for (key, label, kind) in [
        (
            "leaf.panels.rows",
            "Kassettenzeilen",
            ParameterKind::Integer,
        ),
        (
            "leaf.panels.columns",
            "Kassettenspalten",
            ParameterKind::Integer,
        ),
        (
            "leaf.panels.stileWidth",
            "Friesbreite",
            ParameterKind::Length,
        ),
        ("leaf.panels.depth", "Kassettentiefe", ParameterKind::Length),
    ] {
        let parameter = parameter(key);
        assert_eq!(parameter.label, label, "{key}");
        assert_eq!(parameter.kind, kind, "{key}");
        assert_eq!(parameter.condition, only_panelled, "{key}");
    }

    let plain = door(Vec::new());
    let panelled = door(vec![text("leaf.kind", "panelled")]);

    // A plain leaf has no panels in its record, but reads their standard values.
    assert!(parameters(&plain)["leaf"].get("panels").is_none());
    assert_eq!(value(&plain, "leaf.panels.rows"), number(2.0));
    assert_eq!(
        parameters(&panelled)["leaf"],
        json!({
            "kind": "panelled",
            "thickness": 0.04,
            "panels": { "rows": 2, "columns": 1, "stileWidth": 0.12, "depth": 0.01 }
        })
    );
    let setting_on_plain = apply_change(
        plain.path(),
        &change(vec![ParameterSetting::number("leaf.panels.rows", 3.0)]),
    );
    assert!(
        setting_on_plain
            .unwrap_err()
            .to_string()
            .contains("leaf.panels.rows does not apply"),
    );
}

/// The messages and codes of the diagnostics of `outcome`.
fn diagnostics(outcome: &ChangeOutcome) -> Vec<(String, Option<String>)> {
    outcome
        .report()
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            (
                diagnostic.message().to_string(),
                diagnostic.code().map(str::to_string),
            )
        })
        .collect()
}

#[test]
fn panels_whose_stiles_fill_the_leaf_or_that_are_too_deep_do_not_fit() {
    let fixture = door(vec![text("leaf.kind", "panelled")]);
    let do_not_fit = vec![(
        "door opening door-001 leaf.panels do not fit in the leaf 0.78 × 2.03 × 0.04".to_string(),
        Some("panelsDoNotFit".to_string()),
    )];
    let blocked = |settings: Vec<ParameterSetting>| {
        let outcome = apply_change(fixture.path(), &change(settings)).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Blocked);
        diagnostics(&outcome)
    };

    // Three stiles of 0.26 m fill the leaf of 0.78 m across: two columns of no width.
    assert_eq!(
        blocked(vec![
            ParameterSetting::number("leaf.panels.columns", 2.0),
            ParameterSetting::number("leaf.panels.stileWidth", 0.26),
        ]),
        do_not_fit
    );
    // Seventeen stiles of 0.12 m, 2.04 m, reach above the leaf of 2.03 m.
    assert_eq!(
        blocked(vec![ParameterSetting::number("leaf.panels.rows", 16.0)]),
        do_not_fit
    );
    // Twice 2 cm is as thick as the leaf.
    assert_eq!(
        blocked(vec![ParameterSetting::number("leaf.panels.depth", 0.02)]),
        do_not_fit
    );
    // No row is an error of the bound only.
    assert_eq!(
        blocked(vec![ParameterSetting::number("leaf.panels.rows", 0.0)]),
        [(
            "door opening door-001 leaf.panels.rows must be of at least 1".to_string(),
            None
        )]
    );
    // 3 × 2 panels between stiles of 0.1 m, 1.9 cm deep, fit.
    accepted(
        &fixture,
        change(vec![
            ParameterSetting::number("leaf.panels.rows", 3.0),
            ParameterSetting::number("leaf.panels.columns", 2.0),
            ParameterSetting::number("leaf.panels.stileWidth", 0.1),
            ParameterSetting::number("leaf.panels.depth", 0.019),
        ]),
    );
}

#[test]
fn the_panels_of_a_door_type_give_the_door_its_panelled_leaf_without_glass() {
    let fixture = door(Vec::new());
    fixture.write(
        "cad/door-types.json",
        r#"{
  "recordSchemaVersion": 1,
  "entries": [
    {
      "id": "door-type-001",
      "code": "T01",
      "name": "Kassettentür",
      "values": {
        "leaf": {
          "kind": "panelled",
          "panels": { "rows": 3, "columns": 2, "stileWidth": 0.1, "depth": 0.012 }
        }
      }
    }
  ]
}
"#,
    );

    accepted(&fixture, change(vec![text("typeRef", "door-type-001")]));

    assert_eq!(
        value(&fixture, "leaf.kind"),
        Some(ParameterValue::Text("panelled".to_string()))
    );
    assert_eq!(value(&fixture, "leaf.panels.columns"), number(2.0));
    let snapshot = load_project(fixture.path()).unwrap();
    let opening = &derive_opening_parameters(&snapshot)[0];
    let leaf = opening.door().unwrap().leaf();
    assert_eq!(leaf.kind(), LeafKind::Panelled);
    let panels = leaf.panels().expect("the panels of the type");
    assert_eq!(
        (panels.rows(), panels.columns()),
        (3, 2),
        "rows and columns"
    );
    assert_eq!([panels.stile_width(), panels.depth()], [0.1, 0.012]);
    assert_eq!(leaf.glass_surface(), None);
    let glass = derive_project_outputs(&snapshot)
        .quantity_summaries()
        .iter()
        .find(|summary| summary.entity_id() == "door-001")
        .expect("the door has quantities")
        .quantities()
        .get("glassArea")
        .copied();
    assert_eq!(glass, Some(0.0));
    // The panels of the type, too deep for the leaf the door overrides thinner, do not fit;
    // the leaf reaches down to the threshold, as the type has no undercut.
    let outcome = apply_change(
        fixture.path(),
        &change(vec![ParameterSetting::number("leaf.thickness", 0.024)]),
    )
    .unwrap();
    assert_eq!(outcome.status(), ChangeStatus::Blocked);
    assert_eq!(
        diagnostics(&outcome),
        [(
            "door opening door-001 leaf.panels do not fit in the leaf 0.78 × 2.04 × 0.024"
                .to_string(),
            Some("panelsDoNotFit".to_string())
        )]
    );
}
