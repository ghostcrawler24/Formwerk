//! The binary format of the display meshes (#619): what `meshes(keys)` answers and what the
//! disk cache is to hold. The first test pins it byte by byte; the Golden File
//! `app/tests/parity/meshes.bin` (ADR 0001, Paritäts-Seam) holds the answer for a small project,
//! which `app/tests/mesh-bytes.test.ts` reads with the reader of the UI. The triangles of the
//! floor plan (#662) are another kind of layer in the same format, pinned here and in
//! `app/tests/parity/plan-meshes.bin` the same way. Write both anew with
//! `FORMWERK_UPDATE_PARITY=1 cargo test -p application-orchestrator --test mesh_bytes`.

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, fs};

use application_orchestrator::{
    FoundMeshes, MeshBytesError, MeshGeometry, NewSlab, NewSlabCutout, Orchestrator, OutlinePoint,
    ParameterSetting, ParameterValue, PlanGeometry, PlanPolygon, SceneFaceGroup,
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
        plans: Vec::new(),
        missing: vec!["c3".to_string()],
    }
}

/// [`found`] with two floor plans, the second without anything.
fn found_with_plans() -> FoundMeshes {
    let plan = PlanGeometry {
        anchor: [2600000.25, -1.5],
        positions: vec![0.0, 0.0, 4.0, 0.0, 4.0, 0.25, 0.0, 0.0, 4.0, 0.0, 4.0, 0.5],
        indices: vec![0, 1, 2, 3, 4, 5],
        fills: vec![PlanPolygon {
            first_vertex: 0,
            vertex_count: 3,
            start: 0,
            count: 3,
        }],
        outlines: vec![PlanPolygon {
            first_vertex: 3,
            vertex_count: 3,
            start: 3,
            count: 3,
        }],
        areas: Vec::new(),
    };
    FoundMeshes {
        plans: vec![
            ("d4".to_string(), Arc::new(plan)),
            ("e5".to_string(), Arc::default()),
        ],
        ..found()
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

/// What the header of [`found_with_plans`] has after that of [`found`].
const HEADER_OF_PLANS: &str = concat!(
    r#","plans":[{"geometryKey":"d4","anchor":[2600000.25,-1.5],"#,
    r#""fills":[{"firstVertex":0,"vertexCount":3,"start":0,"count":3}],"#,
    r#""outlines":[{"firstVertex":3,"vertexCount":3,"start":3,"count":3}],"#,
    r#""positions":{"offset":27,"length":12},"indices":{"offset":39,"length":6}},"#,
    r#"{"geometryKey":"e5","anchor":[0.0,0.0],"fills":[],"outlines":[],"#,
    r#""positions":{"offset":45,"length":0},"indices":{"offset":45,"length":0}}]}"#
);

fn header_with_plans() -> String {
    format!("{}{HEADER_OF_PLANS}", HEADER.strip_suffix('}').unwrap())
}

/// The numbers of [`found_with_plans`] in their order.
fn numbers_with_plans() -> Vec<[u8; 4]> {
    let positions: [f32; 12] = [0.0, 0.0, 4.0, 0.0, 4.0, 0.25, 0.0, 0.0, 4.0, 0.0, 4.0, 0.5];
    let mut numbers = numbers();
    numbers.extend(positions.map(f32::to_le_bytes));
    numbers.extend([0_u32, 1, 2, 3, 4, 5].map(u32::to_le_bytes));
    numbers
}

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
fn floor_plans_come_after_the_meshes_and_change_nothing_about_their_bytes() {
    let bytes = found_with_plans().to_bytes();

    assert_eq!(bytes, bytes_of(&header_with_plans(), &numbers_with_plans()));
    assert_eq!(FoundMeshes::from_bytes(&bytes), Ok(found_with_plans()));
    for length in 0..bytes.len() {
        assert_eq!(
            FoundMeshes::from_bytes(&bytes[..length]),
            Err(MeshBytesError::Truncated),
            "the first {length} of {} bytes",
            bytes.len()
        );
    }
}

/// The areas in the header of [`found_with_plans`] with `areas`, after the outlines of its first
/// floor plan.
fn header_with_areas(areas: &str) -> String {
    let outlines = r#""outlines":[{"firstVertex":3,"vertexCount":3,"start":3,"count":3}]"#;
    header_with_plans().replacen(outlines, &format!(r#"{outlines},"areas":{areas}"#), 1)
}

#[test]
fn the_header_names_the_areas_of_a_floor_plan_only_where_an_outline_has_cut_outs() {
    let mut found = found_with_plans();
    let mut plan = PlanGeometry::clone(&found.plans[0].1);
    plan.areas = plan.fills.clone();
    found.plans[0].1 = Arc::new(plan);

    let bytes = found.to_bytes();

    let areas = r#"[{"firstVertex":0,"vertexCount":3,"start":0,"count":3}]"#;
    assert_eq!(
        bytes,
        bytes_of(&header_with_areas(areas), &numbers_with_plans())
    );
    assert_eq!(FoundMeshes::from_bytes(&bytes), Ok(found));

    for (areas, what) in [
        (
            r#"[{"firstVertex":0,"vertexCount":3,"start":6,"count":3}]"#,
            "indices behind the last",
        ),
        (
            r#"[{"firstVertex":0,"vertexCount":3,"start":0,"count":3},{"firstVertex":0,"vertexCount":3,"start":0,"count":3}]"#,
            "two areas for one outline",
        ),
    ] {
        let read =
            FoundMeshes::from_bytes(&bytes_of(&header_with_areas(areas), &numbers_with_plans()));
        assert!(
            matches!(read, Err(MeshBytesError::Damaged { .. })),
            "{what}: {read:?}"
        );
    }
}

#[test]
fn lengths_of_a_floor_plan_that_do_not_fit_together_are_refused() {
    let header = header_with_plans();
    for (from, to, what) in [
        (
            r#""offset":27,"length":12},"indices":{"offset":39,"length":6"#,
            r#""offset":27,"length":11},"indices":{"offset":38,"length":7"#,
            "half a point",
        ),
        (
            r#""offset":27,"length":12},"indices":{"offset":39,"length":6"#,
            r#""offset":27,"length":14},"indices":{"offset":41,"length":4"#,
            "no whole triangles",
        ),
        (
            r#""firstVertex":3,"vertexCount":3"#,
            r#""firstVertex":4,"vertexCount":3"#,
            "vertices behind the last",
        ),
        (
            r#""start":3,"count":3"#,
            r#""start":6,"count":3"#,
            "indices behind the last",
        ),
        (
            r#""start":3,"count":3"#,
            r#""start":3,"count":2"#,
            "a polygon of no whole triangles",
        ),
    ] {
        assert!(header.contains(from), "{from}");
        let bytes = bytes_of(&header.replacen(from, to, 1), &numbers_with_plans());
        let read = FoundMeshes::from_bytes(&bytes);
        assert!(
            matches!(read, Err(MeshBytesError::Damaged { .. })),
            "{what}: {read:?}"
        );
    }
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

/// A wall of 4 m along x and a slab under it in an orchestrator with the fake engine, whose
/// meshes are the same on every computer.
fn small_project(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    hide_machine_git_configuration();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    let walled = orchestrator
        .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
        .unwrap();
    assert_accepted(&walled);
    let slabbed = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline: ring([[0.0, 1.0], [4.0, 1.0], [4.0, 3.0], [0.0, 3.0]]),
            parameters: vec![ParameterSetting::number("thickness", 0.25)],
        })
        .unwrap();
    assert_accepted(&slabbed);
    (orchestrator, folder)
}

fn ring(points: [[f64; 2]; 4]) -> Vec<OutlinePoint> {
    points
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec()
}

/// The Golden File `name` of the UI holds `found`.
#[track_caller]
fn assert_golden(name: &str, found: &FoundMeshes) {
    let bytes = found.to_bytes();
    assert_eq!(FoundMeshes::from_bytes(&bytes).as_ref(), Ok(found));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/tests/parity")
        .join(name);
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

/// The small project and a key nobody knows.
#[test]
fn the_golden_file_of_the_ui_holds_the_meshes_of_a_small_project() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _folder) = small_project(&user_data);
    let meshes = orchestrator
        .project_state()
        .unwrap()
        .all_storeys_scene
        .meshes;
    let shown: Vec<&str> = meshes.iter().map(|mesh| mesh.entity_id.as_str()).collect();
    assert_eq!(shown, ["wall-001", "slab-001"]);
    let mut keys: Vec<String> = meshes.iter().map(|mesh| mesh.mesh_key.clone()).collect();
    keys.push("0".repeat(32));

    let found = orchestrator.mesh_store().meshes(&keys);

    assert_eq!(found.meshes.len(), 2);
    assert_golden("meshes.bin", &found);
}

/// The small project with a cut-out in its slab, which is hatched: its floor plans and the mesh
/// of the wall.
#[test]
fn the_golden_file_of_the_ui_holds_the_floor_plans_of_a_small_project() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = small_project(&user_data);
    let cut = orchestrator
        .create_slab_cutout(&NewSlabCutout {
            slab_id: "slab-001".to_string(),
            ring: ring([[1.0, 1.5], [2.0, 1.5], [2.0, 2.5], [1.0, 2.5]]),
        })
        .unwrap();
    assert_accepted(&cut);
    let pattern = cut.state.scenes[0].cut_polygons[0].hatch_pattern_id.clone();
    let hatched = orchestrator
        .change_object_parameters(
            &["slab-001".to_string()],
            &[ParameterSetting {
                key: "coverHatchRef".to_string(),
                value: Some(ParameterValue::Text(pattern)),
            }],
        )
        .unwrap();
    assert_accepted(&hatched);
    let scene = &hatched.state.scenes[0];
    let mut keys = vec![scene.meshes[0].mesh_key.clone()];
    for plan in scene.plan_keys.iter().flatten() {
        keys.extend(plan.geometry_key.clone());
    }

    let found = orchestrator.mesh_store().meshes(&keys);

    assert_eq!((found.meshes.len(), found.plans.len()), (1, 2));
    // The wall is cut, the slab has its hatch: a ring of 4 + 7 points round the cut-out.
    let polygons: Vec<_> = found
        .plans
        .iter()
        .map(|(_, plan)| (plan.fills.len(), plan.outlines.len()))
        .collect();
    assert_eq!(polygons, [(1, 1), (1, 1)]);
    assert_eq!(found.plans[1].1.fills[0].vertex_count, 11);
    // Filled itself, the slab leaves the cut-out open too: with the triangles of its hatch.
    assert!(found.plans[0].1.areas.is_empty());
    assert_eq!(found.plans[1].1.areas, found.plans[1].1.fills);
    assert_golden("plan-meshes.bin", &found);
}
