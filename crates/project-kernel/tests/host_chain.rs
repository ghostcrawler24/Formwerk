//! The chain of hosts (`references.hostRef`, ADR 0022) at Seam A (ADR 0001): every 3D Object
//! may be a host, at any depth; a circle of hosts and a Subblock outside the folder of its
//! topmost Block are Validation Errors with a code.

use std::path::Path;

use project_kernel::{
    HostChain, ProjectSnapshot, ValidationSeverity, load_project, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn fixture(name: &str) -> ProjectSnapshot {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    load_project(folder).expect("fixture should load")
}

/// The Validation Errors of `snapshot`: the ID of the entity, the code and the message.
fn errors(snapshot: &ProjectSnapshot) -> Vec<(String, Option<String>, String)> {
    validate_project(snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            (
                diagnostic.project_entity_id().unwrap_or("").to_string(),
                diagnostic.code().map(str::to_string),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

fn error(id: &str, code: Option<&str>, message: &str) -> (String, Option<String>, String) {
    (id.into(), code.map(str::to_string), message.into())
}

/// The IDs of the hosts of `id`, from its own up, and the ID of its topmost Block.
fn chain<'a>(snapshot: &'a ProjectSnapshot, id: &str) -> (Vec<&'a str>, Option<&'a str>) {
    let chain = HostChain::of(snapshot, snapshot.first_object(id).expect("a 3D Object"));
    let hosts = chain.hosts().iter().map(|host| host.id()).collect();
    (hosts, chain.top().map(|top| top.id()))
}

/// The wall and the window of `valid-wall-hosted-opening` with the records `more` beside them.
fn project_with(more: &[(&str, Value)]) -> ProjectSnapshot {
    let project = ProjectFixture::empty_project();
    for (path, text) in [
        (
            "objects/wall-001/object.json",
            include_str!(
                "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"
            ),
        ),
        (
            "objects/wall-001/window-001.json",
            include_str!(
                "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
            ),
        ),
    ] {
        project.write(path, text);
    }
    for (path, record) in more {
        project.write(path, record.to_string());
    }
    load_project(project.path()).expect("the project loads")
}

/// The record of the Subblock `id` of the kind `kind` in `host`.
fn subblock(id: &str, kind: &str, host: &str, parameters: Value) -> Value {
    json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": kind,
        "role": "subblock",
        "layerRef": "layer-001",
        "references": { "hostRef": host },
        "placement": { "coordinateFrame": "host" },
        "parameters": parameters
    })
}

#[test]
fn a_chain_over_every_level_flat_in_the_folder_of_its_block_is_valid() {
    let snapshot = fixture("valid-wall-nested-subblocks");

    assert_eq!(errors(&snapshot), []);
    assert_eq!(
        chain(&snapshot, "freeform-002"),
        (
            vec!["freeform-001", "window-001", "wall-001"],
            Some("wall-001")
        )
    );
    assert_eq!(chain(&snapshot, "wall-001"), (vec![], Some("wall-001")));
}

#[test]
fn an_object_is_a_subblock_and_a_host_like_a_freeform() {
    let parameters = json!({ "kind": "assetReference", "assetRef": "asset-001" });
    let snapshot = project_with(&[
        (
            "assets/asset-001/asset.json",
            json!({
                "id": "asset-001",
                "recordSchemaVersion": 1,
                "type": "importedAsset",
                "name": "Handle"
            }),
        ),
        (
            "objects/wall-001/generic-001.json",
            subblock("generic-001", "genericObject", "window-001", parameters),
        ),
        (
            "objects/wall-001/freeform-001.json",
            subblock(
                "freeform-001",
                "freeform",
                "generic-001",
                json!({ "size": [0.1, 0.1, 0.1] }),
            ),
        ),
    ]);

    assert_eq!(errors(&snapshot), []);
}

#[test]
fn each_member_of_a_circle_of_hosts_is_an_error_that_names_the_way_round() {
    let snapshot = fixture("invalid-host-cycle");

    // `freeform-003` hangs on the circle without being part of it.
    assert_eq!(
        errors(&snapshot),
        [
            error(
                "freeform-001",
                Some("hostCycle"),
                "subblock freeform-001 sits in itself through references.hostRef: \
                 freeform-001 -> freeform-002 -> freeform-001",
            ),
            error(
                "freeform-002",
                Some("hostCycle"),
                "subblock freeform-002 sits in itself through references.hostRef: \
                 freeform-002 -> freeform-001 -> freeform-002",
            ),
            error(
                "freeform-004",
                Some("hostCycle"),
                "subblock freeform-004 sits in itself through references.hostRef: \
                 freeform-004 -> freeform-004",
            ),
        ]
    );
    assert_eq!(
        chain(&snapshot, "freeform-003"),
        (vec!["freeform-001", "freeform-002"], None)
    );
}

#[test]
fn a_circle_of_blocks_is_an_error_too() {
    let mut first = subblock(
        "freeform-001",
        "freeform",
        "freeform-002",
        json!({ "size": [1.0, 1.0, 1.0] }),
    );
    first["role"] = json!("block");
    first["references"]["baseStorey"] = json!("storey-ground");
    let mut second = first.clone();
    second["id"] = json!("freeform-002");
    second["references"]["hostRef"] = json!("freeform-001");
    let snapshot = project_with(&[
        ("objects/freeform-001/object.json", first),
        ("objects/freeform-002/object.json", second),
    ]);

    let codes: Vec<_> = errors(&snapshot)
        .into_iter()
        .map(|(id, code, _)| (id, code))
        .collect();
    assert_eq!(
        codes,
        [
            // As Blocks they must not name a host in the first place (#642).
            ("freeform-001".into(), Some("blockWithHost".into())),
            ("freeform-001".into(), Some("hostCycle".into())),
            ("freeform-002".into(), Some("blockWithHost".into())),
            ("freeform-002".into(), Some("hostCycle".into())),
        ]
    );
}

#[test]
fn a_subblock_outside_the_folder_of_its_topmost_block_is_an_error_that_names_the_right_one() {
    let snapshot = fixture("invalid-subblock-folder");

    assert_eq!(
        errors(&snapshot),
        [
            error(
                "window-001",
                Some("subblockOutsideBlockFolder"),
                "subblock window-001 must lie in the folder of its topmost Block wall-001: \
                 objects/wall-001/window-001.json, not objects/wall-002/window-001.json",
            ),
            error(
                "freeform-001",
                Some("subblockOutsideBlockFolder"),
                "subblock freeform-001 must lie in the folder of its topmost Block wall-001: \
                 objects/wall-001/freeform-001.json, not objects/window-001/freeform-001.json",
            ),
        ]
    );
}

#[test]
fn a_chain_with_a_missing_host_reports_only_the_missing_host() {
    let size = json!({ "size": [0.1, 0.1, 0.1] });
    let snapshot = project_with(&[
        (
            "objects/wall-001/freeform-001.json",
            subblock("freeform-001", "freeform", "window-009", size.clone()),
        ),
        (
            "objects/wall-002/freeform-002.json",
            subblock("freeform-002", "freeform", "freeform-001", size),
        ),
    ]);

    assert_eq!(
        errors(&snapshot),
        [error(
            "freeform-001",
            None,
            "subblock freeform-001 references missing host Block window-009",
        )]
    );
    assert_eq!(
        chain(&snapshot, "freeform-002"),
        (vec!["freeform-001"], None)
    );
}

#[test]
fn a_window_still_requires_a_wall_and_a_wall_is_never_a_subblock() {
    let mut window: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
    ))
    .unwrap();
    window["id"] = json!("window-002");
    window["references"]["hostRef"] = json!("window-001");
    let mut wall: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/object.json"
    ))
    .unwrap();
    wall["id"] = json!("wall-002");
    wall["role"] = json!("subblock");
    wall["references"]["hostRef"] = json!("wall-001");
    let snapshot = project_with(&[
        ("objects/wall-001/window-002.json", window),
        ("objects/wall-001/wall-002.json", wall),
    ]);

    assert_eq!(
        errors(&snapshot),
        [
            error("wall-002", None, "wall objects must use role block"),
            error(
                "window-002",
                None,
                "window subblock window-002 requires a wall host, got window host window-001",
            ),
        ]
    );
}

/// A Subblock that is no window or door cuts nothing out of its wall, so a wall opening beside
/// it is checked as before, whatever its record says.
#[test]
fn a_freeform_in_a_wall_is_no_opening_that_a_window_overlaps() {
    let window: Value = serde_json::from_str(include_str!(
        "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
    ))
    .unwrap();
    let mut parameters = window["parameters"].clone();
    parameters["size"] = json!([1.0, 0.2, 1.0]);
    let snapshot = project_with(&[(
        "objects/wall-001/freeform-001.json",
        subblock("freeform-001", "freeform", "wall-001", parameters),
    )]);

    assert_eq!(errors(&snapshot), []);
}
