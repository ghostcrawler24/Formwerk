//! Line Types in the floor plan (#178), at Seam B (ADR 0001): the lines of a wall's contour
//! and its view lines carry the Line Type of the wall, the scene of the Storey lists the
//! Line Types its lines use, and a changed Line Type changes the floor plan without the
//! engine.

use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, LineTypeKind, LineTypeScale, ParameterSetting, ParameterValue,
    SceneDash, SceneLineType, StoreyScene,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}

/// Kind and Line Type of each line of the wall `entity_id` in `scene`, sorted.
fn line_types_of<'s>(scene: &'s StoreyScene, entity_id: &str) -> Vec<(String, Option<&'s str>)> {
    let mut lines: Vec<(String, Option<&str>)> = scene
        .lines
        .iter()
        .filter(|line| line.entity_id == entity_id)
        .map(|line| (format!("{:?}", line.kind), line.line_type.as_deref()))
        .collect();
    lines.sort();
    lines
}

#[test]
fn the_contour_takes_the_line_type_of_its_wall_which_the_scene_lists() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    // Opening the project from M3 adds the Line Types of the standard set.
    let opened = orchestrator.open_project(project.path()).unwrap();
    assert_eq!(opened.scenes[0].line_types, []);
    assert!(
        opened.scenes[0]
            .lines
            .iter()
            .all(|line| line.line_type.is_none()),
        "solid without a Line Type"
    );

    let changed = orchestrator
        .change_object_parameters(
            &["wall-direct-001".to_string()],
            &[set("cutContourLineTypeRef", text("line-type-002"))],
        )
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    let scene = &changed.state.scenes[0];
    assert_eq!(
        line_types_of(scene, "wall-direct-001"),
        [
            ("Contour".to_string(), Some("line-type-002")),
            ("Contour".to_string(), Some("line-type-002")),
            ("End".to_string(), None),
            ("End".to_string(), None),
        ],
        "the end lines are solid until they get a Line Type of their own"
    );
    assert!(
        line_types_of(scene, "wall-assembly-001")
            .iter()
            .all(|(_, line_type)| line_type.is_none())
    );
    assert_eq!(
        scene.line_types,
        [SceneLineType {
            id: "line-type-002".to_string(),
            kind: LineTypeKind::Dashed,
            dashes: vec![SceneDash {
                dash: 3.0,
                gap: 1.5
            }],
            scale: LineTypeScale::Paper,
        }]
    );
}

#[test]
fn a_view_line_takes_the_line_type_of_the_contour() {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::new();
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let wall_001 =
        include_str!("../../../fixtures/minimal-valid-project/objects/wall-001/object.json");
    // By hand: wall-001 is 1.0 m high, below the cut plane, with the Line Type
    // „Strichpunkt“ that opening the project adds.
    project.write(
        "objects/wall-001/object.json",
        wall_001.replace(
            r#""height": 2.8"#,
            r#""height": 1.0, "cutContourLineTypeRef": "line-type-004""#,
        ),
    );

    let state = orchestrator.open_project(project.path()).unwrap();

    let scene = &state.scenes[0];
    assert_eq!(
        line_types_of(scene, "wall-001"),
        [("View".to_string(), Some("line-type-004"))]
    );
    assert_eq!(
        scene
            .line_types
            .iter()
            .map(|line_type| (line_type.id.as_str(), line_type.dashes.len()))
            .collect::<Vec<_>>(),
        [("line-type-004", 2)]
    );
}

#[test]
fn a_changed_line_type_changes_the_floor_plan_without_the_engine() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let engine = FakeEngine::new();
    let mut orchestrator = orchestrator_with(engine.clone(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .change_object_parameters(
            &["wall-direct-001".to_string()],
            &[set("cutContourLineTypeRef", text("line-type-002"))],
        )
        .unwrap();
    let built_before = engine.built_walls().len();
    let dash = |dash: f64, gap: f64| {
        vec![
            set("dash", ParameterValue::Number(dash)),
            set("gap", ParameterValue::Number(gap)),
        ]
    };

    let changed = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "line-type-002".to_string(),
            settings: vec![
                set("dashes", ParameterValue::Rows(vec![dash(0.5, 0.25)])),
                set("scale", text("model")),
            ],
        }])
        .unwrap();

    assert_eq!(
        changed.status,
        ChangeStatus::Accepted,
        "{:?}",
        changed.message
    );
    assert_eq!(engine.built_walls().len(), built_before, "no mesh changes");
    assert_eq!(
        changed.state.scenes[0].line_types,
        [SceneLineType {
            id: "line-type-002".to_string(),
            kind: LineTypeKind::Dashed,
            dashes: vec![SceneDash {
                dash: 0.5,
                gap: 0.25
            }],
            scale: LineTypeScale::Model,
        }]
    );
}
