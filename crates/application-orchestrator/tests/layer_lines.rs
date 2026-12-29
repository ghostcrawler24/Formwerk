//! Schichtlinien und Endlinien (#180) in the floor plan, at Seam B (ADR 0001): the boundary
//! and end lines of a wall carry the pens and Line Types of the layers of its Assembly, the
//! wall overrides those of the boundaries, and the scene lists their pens and Line Types.

use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, LineKind, ParameterSetting, ParameterValue, StoreyScene,
};

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

fn number(number: f64) -> ParameterValue {
    ParameterValue::Number(number)
}

/// A layer of „Außenwand“ of the fixture with the cells `more` after its columns.
fn layer(
    material: &str,
    thickness: f64,
    kind: &str,
    more: Vec<ParameterSetting>,
) -> Vec<ParameterSetting> {
    let mut cells = vec![
        set("materialRef", text(material)),
        set("thickness", number(thickness)),
        set("kind", text(kind)),
    ];
    cells.extend(more);
    cells
}

/// Kind, layer, pen and Line Type of each boundary and end line of the wall `entity_id` in
/// `scene`, sorted.
fn layer_lines<'s>(
    scene: &'s StoreyScene,
    entity_id: &str,
) -> Vec<(String, Option<u32>, u32, Option<&'s str>)> {
    let mut lines: Vec<_> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == entity_id)
        .filter(|line| matches!(line.kind, LineKind::Boundary | LineKind::End))
        .map(|line| {
            (
                format!("{:?}", line.kind),
                line.layer,
                line.pen,
                line.line_type.as_deref(),
            )
        })
        .collect();
    lines.sort();
    lines
}

#[test]
fn boundary_and_end_lines_take_pen_and_line_type_of_their_layer_and_the_wall_overrides_the_boundaries()
 {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    // Opening the project from M3 adds the Line Types of the standard set.
    let opened = orchestrator.open_project(project.path()).unwrap();
    let solid = |kind: &str, layer: u32| (kind.to_string(), Some(layer), 1, None);
    assert_eq!(
        layer_lines(&opened.scenes[0], "wall-assembly-001"),
        [
            solid("Boundary", 0),
            solid("Boundary", 1),
            solid("End", 0),
            solid("End", 0),
            solid("End", 1),
            solid("End", 1),
            solid("End", 2),
            solid("End", 2),
        ],
        "an Assembly from M3: every line solid in the contour pen"
    );

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "assembly-exterior-wall".to_string(),
            settings: vec![set(
                "layers",
                ParameterValue::Rows(vec![
                    layer(
                        "material-white-plaster",
                        0.015,
                        "finish",
                        vec![
                            set("boundaryPen", number(3.0)),
                            set("boundaryLineTypeRef", text("line-type-002")),
                        ],
                    ),
                    layer(
                        "material-concrete",
                        0.2,
                        "core",
                        vec![
                            set("endPen", number(4.0)),
                            set("endLineTypeRef", text("line-type-003")),
                        ],
                    ),
                    layer("material-white-plaster", 0.015, "finish", vec![]),
                ]),
            )],
        }])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    let scene = &changed.state.scenes[0];
    assert_eq!(
        layer_lines(scene, "wall-assembly-001"),
        [
            ("Boundary".to_string(), Some(0), 3, Some("line-type-002")),
            solid("Boundary", 1),
            solid("End", 0),
            solid("End", 0),
            ("End".to_string(), Some(1), 4, Some("line-type-003")),
            ("End".to_string(), Some(1), 4, Some("line-type-003")),
            solid("End", 2),
            solid("End", 2),
        ]
    );
    assert_eq!(
        scene
            .line_types
            .iter()
            .map(|line_type| line_type.id.as_str())
            .collect::<Vec<_>>(),
        ["line-type-002", "line-type-003"]
    );
    assert_eq!(
        scene.pens.iter().map(|pen| pen.number).collect::<Vec<_>>(),
        [1, 3, 4, 9],
        "the pens of the lines beside those of the fills"
    );

    let changed = orchestrator
        .change_object_parameters(
            &["wall-assembly-001".to_string()],
            &[
                set("boundaryPen", number(7.0)),
                set("boundaryLineTypeRef", text("line-type-004")),
            ],
        )
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    let boundaries: Vec<_> = layer_lines(&changed.state.scenes[0], "wall-assembly-001")
        .into_iter()
        .filter(|(kind, ..)| kind == "Boundary")
        .collect();
    assert_eq!(
        boundaries,
        [
            ("Boundary".to_string(), Some(0), 7, Some("line-type-004")),
            ("Boundary".to_string(), Some(1), 7, Some("line-type-004")),
        ]
    );
}

#[test]
fn the_tables_of_the_floor_plan_name_each_entry_once_in_the_order_of_first_use() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    // The file of the Hatch Patterns has „Vollfläche“ first and that of the Line Types 002
    // before 003; the plan uses both the other way round, the plaster and its lines twice.
    let hatch = |material: &str, hatch: &str| CadAttributeEdit::Change {
        id: material.to_string(),
        settings: vec![set("cutHatchRef", text(hatch))],
    };
    let line = |thickness: f64, function: &str, material: &str, line_type: &str| {
        layer(
            material,
            thickness,
            function,
            vec![set("endLineTypeRef", text(line_type))],
        )
    };

    let changed = orchestrator
        .change_cad_attributes(&[
            hatch("material-white-plaster", "hatch-diagonal"),
            hatch("material-concrete", "hatch-solid"),
            CadAttributeEdit::Change {
                id: "assembly-exterior-wall".to_string(),
                settings: vec![set(
                    "layers",
                    ParameterValue::Rows(vec![
                        line(0.015, "finish", "material-white-plaster", "line-type-003"),
                        line(0.2, "core", "material-concrete", "line-type-002"),
                        line(0.015, "finish", "material-white-plaster", "line-type-003"),
                    ]),
                )],
            },
        ])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    let scene = &changed.state.scenes[0];
    let hatches: Vec<_> = scene.hatch_patterns.iter().map(|h| h.id.as_str()).collect();
    assert_eq!(hatches, ["hatch-diagonal", "hatch-solid"]);
    let line_types: Vec<_> = scene.line_types.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(line_types, ["line-type-003", "line-type-002"]);
    let pens: Vec<_> = scene.pens.iter().map(|pen| pen.number).collect();
    assert!(pens.is_sorted() && pens.len() > 1, "{pens:?}");
}
