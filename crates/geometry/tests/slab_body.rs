//! Neutral slab code of `geometry` (ADR 0006, #303), through its public interface: a slab
//! becomes one extrusion of its outline per layer, from its top face down, its faces named
//! `top`, `bottom`, `edge-<n>` and `boundary-<n>` between the layers (ADR 0007, ADR 0013).
//! A piece with a bulge becomes an arc of the profile (#304). Each cut-out is taken out of
//! every layer, its faces named `cutout-<k>-edge-<n>` (#307).

use geometry::{
    DisplayMesh, FaceNames, GeometryError, Plane, Profile, Segment, SlabBody, SlabSlope, Solid,
    SolidDefect,
};
use project_kernel::polygon::Vertex;

mod support;
use support::PrismEngine;

/// An L of six corners, 4 × 3 m without the 2 × 1 m corner at the top right: 10 m².
const L_OUTLINE: [[f64; 2]; 6] = [
    [0.0, 0.0],
    [4.0, 0.0],
    [4.0, 2.0],
    [2.0, 2.0],
    [2.0, 3.0],
    [0.0, 3.0],
];

fn slab(layer_thicknesses: Vec<f64>) -> SlabBody {
    SlabBody {
        entity_id: "slab-001".to_string(),
        outline: L_OUTLINE
            .iter()
            .map(|&point| Vertex { point, bulge: 0.0 })
            .collect(),
        top: 3.0,
        layer_thicknesses,
        cutouts: Vec::new(),
        layer_priorities: Vec::new(),
        layer_kinds: Vec::new(),
        edge_angles: Vec::new(),
        cutout_edge_angles: Vec::new(),
        slope: None,
    }
}

fn edges() -> Vec<String> {
    (1..=6).map(|number| format!("edge-{number}")).collect()
}

#[test]
fn a_slab_of_one_layer_is_its_outline_extruded_from_its_underside_up_to_its_top() {
    assert_eq!(
        slab(vec![0.25]).layer_solids(),
        vec![Solid::Extrude {
            profile: Profile::polygon(2.75, &L_OUTLINE),
            vector: [0.0, 0.0, 0.25],
            names: FaceNames {
                edges: edges(),
                bottom: "bottom".to_string(),
                top: "top".to_string(),
            },
        }]
    );
}

#[test]
fn the_layers_of_a_slab_lie_on_each_other_from_its_top_down() {
    let solids = slab(vec![0.05, 0.2]).layer_solids();

    assert_eq!(
        solids,
        vec![
            Solid::Extrude {
                profile: Profile::polygon(2.95, &L_OUTLINE),
                vector: [0.0, 0.0, 0.05],
                names: FaceNames {
                    edges: edges(),
                    bottom: "boundary-1".to_string(),
                    top: "top".to_string(),
                },
            },
            Solid::Extrude {
                profile: Profile::polygon(2.75, &L_OUTLINE),
                vector: [0.0, 0.0, 0.2],
                names: FaceNames {
                    edges: edges(),
                    bottom: "bottom".to_string(),
                    top: "boundary-1".to_string(),
                },
            },
        ]
    );
}

#[test]
fn the_display_mesh_of_a_slab_groups_its_triangles_by_the_names_of_its_faces() {
    let meshes = slab(vec![0.25])
        .display_meshes(&PrismEngine)
        .expect("the slab should become display meshes");

    assert_eq!(meshes.len(), 1);
    assert_eq!(meshes[0].entity_id, "slab-001");
    let names: Vec<&str> = meshes[0]
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "edge-1", "edge-2", "edge-3", "edge-4", "edge-5", "edge-6", "bottom", "top"
        ]
    );
}

#[test]
fn a_circle_of_two_points_with_bulge_1_becomes_two_half_circles_and_its_area() {
    // #304: round (2, 1) with radius 1, 0.25 m thick, its top at 3 m.
    let circle = SlabBody {
        entity_id: "slab-001".to_string(),
        outline: vec![
            Vertex {
                point: [1.0, 1.0],
                bulge: 1.0,
            },
            Vertex {
                point: [3.0, 1.0],
                bulge: 1.0,
            },
        ],
        top: 3.0,
        layer_thicknesses: vec![0.25],
        cutouts: Vec::new(),
        layer_priorities: Vec::new(),
        layer_kinds: Vec::new(),
        edge_angles: Vec::new(),
        cutout_edge_angles: Vec::new(),
        slope: None,
    };

    let solids = circle.layer_solids();

    let Solid::Extrude { profile, .. } = &solids[0] else {
        panic!("the slab should be an extrusion");
    };
    assert_eq!(
        profile,
        &Profile {
            z: 2.75,
            start: [1.0, 1.0],
            segments: vec![
                Segment::Arc {
                    through: [2.0, 0.0],
                    end: [3.0, 1.0],
                },
                Segment::Arc {
                    through: [2.0, 2.0],
                    end: [1.0, 1.0],
                },
            ],
        }
    );
    assert!((profile.area() - std::f64::consts::PI).abs() < 1e-12);
}

#[test]
fn a_cut_out_is_taken_out_of_every_layer_by_a_body_reaching_beyond_it() {
    // #307: a square hole of 1 m² in the L, through both layers.
    let hole = [[0.5, 0.5], [1.5, 0.5], [1.5, 1.5], [0.5, 1.5]];
    let mut body = slab(vec![0.05, 0.2]);
    body.cutouts = vec![
        hole.iter()
            .map(|&point| Vertex { point, bulge: 0.0 })
            .collect(),
    ];

    let solids = body.layer_solids();

    let cutout_edges: Vec<String> = (1..=4)
        .map(|number| format!("cutout-1-edge-{number}"))
        .collect();
    let Solid::Difference(layer, cutout) = &solids[1] else {
        panic!("the layer should be a difference, is {:?}", solids[1]);
    };
    assert_eq!(
        **layer,
        Solid::Extrude {
            profile: Profile::polygon(2.75, &L_OUTLINE),
            vector: [0.0, 0.0, 0.2],
            names: FaceNames {
                edges: edges(),
                bottom: "bottom".to_string(),
                top: "boundary-1".to_string(),
            },
        }
    );
    let Solid::Extrude {
        profile,
        vector,
        names,
    } = &**cutout
    else {
        panic!("the cut-out should be an extrusion");
    };
    assert!(
        profile.z < 2.75 && profile.z + vector[2] > 2.95,
        "{profile:?} {vector:?}"
    );
    assert_eq!(profile, &Profile::polygon(profile.z, &hole));
    assert_eq!(names.edges, cutout_edges);
    let expected: Vec<&str> = [
        "edge-1",
        "edge-2",
        "edge-3",
        "edge-4",
        "edge-5",
        "edge-6",
        "bottom",
        "boundary-1",
    ]
    .into_iter()
    .chain(cutout_edges.iter().map(String::as_str))
    .collect();
    assert_eq!(solids[1].face_names(), expected);
    assert!(matches!(solids[0], Solid::Difference(..)));
}

// --- slope (#314) --------------------------------------------------------------------------

/// A rectangle of 4 × 3 m from the origin, its top at `top`, with `layer_thicknesses` and a
/// slope of 2 % along x through `[x, 1, height]`, for the layer `layer` or the whole slab.
fn sloped(
    top: f64,
    layer_thicknesses: Vec<f64>,
    x: f64,
    height: f64,
    layer: Option<usize>,
) -> SlabBody {
    SlabBody {
        entity_id: "slab-001".to_string(),
        outline: [[0.0, 0.0], [4.0, 0.0], [4.0, 3.0], [0.0, 3.0]]
            .map(|point| Vertex { point, bulge: 0.0 })
            .to_vec(),
        top,
        layer_thicknesses,
        cutouts: Vec::new(),
        layer_priorities: Vec::new(),
        layer_kinds: Vec::new(),
        edge_angles: Vec::new(),
        cutout_edge_angles: Vec::new(),
        slope: Some(SlabSlope {
            plane: Plane {
                point: [x, 1.0, height],
                normal: [0.02, 0.0, 1.0],
            },
            layer,
        }),
    }
}

/// The volume a closed mesh encloses, from its triangles.
fn volume(mesh: &DisplayMesh) -> f64 {
    let at = |index: u32| -> [f64; 3] {
        let start = index as usize * 3;
        [0, 1, 2].map(|axis| f64::from(mesh.positions[start + axis]))
    };
    mesh.indices
        .chunks(3)
        .map(|triangle| {
            let [a, b, c] = [at(triangle[0]), at(triangle[1]), at(triangle[2])];
            (a[0] * (b[1] * c[2] - b[2] * c[1]) - a[1] * (b[0] * c[2] - b[2] * c[0])
                + a[2] * (b[0] * c[1] - b[1] * c[0]))
                / 6.0
        })
        .sum()
}

/// The lowest and the highest z of the vertices of `meshes`.
fn z_range(meshes: &[DisplayMesh]) -> [f64; 2] {
    meshes
        .iter()
        .flat_map(|mesh| mesh.positions.chunks(3).map(|vertex| f64::from(vertex[2])))
        .fold([f64::INFINITY, f64::NEG_INFINITY], |[low, high], z| {
            [low.min(z), high.max(z)]
        })
}

#[track_caller]
fn assert_close(actual: &[f64], expected: &[f64], tolerance: f64) {
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() <= tolerance),
        "{actual:?} instead of {expected:?}"
    );
}

#[test]
fn a_slab_in_slope_keeps_its_layers_thick_and_reaches_from_its_low_to_its_high_point() {
    // 2 % along x from the middle, top 3 m there: 0.04 m higher at x = 0, lower at x = 4.
    let meshes = sloped(3.0, vec![0.05, 0.2], 2.0, 3.0, None)
        .display_meshes(&PrismEngine)
        .expect("the slab in slope should become display meshes");

    let volumes: Vec<f64> = meshes.iter().map(volume).collect();
    assert_close(&volumes, &[12.0 * 0.05, 12.0 * 0.2], 1e-5);
    assert_close(&z_range(&meshes), &[2.71, 3.04], 1e-5);
    let names: Vec<&str> = meshes[0]
        .groups
        .iter()
        .map(|group| group.name.as_str())
        .collect();
    assert!(
        names.contains(&"top") && names.contains(&"boundary-1"),
        "{names:?}"
    );
}

#[test]
fn a_layer_in_slope_takes_the_layers_above_along_and_leaves_those_below_flat() {
    // The middle layer of 0.015, 0.2 and 0.015 m falls 2 % along x from x = 0, so it is
    // 0.2 m thick there and 0.12 m at x = 4: 0.16 m on average over 12 m².
    let meshes = sloped(0.0, vec![0.015, 0.2, 0.015], 0.0, -0.015, Some(1))
        .display_meshes(&PrismEngine)
        .expect("the slab with a layer in slope should become display meshes");

    let volumes: Vec<f64> = meshes.iter().map(volume).collect();
    assert_close(&volumes, &[12.0 * 0.015, 12.0 * 0.16, 12.0 * 0.015], 1e-5);
    assert_close(&z_range(&meshes[..1]), &[-0.095, 0.0], 1e-5);
    assert_close(&z_range(&meshes[2..]), &[-0.23, -0.215], 1e-5);
}

#[test]
fn a_slope_whose_plane_is_upright_is_reported_before_the_engine() {
    let mut slab = sloped(0.0, vec![0.25], 0.0, 0.0, None);
    slab.slope = Some(SlabSlope {
        plane: Plane {
            point: [0.0, 1.0, 0.0],
            normal: [1.0, 0.0, 0.0],
        },
        layer: None,
    });

    assert_eq!(
        slab.display_meshes(&PrismEngine),
        Err(GeometryError::InvalidSolid {
            entity_id: "slab-001".to_string(),
            defect: SolidDefect::PlaneAlongExtrusion,
        })
    );
}
