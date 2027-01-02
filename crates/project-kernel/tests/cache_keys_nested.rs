//! The cache keys along the chain of hosts (ADR 0022, #640) at Seam A (ADR 0001): the key of a
//! Subblock follows every host up to its topmost Block, and the key of a host those of the
//! components in it that change its shape, as their module says. What no nesting touches is
//! held by the golden of `cache_keys.rs`.

use std::collections::BTreeSet;

use project_kernel::{DerivedModel, ProjectSnapshot, derive_project_outputs, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The Project Records of a project by their path.
type Records = Vec<(&'static str, Value)>;

/// The wall `wall-001` with the window `window-001`, in that the Freiform `freeform-001` and in
/// that `freeform-002` (the fixture `valid-wall-nested-subblocks`).
fn nested() -> Records {
    macro_rules! record {
        ($path:literal) => {
            (
                $path,
                serde_json::from_str(include_str!(concat!(
                    "../../../fixtures/valid-wall-nested-subblocks/",
                    $path
                )))
                .expect("the record is JSON"),
            )
        };
    }
    vec![
        record!("objects/wall-001/object.json"),
        record!("objects/wall-001/window-001.json"),
        record!("objects/wall-001/freeform-001.json"),
        record!("objects/wall-001/freeform-002.json"),
    ]
}

fn load(records: &Records) -> ProjectSnapshot {
    let project = ProjectFixture::empty_project();
    for (path, record) in records {
        project.write(path, record.to_string());
    }
    load_project(project.path()).expect("the project loads")
}

/// The cache keys of `snapshot`, each with the ID of its component: `typed` those of the typed
/// parameters, else those of the bounding boxes and the quantities.
fn keys(snapshot: &ProjectSnapshot, typed: bool) -> BTreeSet<(String, String)> {
    let model = DerivedModel::of(snapshot);
    let outputs = derive_project_outputs(snapshot);
    let metadata: Vec<_> = if typed {
        let walls = model.walls().iter().map(|wall| wall.metadata());
        let openings = model.openings().iter().map(|opening| opening.metadata());
        walls.chain(openings).collect()
    } else {
        let bounds = outputs.bounding_geometry().iter();
        let quantities = outputs.quantity_summaries().iter();
        (bounds.map(|output| output.metadata()))
            .chain(quantities.map(|output| output.metadata()))
            .collect()
    };
    metadata
        .into_iter()
        .map(|metadata| {
            (
                metadata.project_entity_id().to_string(),
                metadata.cache_key().to_string(),
            )
        })
        .collect()
}

/// The IDs of the components whose key is another once `id` has another name.
fn following(records: &Records, id: &str, typed: bool) -> Vec<String> {
    let mut changed = records.clone();
    let (_, record) = changed
        .iter_mut()
        .find(|(_, record)| record["id"] == id)
        .expect("the component is in the project");
    record["name"] = json!("Umbenannt");
    let before = keys(&load(records), typed);
    let after = keys(&load(&changed), typed);
    let ids: BTreeSet<_> = after
        .difference(&before)
        .map(|(id, _)| id.clone())
        .collect();
    ids.into_iter().collect()
}

#[test]
fn the_key_of_a_subblock_follows_every_host_up_to_its_block() {
    let records = nested();

    assert_eq!(
        following(&records, "wall-001", false),
        ["freeform-001", "freeform-002", "wall-001", "window-001"]
    );
    assert_eq!(
        following(&records, "window-001", false),
        ["freeform-001", "freeform-002", "window-001"]
    );
    assert_eq!(
        following(&records, "freeform-001", false),
        ["freeform-001", "freeform-002"]
    );
}

#[test]
fn a_freeform_changes_the_key_of_no_host() {
    let records = nested();

    assert_eq!(following(&records, "freeform-002", false), ["freeform-002"]);
    for id in ["freeform-001", "freeform-002"] {
        assert_eq!(following(&records, id, true), Vec::<String>::new());
    }
}

/// The promoted frame (#643) is in the shape of its window, and that in the shape of the wall.
#[test]
fn the_keys_of_window_and_wall_follow_a_promoted_detail() {
    let mut records = nested();
    let part = json!({
        "id": "part-001",
        "recordSchemaVersion": 1,
        "type": "part",
        "role": "subblock",
        "references": { "hostRef": "window-001" },
        "parameters": { "part": "frame", "frame": { "width": 0.09 } }
    });
    records.push(("objects/wall-001/part-001.json", part));
    let mut hook = records[3].1.clone();
    hook["id"] = json!("freeform-003");
    hook["references"]["hostRef"] = json!("part-001");
    records.push(("objects/wall-001/freeform-003.json", hook));

    assert_eq!(
        following(&records, "part-001", true),
        ["wall-001", "window-001"]
    );
    // What sits in the part follows it too; the Freiform in the window does not.
    assert_eq!(
        following(&records, "part-001", false),
        ["freeform-003", "part-001", "window-001"]
    );
    // The part has the box of its host, which hangs on its wall.
    assert_eq!(
        following(&records, "wall-001", false),
        [
            "freeform-001",
            "freeform-002",
            "freeform-003",
            "part-001",
            "wall-001",
            "window-001"
        ]
    );
}

/// The hole a window or door cuts is in the shape of its host, so its kind says that it changes
/// it. A window in a window is an error of the project, but shows a chain of them.
#[test]
fn the_key_of_a_host_follows_what_changes_its_shape_at_any_depth() {
    let mut records = nested();
    let mut inner = records[1].1.clone();
    inner["id"] = json!("window-002");
    inner["references"]["hostRef"] = json!("window-001");
    records.push(("objects/wall-001/window-002.json", inner));

    assert_eq!(
        following(&records, "window-002", true),
        ["wall-001", "window-001"]
    );
    // The quantities of the window are read from its shape too, those of the wall are gross.
    assert_eq!(
        following(&records, "window-002", false),
        ["window-001", "window-002"]
    );

    // Through a Freiform, which does not change its host, nothing reaches the window.
    records.last_mut().expect("the inner window").1["references"]["hostRef"] =
        json!("freeform-001");
    assert_eq!(
        following(&records, "window-002", true),
        Vec::<String>::new()
    );
}

/// A circle of hosts is an error of the project, but its components still have their keys.
#[test]
fn a_circle_of_hosts_has_keys_too() {
    let mut records = nested();
    records[2].1["references"]["hostRef"] = json!("freeform-002");

    assert_eq!(
        following(&records, "freeform-001", false),
        ["freeform-001", "freeform-002"]
    );
}

/// A View of a Storey shows what stands on it with all that sits in it, at any depth.
#[test]
fn a_view_of_a_storey_follows_what_sits_in_its_components() {
    let view_key = |records: &Records, view: &Value| {
        let mut records = records.clone();
        records.push(("views/view-001/view.json", view.clone()));
        let snapshot = load(&records);
        let outputs = derive_project_outputs(&snapshot);
        let geometry = outputs.generated_view_geometry()[0].clone();
        geometry.metadata().cache_key().to_string()
    };
    let view = |excluded: &[&str]| {
        json!({
            "id": "view-001",
            "recordSchemaVersion": 1,
            "type": "view",
            "viewType": "plan",
            "dependencies": { "objectRefs": [], "storeyRefs": ["storey-ground"] },
            "filters": { "includeObjectRefs": [], "excludeObjectRefs": excluded }
        })
    };
    let records = nested();
    for position in 1..4 {
        let mut changed = records.clone();
        changed[position].1["name"] = json!("Umbenannt");
        assert_ne!(
            view_key(&records, &view(&[])),
            view_key(&changed, &view(&[])),
            "{}",
            records[position].0
        );
        // With the wall excluded, nothing in it is shown.
        assert_eq!(
            view_key(&records, &view(&["wall-001"])),
            view_key(&changed, &view(&["wall-001"]))
        );
    }
}
