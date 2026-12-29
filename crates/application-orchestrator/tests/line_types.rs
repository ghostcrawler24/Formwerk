//! Line Types in the floor plan (#178), at Seam B (ADR 0001): the lines of a wall's contour
//! and its view lines carry the Line Type of the wall, the scene of the Storey lists the
//! Line Types its lines use, and a changed Line Type changes the floor plan without the
//! engine. Outline and cut-outs of a slab take its pen and its Line Type (#471).

use application_orchestrator::{
    CadAttributeEdit, ChangeStatus, LineKind, LineTypeKind, LineTypeScale, NewSlab, NewSlabCutout,
    NewSlope, OutlineKind, OutlinePoint, ParameterSetting, ParameterValue, SceneDash,
    SceneLineType, SlabSlopeEdit, SlopeOperation, StoreyScene,
};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, orchestrator_with};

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

/// The closed ring of straight pieces through `points`.
fn ring(points: &[[f64; 2]]) -> Vec<OutlinePoint> {
    points
        .iter()
        .map(|&point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .collect()
}

#[test]
fn outline_and_cutouts_of_a_slab_take_its_pen_and_line_type_but_arrows_and_dividers_do_not() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let slab = |settings: Vec<ParameterSetting>| NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: ring(&[[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]),
        parameters: settings,
    };
    let thickness = || set("thickness", ParameterValue::Number(0.25));
    assert_accepted(&orchestrator.create_slab(&slab(vec![thickness()])).unwrap());
    let cutout = NewSlabCutout {
        slab_id: "slab-001".to_string(),
        ring: ring(&[[1.0, 1.0], [1.5, 1.0], [1.5, 2.0]]),
    };
    assert_accepted(&orchestrator.create_slab_cutout(&cutout).unwrap());
    for operation in [
        SlopeOperation::SetDivider {
            index: None,
            from: [2.0, 0.0],
            to: [2.0, 3.0],
        },
        SlopeOperation::Set {
            index: None,
            slope: NewSlope {
                start: [2.5, 1.0],
                direction: [1.0, 0.0],
                slope: 0.02,
                layer: None,
            },
        },
    ] {
        let edit = SlabSlopeEdit {
            slab_id: "slab-001".to_string(),
            operation,
        };
        assert_accepted(&orchestrator.edit_slab_slope(&edit).unwrap());
    }

    let changed = orchestrator
        .change_object_parameters(
            &["slab-001".to_string()],
            &[
                set("cutContourPen", ParameterValue::Number(5.0)),
                set("cutContourLineTypeRef", text("line-type-002")),
            ],
        )
        .unwrap();

    assert_accepted(&changed);
    let scene = &changed.state.scenes[0];
    assert_eq!(
        scene
            .lines
            .iter()
            .map(|line| (line.pen, line.line_type.as_deref()))
            .collect::<Vec<_>>(),
        [
            // The outline and the cut-out.
            (5, Some("line-type-002")),
            (5, Some("line-type-002")),
            // Shaft and head of the arrow, then the slope divider.
            (1, None),
            (1, None),
            (1, None),
        ]
    );
    assert_eq!(scene.outlines.len(), 1);
    assert_eq!(scene.outlines[0].pen, 5);
    assert!(scene.pens.iter().any(|pen| pen.number == 5));
    assert_eq!(
        scene
            .line_types
            .iter()
            .map(|line_type| line_type.id.as_str())
            .collect::<Vec<_>>(),
        ["line-type-002"]
    );

    // A slab the cut plane passes through (1.10 m) likewise, its contour cut.
    let cut = orchestrator
        .create_slab(&slab(vec![
            thickness(),
            set("baseOffset", ParameterValue::Number(1.2)),
            set("cutContourPen", ParameterValue::Number(3.0)),
            set("cutContourLineTypeRef", text("line-type-003")),
        ]))
        .unwrap();
    assert_accepted(&cut);
    let scene = &cut.state.scenes[0];
    let line = scene
        .lines
        .iter()
        .find(|line| line.entity_id == "slab-002")
        .unwrap();
    assert_eq!(line.kind, LineKind::Contour);
    assert_eq!(
        (line.pen, line.line_type.as_deref()),
        (3, Some("line-type-003"))
    );
    let outline = scene
        .outlines
        .iter()
        .find(|outline| outline.entity_id == "slab-002")
        .unwrap();
    assert_eq!((outline.kind, outline.pen), (OutlineKind::Cut, 3));
}

#[test]
fn an_older_slab_without_the_fields_is_drawn_in_pen_1_and_solid_and_its_file_stays() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-thickness-rules");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let file = project.path().join("objects/slab-direct-001/object.json");
    let before = std::fs::read_to_string(&file).unwrap();

    let state = orchestrator.open_project(project.path()).unwrap();

    let scene = &state.scenes[0];
    assert_eq!(
        line_types_of(scene, "slab-direct-001"),
        [("View".to_string(), None)]
    );
    assert!(
        scene
            .lines
            .iter()
            .filter(|line| line.entity_id == "slab-direct-001")
            .all(|line| line.pen == 1)
    );
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
}
