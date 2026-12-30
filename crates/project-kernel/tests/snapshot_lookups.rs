//! Lookups in the `ProjectSnapshot` (#495) at Seam A (ADR 0001): a Project Record by its
//! path, and Storeys, 3D Objects and CAD Attributes by their ID, are what a walk through the
//! lists of the snapshot finds, also with duplicate and unknown IDs and on a state a change
//! made.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use project_kernel::{
    CadAttribute, CadAttributeKind, ChangeSource, ChangeStatus, NewWall, Object3d,
    ParameterSetting, ParameterValue, ProjectChange, ProjectSnapshot, RecordRestoration,
    WallConnections, apply_change_to, load_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WALL: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json");
const WINDOW: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json");
const DOOR: &str =
    include_str!("../../../fixtures/valid-wall-hosted-opening/objects/wall-001/door-001.json");

/// The wall `wall-001` with its window and its door.
fn wall_with_openings() -> ProjectFixture {
    let fixture = ProjectFixture::new();
    fixture.write("objects/wall-001/object.json", WALL);
    fixture.write("objects/wall-001/window-001.json", WINDOW);
    fixture.write("objects/wall-001/door-001.json", DOOR);
    fixture
}

/// [`wall_with_openings`], but three records with the ID `wall-001`, two Storeys
/// `storey-ground`, and the ID `layer-001` at two Layers and a Surface.
fn duplicate_ids() -> ProjectFixture {
    let fixture = wall_with_openings();
    let named = |name: &str| WALL.replace("Wall With Hosted Openings", name);
    fixture.write("objects/a/wall-001.json", named("First"));
    fixture.write("objects/m/wall-001.json", named("Middle"));
    fixture.write("objects/wall-001/object.json", named("Last"));
    fixture.write(
        "storeys.json",
        r#"{"recordSchemaVersion":1,"type":"storeyCollection","storeys":[{"id":"storey-ground","name":"First","elevation":0},{"id":"storey-ground","name":"Last","elevation":3}]}"#,
    );
    fixture.write(
        "cad/layers.json",
        r#"{"recordSchemaVersion":1,"entries":[{"id":"layer-001","name":"First Layer","visible":true},{"id":"layer-001","name":"Last Layer","visible":true}]}"#,
    );
    fixture.write(
        "cad/surfaces.json",
        r##"{"recordSchemaVersion":1,"entries":[{"id":"layer-001","name":"Surface","color":"#ffffff","texture":null,"textureSize":[1,1],"roughness":1,"metalness":0,"transparency":0}]}"##,
    );
    fixture
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Number(value)),
    }
}

fn names<'s>(objects: impl IntoIterator<Item = &'s Object3d>) -> Vec<&'s str> {
    objects.into_iter().filter_map(Object3d::name).collect()
}

/// Every lookup of `snapshot` finds, for each ID and path it holds and for unknown ones, the
/// very entries a walk through its lists finds.
fn assert_lookups_match_the_lists(snapshot: &ProjectSnapshot) {
    fn same<T>(found: Option<&T>, expected: Option<&T>) -> bool {
        found.map(std::ptr::from_ref) == expected.map(std::ptr::from_ref)
    }

    let paths = snapshot
        .records()
        .iter()
        .map(|record| record.relative_path().to_path_buf())
        .chain([PathBuf::from("objects/missing.json"), PathBuf::new()]);
    for path in paths {
        let expected = snapshot
            .records()
            .iter()
            .find(|record| record.relative_path() == path);
        assert!(same(snapshot.record(&path), expected), "{path:?}");
    }

    let ids: BTreeSet<&str> = snapshot
        .objects()
        .iter()
        .flat_map(|object| [Some(object.id()), object.host_reference()])
        .flatten()
        .chain(snapshot.storeys().iter().map(|storey| storey.id()))
        .chain(snapshot.cad_attributes().iter().map(CadAttribute::id))
        .chain(["unknown-001", ""])
        .collect();
    for id in ids {
        let objects = || snapshot.objects().iter().filter(|object| object.id() == id);
        assert!(same(snapshot.first_object(id), objects().next()), "{id}");
        assert!(
            same(snapshot.last_object(id), objects().next_back()),
            "{id}"
        );
        assert!(snapshot.objects_with_id(id).eq(objects()), "{id}");
        assert!(
            snapshot.objects_hosted_by([id]).eq(snapshot
                .objects()
                .iter()
                .filter(|object| object.host_reference() == Some(id))),
            "{id}"
        );
        assert!(
            same(
                snapshot.first_storey(id),
                snapshot.storeys().iter().find(|storey| storey.id() == id)
            ),
            "{id}"
        );
        let attributes = || snapshot.cad_attributes().iter().filter(|a| a.id() == id);
        assert!(
            same(snapshot.cad_attribute(id), attributes().next()),
            "{id}"
        );
        for kind in CadAttributeKind::ALL {
            assert!(
                same(
                    snapshot.cad_attribute_of(kind, id),
                    attributes().find(|attribute| attribute.kind() == kind)
                ),
                "{kind:?} {id}"
            );
        }
    }
}

#[test]
fn a_record_is_found_by_its_path_and_an_unknown_path_by_none() {
    let fixture = wall_with_openings();
    let snapshot = load_project(fixture.path()).unwrap();

    let window = snapshot.record("objects/wall-001/window-001.json").unwrap();
    assert_eq!(window.text(), WINDOW);
    assert!(
        snapshot
            .record("objects/wall-001/window-002.json")
            .is_none()
    );
    assert!(snapshot.record("objects/wall-001").is_none());
    assert_lookups_match_the_lists(&snapshot);
}

#[test]
fn duplicate_ids_keep_their_first_and_their_last_position() {
    let fixture = duplicate_ids();
    let snapshot = load_project(fixture.path()).unwrap();

    assert_eq!(names(snapshot.first_object("wall-001")), ["First"]);
    assert_eq!(names(snapshot.last_object("wall-001")), ["Last"]);
    assert_eq!(
        names(snapshot.objects_with_id("wall-001")),
        ["First", "Middle", "Last"]
    );
    assert_eq!(
        snapshot.first_storey("storey-ground").unwrap().name(),
        "First"
    );
    // The Layers come before the Surfaces in the order of the kinds.
    let named = |attribute: Option<&CadAttribute>| attribute.unwrap().name().to_string();
    assert_eq!(named(snapshot.cad_attribute("layer-001")), "First Layer");
    assert_eq!(
        named(snapshot.cad_attribute_of(CadAttributeKind::Layer, "layer-001")),
        "First Layer"
    );
    assert_eq!(
        named(snapshot.cad_attribute_of(CadAttributeKind::Surface, "layer-001")),
        "Surface"
    );
    assert_lookups_match_the_lists(&snapshot);
}

#[test]
fn unknown_ids_find_nothing() {
    let snapshot = load_project(duplicate_ids().path()).unwrap();

    assert!(snapshot.first_object("wall-009").is_none());
    assert!(snapshot.last_object("wall-009").is_none());
    assert_eq!(snapshot.objects_with_id("wall-009").count(), 0);
    assert_eq!(snapshot.objects_hosted_by(["wall-009"]).count(), 0);
    assert!(snapshot.first_storey("storey-009").is_none());
    assert!(snapshot.cad_attribute("layer-009").is_none());
    // An ID of another kind is unknown among the CAD Attributes of the asked kind.
    assert!(
        snapshot
            .cad_attribute_of(CadAttributeKind::LineType, "layer-001")
            .is_none()
    );
}

#[test]
fn hosted_objects_come_once_in_the_order_of_the_project() {
    let fixture = wall_with_openings();
    fixture.write(
        "objects/wall-000/object.json",
        WALL.replace("wall-001", "wall-000"),
    );
    fixture.write(
        "objects/wall-000/window-002.json",
        WINDOW
            .replace("window-001", "window-002")
            .replace("wall-001", "wall-000"),
    );
    let snapshot = load_project(fixture.path()).unwrap();

    let hosted = |hosts: &[&str]| {
        snapshot
            .objects_hosted_by(hosts.iter().copied())
            .map(|object| object.id().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(hosted(&["wall-001"]), ["door-001", "window-001"]);
    assert_eq!(
        hosted(&["wall-001", "wall-000", "wall-001"]),
        ["window-002", "door-001", "window-001"]
    );
    assert_eq!(hosted(&[]), [""; 0]);
}

/// A state after a change finds what a walk through its lists finds, and the same as the
/// project loaded anew from the folder the change was written to.
#[test]
fn a_state_after_a_change_finds_created_deleted_and_renamed_objects() {
    let fixture = wall_with_openings();
    let mut snapshot = load_project(fixture.path()).unwrap();
    let mut apply = |change: &ProjectChange| {
        let check = apply_change_to(&snapshot, change, &ChangeSource::User).unwrap();
        let (outcome, after) = check.into_parts();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
        snapshot = after.expect("an accepted change has a state after it");
        assert_lookups_match_the_lists(&snapshot);
        let loaded = load_project(fixture.path()).unwrap();
        assert_eq!(snapshot.objects(), loaded.objects());
        snapshot.clone()
    };

    let created = apply(&ProjectChange::CreateWall(NewWall {
        base_storey: "storey-ground".to_string(),
        start: [0.0, 5.0],
        end: [4.0, 5.0],
        parameters: vec![number("height", 2.8), number("thickness", 0.24)],
        connections: WallConnections::default(),
    }));
    let wall = created.first_object("wall-002").expect("the new wall");
    assert!(created.record(wall.record_path()).is_some());

    let deleted = apply(&ProjectChange::DeleteObjects(vec!["door-001".to_string()]));
    assert!(deleted.first_object("door-001").is_none());
    assert!(deleted.record("objects/wall-001/door-001.json").is_none());
    assert_eq!(deleted.objects_hosted_by(["wall-001"]).count(), 1);

    let renamed = apply(&ProjectChange::RestoreRecords(vec![
        RecordRestoration {
            path: "objects/wall-001/window-001.json".into(),
            expected: Some(WINDOW.to_string()),
            target: None,
        },
        RecordRestoration {
            path: "objects/wall-001/window-007.json".into(),
            expected: None,
            target: Some(WINDOW.replace("window-001", "window-007")),
        },
    ]));
    assert!(renamed.first_object("window-001").is_none());
    assert_eq!(
        renamed.first_object("window-007").unwrap().record_path(),
        Path::new("objects/wall-001/window-007.json")
    );
    assert!(renamed.first_object("wall-002").is_some());
}
