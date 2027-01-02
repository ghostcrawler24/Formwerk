//! Working Changes of the open project, at Seam B (ADR 0001): the Change Summary since the
//! last commit of the current branch, with a temporary project folder, the real Project
//! Kernel and real libgit2. Like `model_commit.rs`, this test program hides the machine's
//! Git configuration and sets the author in each repository.

use std::fs;

use application_orchestrator::{
    CadAttributeEdit, ChangeOperation, ChangeValidation, ChangedEntityKind, NewSlab, NewStair,
    Orchestrator, OutlinePoint, ParameterKind, ParameterSetting, ParameterState, ParameterValue,
    StoreyEntry, WallEnd, WallEndRef, WorkingChange,
};
use serde_json::{Value, json};

mod support;
use support::{
    ProjectFixture, UserDataFolder, assert_accepted, fixture_project,
    hide_machine_git_configuration, set_test_author, wall_from,
};

#[test]
fn before_the_first_commit_the_working_changes_hold_the_whole_project_as_created() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();

    assert!(
        changes
            .entries
            .iter()
            .all(|entry| entry.operation == ChangeOperation::Created),
        "{changes:?}"
    );
    let wall = entry(&changes.entries, "wall-001");
    assert_eq!(wall.name, "Wand");
    assert_eq!(wall.validation, ChangeValidation::Valid);
    assert!(wall.parameters.is_empty());
    assert_eq!(entry(&changes.entries, "storey-ground").name, "Geschoss");
}

#[test]
fn after_a_change_the_working_changes_name_the_component_with_its_changed_parameters() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    raise_wall_to_3_m(&mut orchestrator);
    let changes = orchestrator.working_changes().unwrap();

    assert_eq!(changes.entries.len(), 1, "{changes:?}");
    let wall = &changes.entries[0];
    assert_eq!(
        (
            wall.entity_id.as_str(),
            wall.operation,
            wall.name.as_str(),
            wall.host_id.as_deref()
        ),
        ("wall-001", ChangeOperation::Updated, "Wand", None)
    );
    assert_eq!(wall.validation, ChangeValidation::Valid);
    assert_eq!(
        wall.parameters
            .iter()
            .map(|parameter| (
                parameter.path.as_str(),
                parameter.before.clone(),
                parameter.after.clone()
            ))
            .collect::<Vec<_>>(),
        [(
            "parameters.height",
            ParameterState::Set { value: json!(2.8) },
            ParameterState::Set { value: json!(3.0) }
        )]
    );
}

#[test]
fn undoing_the_only_change_since_the_commit_leaves_no_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);

    assert_accepted(&orchestrator.undo().unwrap());

    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
    assert_accepted(&orchestrator.redo().unwrap());
    assert_eq!(
        orchestrator
            .working_changes()
            .unwrap()
            .entries
            .iter()
            .map(|entry| entry.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["wall-001"]
    );
}

#[test]
fn after_changing_a_layer_the_working_changes_name_the_layer_with_the_field() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    assert_accepted(
        &orchestrator
            .change_cad_attributes_named(
                &[CadAttributeEdit::Change {
                    id: "layer-001".to_string(),
                    settings: vec![ParameterSetting {
                        key: "locked".to_string(),
                        value: Some(ParameterValue::Switch(true)),
                    }],
                }],
                "Layer ändern",
            )
            .unwrap(),
    );
    let changes = orchestrator.working_changes().unwrap();

    assert_eq!(changes.entries.len(), 1, "{changes:?}");
    let layer = &changes.entries[0];
    assert_eq!(layer.entity_id, "layer-001");
    assert_eq!(layer.name, "Layer Wand");
    assert_eq!(layer.operation, ChangeOperation::Updated);
    assert_eq!(
        layer
            .parameters
            .iter()
            .map(|parameter| (
                parameter.path.as_str(),
                parameter.before.clone(),
                parameter.after.clone()
            ))
            .collect::<Vec<_>>(),
        [(
            "locked",
            ParameterState::Missing,
            ParameterState::Set { value: json!(true) }
        )]
    );
}

#[test]
fn a_saved_view_stands_in_the_working_changes_by_its_name_with_its_changed_field() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let write = |scale: u32| {
        folder.write(
            "saved-views/saved-view-001.json",
            json!({
                "id": "saved-view-001",
                "recordSchemaVersion": 1,
                "type": "savedView",
                "name": "Umbau 1:50",
                "viewRef": "view-001",
                "scale": scale,
            })
            .to_string(),
        );
    };

    write(50);
    orchestrator.open_project(folder.path()).unwrap();
    let created = orchestrator.working_changes().unwrap();
    let saved_view = entry(&created.entries, "saved-view-001");
    assert_eq!(saved_view.name, "Saved View Umbau 1:50");
    assert_eq!(saved_view.entity_kind, ChangedEntityKind::SavedView);
    assert_eq!(saved_view.operation, ChangeOperation::Created);
    assert_eq!(saved_view.validation, ChangeValidation::Valid);

    orchestrator.model_commit("Saved View", "").unwrap();
    write(20);
    orchestrator.open_project(folder.path()).unwrap();
    let updated = orchestrator.working_changes().unwrap();
    assert_eq!(updated.entries.len(), 1, "{updated:?}");
    assert_eq!(updated.entries[0].name, "Saved View Umbau 1:50");
    assert_eq!(updated.entries[0].operation, ChangeOperation::Updated);
    assert_eq!(updated.entries[0].parameters[0].path, "scale");
}

/// User stories 2 and 8: „Höhe 2.80 → 3.00“, „Layer Wand: gesperrt aus → an“. A parameter is
/// named like its field in the kernel's parameter list, with its kind; the axis, which is no
/// field, is named „Achse“ (#375).
#[test]
fn each_changed_parameter_has_the_label_and_kind_of_its_field() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);
    assert_accepted(
        &orchestrator
            .move_objects(&["wall-001".to_string()], [0.0, 1.0])
            .unwrap(),
    );
    assert_accepted(
        &orchestrator
            .change_cad_attributes_named(
                &[CadAttributeEdit::Change {
                    id: "layer-001".to_string(),
                    settings: vec![ParameterSetting {
                        key: "locked".to_string(),
                        value: Some(ParameterValue::Switch(true)),
                    }],
                }],
                "Layer ändern",
            )
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();

    let named = |entity_id: &str| {
        entry(&changes.entries, entity_id)
            .parameters
            .iter()
            .map(|parameter| {
                (
                    parameter.path.clone(),
                    parameter.label.clone(),
                    parameter.kind,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        named("wall-001"),
        [
            (
                "placement.axis".to_string(),
                Some("Achse".to_string()),
                Some(ParameterKind::Axis)
            ),
            (
                "parameters.height".to_string(),
                Some("Höhe".to_string()),
                Some(ParameterKind::Length)
            ),
        ]
    );
    assert_eq!(
        named("layer-001"),
        [(
            "locked".to_string(),
            Some("Gesperrt".to_string()),
            Some(ParameterKind::Switch)
        )]
    );
}

/// Beside the fields of the lists: the name of a component, which is in none, and a value of a
/// Window Type, which stands below `values` in its entry.
#[test]
fn a_component_name_and_a_window_type_value_have_the_label_of_their_field() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    assert_accepted(
        &orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Change {
                id: "window-type-001".to_string(),
                settings: vec![ParameterSetting::number("frame.depth", 0.095)],
            }])
            .unwrap(),
    );
    // No command names a wall; the Working Changes also show what was written by hand.
    let record = folder.path().join("objects/wall-001/object.json");
    let mut wall: Value = serde_json::from_str(&fs::read_to_string(&record).unwrap()).unwrap();
    wall["name"] = json!("Südwand");
    fs::write(&record, serde_json::to_string_pretty(&wall).unwrap()).unwrap();

    let changes = orchestrator.working_changes().unwrap();

    let named = |entity_id: &str| {
        entry(&changes.entries, entity_id)
            .parameters
            .iter()
            .map(|parameter| {
                (
                    parameter.path.as_str(),
                    parameter.label.as_deref(),
                    parameter.kind,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        named("wall-001"),
        [("name", Some("Name"), Some(ParameterKind::Text))]
    );
    assert_eq!(
        named("window-type-001"),
        [(
            "values.frame.depth",
            Some("Rahmentiefe"),
            Some(ParameterKind::Length)
        )]
    );
}

/// M5.2, story 43: pen and Surface of a slab are named like their fields, and nothing else of
/// it changes (#478).
#[test]
fn the_surface_and_the_pen_of_a_slab_are_the_only_changes_with_the_labels_of_their_fields() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    let outline = [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0]].map(|point| OutlinePoint {
        point,
        bulge: 0.0,
        edge_angle: None,
    });
    let slab = NewSlab {
        base_storey: "storey-ground".to_string(),
        outline: outline.to_vec(),
        parameters: vec![ParameterSetting::number("thickness", 0.25)],
    };
    assert_accepted(&orchestrator.create_slab(&slab).unwrap());
    orchestrator.model_commit("Erste Decke", "").unwrap();

    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["slab-001".to_string()],
                &[
                    ParameterSetting::number("cutContourPen", 3.0),
                    ParameterSetting {
                        key: "sideSurfaces.top".to_string(),
                        value: Some(ParameterValue::Text("surface-002".to_string())),
                    },
                ],
            )
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();
    assert_eq!(changes.entries.len(), 1, "{:?}", changes.entries);
    let named: Vec<_> = entry(&changes.entries, "slab-001")
        .parameters
        .iter()
        .map(|parameter| {
            (
                parameter.path.as_str(),
                parameter.label.as_deref(),
                parameter.kind,
            )
        })
        .collect();
    assert_eq!(
        named,
        [
            (
                "parameters.cutContourPen",
                Some("Konturstift"),
                Some(ParameterKind::Pen)
            ),
            (
                "parameters.sideSurfaces.top",
                Some("Oben"),
                Some(ParameterKind::CadAttribute)
            ),
        ]
    );
}

/// #375: the connections of a wall are named „Anschlüsse“, per end „Anschluss Ende“ and on
/// its body „Anschluss Körper“, with a kind of their own, so that the UI shows them readable
/// instead of their JSON („Anschluss Ende: keiner → an wall-004 (Anfang)“); likewise the axis
/// of a moved wall.
#[test]
fn the_axis_and_the_connections_of_a_wall_have_a_label_and_kind() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let end = |wall_id: &str, end: WallEnd| WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    };
    let mut corner = wall_from([4.0, 0.0], [4.0, 3.0]);
    corner.connections.start = vec![end("wall-001", WallEnd::End)];
    assert_accepted(&orchestrator.create_wall(&corner).unwrap());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 5.0], [4.0, 5.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Drei Wände", "").unwrap();

    assert_accepted(
        &orchestrator
            .move_objects(&["wall-003".to_string()], [0.0, -1.0])
            .unwrap(),
    );
    let mut closing = wall_from([4.0, 3.0], [4.0, 4.0]);
    closing.connections.start = vec![end("wall-002", WallEnd::End)];
    closing.connections.end = vec![end("wall-003", WallEnd::End)];
    assert_accepted(&orchestrator.create_wall(&closing).unwrap());
    let mut tee = wall_from([2.0, 4.0], [2.0, 0.0]);
    tee.connections.start_on_body = vec!["wall-003".to_string()];
    tee.connections.end_on_body = vec!["wall-001".to_string()];
    assert_accepted(&orchestrator.create_wall(&tee).unwrap());

    let changes = orchestrator.working_changes().unwrap();

    let named = |entity_id: &str| {
        entry(&changes.entries, entity_id)
            .parameters
            .iter()
            .map(|parameter| {
                (
                    parameter.path.as_str(),
                    parameter.label.as_deref(),
                    parameter.kind,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        named("wall-001"),
        [(
            "references.connections.body",
            Some("Anschluss Körper"),
            Some(ParameterKind::Connection)
        )]
    );
    assert_eq!(
        named("wall-002"),
        [(
            "references.connections.end",
            Some("Anschluss Ende"),
            Some(ParameterKind::Connection)
        )]
    );
    assert_eq!(
        named("wall-003"),
        [
            (
                "references.connections",
                Some("Anschlüsse"),
                Some(ParameterKind::Connections)
            ),
            ("placement.axis", Some("Achse"), Some(ParameterKind::Axis)),
        ]
    );
    let ending = &entry(&changes.entries, "wall-002").parameters[0];
    assert_eq!(
        (&ending.before, &ending.after),
        (
            &ParameterState::Missing,
            &ParameterState::Set {
                value: json!([{ "wallRef": "wall-004", "end": "start" }])
            }
        )
    );
}

/// wall-001 with window-001, in it freeform-001 and in that freeform-002: each has an entry with
/// its host, by which the UI puts it under that one (#641).
#[test]
fn each_level_deleted_with_a_wall_has_an_entry_of_its_own() {
    let user_data = UserDataFolder::new();
    let folder = fixture_project("valid-wall-nested-subblocks");
    git2::Repository::init(folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = orchestrator(&user_data);
    orchestrator.open_project(folder.path()).unwrap();
    orchestrator.model_commit("Kette", "").unwrap();

    assert_accepted(
        &orchestrator
            .delete_objects(&["wall-001".to_string()])
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();
    let entries: Vec<_> = changes
        .entries
        .iter()
        .map(|entry| {
            assert_eq!(entry.operation, ChangeOperation::Deleted);
            let host = entry.host_id.as_deref();
            (entry.entity_id.as_str(), entry.name.as_str(), host)
        })
        .collect();
    assert_eq!(
        entries,
        [
            ("freeform-001", "Freiform", Some("window-001")),
            ("freeform-002", "Freiform", Some("freeform-001")),
            ("wall-001", "Wand", None),
            ("window-001", "Fenster", Some("wall-001")),
        ]
    );
}

/// The Walking Line of a moved stair is named „Lauflinie“ and shown like an axis (#609).
#[test]
fn the_walking_line_of_a_stair_has_a_label_and_kind() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let storey = |id: Option<&str>, name: &str, elevation: f64| StoreyEntry {
        id: id.map(str::to_string),
        name: name.to_string(),
        elevation,
        height: 2.8,
    };
    assert_accepted(
        &orchestrator
            .change_storeys(&[
                storey(Some("storey-ground"), "Erdgeschoss", 0.0),
                storey(None, "Obergeschoss", 2.8),
            ])
            .unwrap(),
    );
    let parameters = orchestrator.tool_presets("stair").unwrap();
    assert_accepted(
        &orchestrator
            .create_stair(&NewStair {
                base_storey: "storey-ground".to_string(),
                top_storey: "storey-001".to_string(),
                walking_line: vec![[1.0, 2.0], [5.2, 2.0]],
                parameters,
            })
            .unwrap(),
    );
    orchestrator.model_commit("Treppe", "").unwrap();

    assert_accepted(
        &orchestrator
            .move_objects(&["stair-001".to_string()], [0.0, 1.0])
            .unwrap(),
    );

    let changes = orchestrator.working_changes().unwrap();
    let [line] = &entry(&changes.entries, "stair-001").parameters[..] else {
        panic!("expected only the Walking Line, got {changes:?}");
    };
    assert_eq!(
        (line.path.as_str(), line.label.as_deref(), line.kind),
        (
            "placement.walkingLine",
            Some("Lauflinie"),
            Some(ParameterKind::Axis)
        )
    );
}

#[test]
fn a_model_commit_leaves_no_working_changes() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    raise_wall_to_3_m(&mut orchestrator);

    orchestrator.model_commit("Wand höher", "").unwrap();

    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0), 2.8 m high, in its
/// first Model Commit.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    assert_eq!(orchestrator.working_changes().unwrap().entries, []);
    orchestrator
}

/// „Einstellungen ändern“: wall-001 gets the height 3 m.
fn raise_wall_to_3_m(orchestrator: &mut Orchestrator) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
}

fn entry<'a>(entries: &'a [WorkingChange], entity_id: &str) -> &'a WorkingChange {
    entries
        .iter()
        .find(|entry| entry.entity_id == entity_id)
        .unwrap_or_else(|| panic!("expected a Working Change of {entity_id}, got {entries:?}"))
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator(user_data)
}
