//! The binary format of the display meshes (#619): what `meshes(keys)` answers and what the
//! disk cache is to hold. The first test pins it byte by byte; the Golden File
//! `app/tests/parity/meshes.bin` (ADR 0001, Paritäts-Seam) holds the answer for a small project,
//! which `app/tests/mesh-bytes.test.ts` reads with the reader of the UI. Write it anew with
//! `FORMWERK_UPDATE_PARITY=1 cargo test -p application-orchestrator --test mesh_bytes`.

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, fs};

use application_orchestrator::{
    FoundMeshes, MeshBytesError, MeshGeometry, NewSlab, OutlinePoint, ParameterSetting,
    SceneFaceGroup,
};

mod support;
use support::parity::UPDATE_PARITY;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    orchestrator_with, wall_from,
};

/// Two meshes, the second without anything, and a missing key.
fn found() -> FoundMeshes {
    let triangle = MeshGeometry {
        positions: vec![0.0, 0.0, 0.0, 1.5, 0.0, 0.0, 0.0, -2.0, 0.0],
        normals: [0.0, 0.0, 1.0].repeat(3),
        indices: vec![0, 1, 2],
        groups: vec![SceneFaceGroup {
            name: "höhe".to_string(),
            start: 0,
            count: 3,
            surface_id: None,
        }],
        edges: vec![0.0, 0.0, 0.0, 1.5, 0.0, 0.0],
    };
    FoundMeshes {
        meshes: vec![
            ("a1".to_string(), Arc::new(triangle)),
            ("b2".to_string(), Arc::default()),
        ],
        missing: vec!["c3".to_string()],
    }
}

/// The header of [`found`].
const HEADER: &str = concat!(
    r#"{"meshes":[{"meshKey":"a1","#,
    r#""groups":[{"name":"höhe","start":0,"count":3,"surfaceId":null}],"#,
    r#""positions":{"offset":0,"length":9},"normals":{"offset":9,"length":9},"#,
    r#""indices":{"offset":18,"length":3},"edges":{"offset":21,"length":6}},"#,
    r#"{"meshKey":"b2","groups":[],"#,
    r#""positions":{"offset":27,"length":0},"normals":{"offset":27,"length":0},"#,
    r#""indices":{"offset":27,"length":0},"edges":{"offset":27,"length":0}}],"#,
    r#""missing":["c3"]}"#
);

/// The format written by hand: identifier, version, length of the header, the header filled up
/// to 4 bytes, `numbers`.
fn bytes_of(header: &str, numbers: &[[u8; 4]]) -> Vec<u8> {
    let mut bytes = b"FWMB".to_vec();
    bytes.extend([1, 0, 0, 0]);
    bytes.extend((header.len() as u32).to_le_bytes());
    bytes.extend(header.as_bytes());
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
    bytes.extend(numbers.concat());
    bytes
}

/// The numbers of [`found`] in their order.
fn numbers() -> Vec<[u8; 4]> {
    let floats = |values: &[f32]| values.iter().map(|value| value.to_le_bytes()).collect();
    [
        floats(&[0.0, 0.0, 0.0, 1.5, 0.0, 0.0, 0.0, -2.0, 0.0]),
        floats(&[0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0]),
        vec![[0, 0, 0, 0], [1, 0, 0, 0], [2, 0, 0, 0]],
        floats(&[0.0, 0.0, 0.0, 1.5, 0.0, 0.0]),
    ]
    .concat()
}

#[test]
fn the_format_is_an_identifier_a_version_a_json_header_and_the_numbers_of_each_mesh() {
    let bytes = found().to_bytes();

    assert_eq!(bytes, bytes_of(HEADER, &numbers()));
    assert_eq!(bytes[..4], *b"FWMB");
    assert_eq!(FoundMeshes::from_bytes(&bytes), Ok(found()));

    let nothing = FoundMeshes::default();
    assert_eq!(
        nothing.to_bytes(),
        bytes_of(r#"{"meshes":[],"missing":[]}"#, &[])
    );
    assert_eq!(FoundMeshes::from_bytes(&nothing.to_bytes()), Ok(nothing));
}

#[test]
fn bytes_of_another_kind_or_version_are_refused() {
    let bytes = found().to_bytes();

    let mut foreign = bytes.clone();
    foreign[..4].copy_from_slice(b"glTF");
    assert_eq!(
        FoundMeshes::from_bytes(&foreign),
        Err(MeshBytesError::UnknownFormat)
    );

    let mut newer = bytes;
    newer[4] = 2;
    let refused = FoundMeshes::from_bytes(&newer).unwrap_err();
    assert_eq!(refused, MeshBytesError::OtherVersion { found: 2 });
    assert_eq!(
        refused.to_string(),
        "Die Mesh-Daten haben die Formatversion 2, lesbar ist nur 1."
    );
}

#[test]
fn bytes_that_end_anywhere_too_early_are_refused() {
    let bytes = found().to_bytes();

    for length in 0..bytes.len() {
        assert_eq!(
            FoundMeshes::from_bytes(&bytes[..length]),
            Err(MeshBytesError::Truncated),
            "the first {length} of {} bytes",
            bytes.len()
        );
    }
}

#[test]
fn lengths_that_do_not_fit_together_are_refused() {
    let read = |header: &str| FoundMeshes::from_bytes(&bytes_of(header, &numbers()));
    let replaced = |from: &str, to: &str| {
        assert!(HEADER.contains(from), "{from}");
        read(&HEADER.replacen(from, to, 1))
    };
    let damaged = |read: Result<FoundMeshes, MeshBytesError>, what: &str| {
        assert!(
            matches!(read, Err(MeshBytesError::Damaged { .. })),
            "{what}: {read:?}"
        );
    };
    assert_eq!(read(HEADER), Ok(found()));

    damaged(read("{"), "no JSON");
    damaged(read("{}"), "a header without its fields");
    damaged(read(r#"{"meshes":[],"missing":[]}"#), "numbers of no mesh");
    damaged(
        replaced(r#""offset":9,"length":9"#, r#""offset":8,"length":9"#),
        "sections over one another",
    );
    damaged(
        replaced(
            r#""offset":0,"length":9},"normals":{"offset":9,"length":9"#,
            r#""offset":0,"length":6},"normals":{"offset":6,"length":12"#,
        ),
        "more normals than positions",
    );
    damaged(
        replaced(
            r#""offset":18,"length":3},"edges":{"offset":21,"length":6"#,
            r#""offset":18,"length":6},"edges":{"offset":24,"length":3"#,
        ),
        "half an edge",
    );
    damaged(
        replaced(r#""start":0,"count":3"#, r#""start":3,"count":3"#),
        "a group behind the indices",
    );
    // Also a length no file can have must not end the app.
    for length in ["28", "4611686018427387904", "18446744073709551615"] {
        assert_eq!(
            replaced(
                r#""offset":0,"length":9"#,
                &format!(r#""offset":0,"length":{length}"#)
            ),
            Err(MeshBytesError::Truncated)
        );
    }
}

/// A wall of 4 m along x and a slab under it, and a key nobody knows. The meshes are those of
/// the fake engine, the same on every computer.
#[test]
fn the_golden_file_of_the_ui_holds_the_meshes_of_a_small_project() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let walled = orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    assert_accepted(&walled);
    let corner = |point| OutlinePoint {
        point,
        bulge: 0.0,
        edge_angle: None,
    };
    let slabbed = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: [[0.0, 1.0], [4.0, 1.0], [4.0, 3.0], [0.0, 3.0]]
                .map(corner)
                .to_vec(),
            parameters: vec![ParameterSetting::number("thickness", 0.25)],
        })
        .unwrap();
    assert_accepted(&slabbed);
    let meshes = &slabbed.state.all_storeys_scene.meshes;
    let shown: Vec<&str> = meshes.iter().map(|mesh| mesh.entity_id.as_str()).collect();
    assert_eq!(shown, ["wall-001", "slab-001"]);
    let mut keys: Vec<String> = meshes.iter().map(|mesh| mesh.mesh_key.clone()).collect();
    keys.push("0".repeat(32));

    let found = orchestrator.mesh_store().meshes(&keys);
    let bytes = found.to_bytes();

    assert_eq!(found.meshes.len(), 2);
    assert_eq!(FoundMeshes::from_bytes(&bytes).as_ref(), Ok(&found));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../app/tests/parity/meshes.bin");
    if env::var_os(UPDATE_PARITY).is_some() {
        fs::write(&path, &bytes).expect("the Golden File should be writable");
    }
    assert!(
        fs::read(&path).unwrap_or_default() == bytes,
        "{} is out of date. Write it anew with \
         `{UPDATE_PARITY}=1 cargo test -p application-orchestrator --test mesh_bytes`.",
        path.display()
    );
}
