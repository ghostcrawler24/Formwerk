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
        slopes: Vec::new(),
        flat_areas: Vec::new(),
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
        slopes: Vec::new(),
        flat_areas: Vec::new(),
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
    let outline = rectangle([0.0, 4.0]);
    SlabBody {
        entity_id: "slab-001".to_string(),
        outline: outline.clone(),
        top,
        layer_thicknesses,
        cutouts: Vec::new(),
        layer_priorities: Vec::new(),
        layer_kinds: Vec::new(),
        edge_angles: Vec::new(),
        cutout_edge_angles: Vec::new(),
        slopes: vec![SlabSlope {
            area: outline,
            plane: Plane {
                point: [x, 1.0, height],
                normal: [0.02, 0.0, 1.0],
            },
            layer,
        }],
        flat_areas: Vec::new(),
    }
}

/// The rectangle from `x[0]` to `x[1]` along x and from 0 to 3 m along y, counter-clockwise.
fn rectangle(x: [f64; 2]) -> Vec<Vertex> {
    [[x[0], 0.0], [x[1], 0.0], [x[1], 3.0], [x[0], 3.0]]
        .map(|point| Vertex { point, bulge: 0.0 })
        .to_vec()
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
    slab.slopes[0].plane = Plane {
        point: [0.0, 1.0, 0.0],
        normal: [1.0, 0.0, 0.0],
    };

    assert_eq!(
        slab.display_meshes(&PrismEngine),
        Err(GeometryError::InvalidSolid {
            entity_id: "slab-001".to_string(),
            defect: SolidDefect::PlaneAlongExtrusion,
        })
    );
}

#[test]
fn a_layer_in_slope_that_runs_out_to_no_thickness_is_reported_before_the_engine() {
    // The middle layer of 0.05 m falls 2 % along x from x = 0: at x = 2.5 it has no
    // thickness left, at x = 4 its top lies 0.03 m below its underside.
    let slab = sloped(0.0, vec![0.015, 0.05, 0.015], 0.0, -0.015, Some(1));

    assert_eq!(
        slab.display_meshes(&PrismEngine),
        Err(GeometryError::InvalidSolid {
            entity_id: "slab-001".to_string(),
            defect: SolidDefect::LayerRunsOut,
        })
    );
    // The whole slab in slope keeps its thickness everywhere.
    assert!(
        sloped(0.0, vec![0.05], 0.0, 0.0, None)
            .display_meshes(&PrismEngine)
            .is_ok()
    );
}

// --- slope areas (#315) ---------------------------------------------------------------------

/// The slab of [`sloped`] with a valley at x = 2: both halves fall 2 % towards it from their
/// far edge, where their top lies at `top`, for the layer `layer` or the whole slab.
fn with_a_valley(top: f64, layer_thicknesses: Vec<f64>, layer: Option<usize>) -> SlabBody {
    let falling = |area: Vec<Vertex>, x: f64, normal: [f64; 3]| SlabSlope {
        area,
        plane: Plane {
            point: [x, 1.0, top],
            normal,
        },
        layer,
    };
    SlabBody {
        slopes: vec![
            falling(rectangle([0.0, 2.0]), 0.0, [0.02, 0.0, 1.0]),
            falling(rectangle([2.0, 4.0]), 4.0, [-0.02, 0.0, 1.0]),
        ],
        ..sloped(top, layer_thicknesses, 0.0, top, layer)
    }
}

#[test]
fn a_slab_with_two_slope_areas_is_the_union_of_its_parts_each_cut_by_its_own_slope() {
    // A single layer in slope: 0.25 m thick at the edges and 0.21 m at the valley, 0.23 m on
    // average over 12 m².
    let slab = with_a_valley(0.0, vec![0.25], Some(0));

    let solids = slab.layer_solids();
    let Solid::Union(left, right) = &solids[0] else {
        panic!(
            "the layer should be the union of its two parts: {:?}",
            solids[0]
        );
    };
    for part in [left, right] {
        let Solid::Trim { solid, name, .. } = part.as_ref() else {
            panic!("each part should be cut by its slope: {part:?}");
        };
        assert_eq!(name, "top");
        let Solid::Extrude { names, .. } = solid.as_ref() else {
            panic!("each part should be an extrusion of its slope area: {solid:?}");
        };
        assert!(
            names.edges.iter().any(|name| name == "slope-divider")
                && names
                    .edges
                    .iter()
                    .any(|name| name == "edge-2" || name == "edge-4"),
            "{:?}",
            names.edges
        );
    }

    let meshes = slab
        .display_meshes(&PrismEngine)
        .expect("the slab with two slope areas should become display meshes");
    assert_close(&[volume(&meshes[0])], &[12.0 * 0.23], 1e-5);
    assert_close(&z_range(&meshes), &[-0.25, 0.0], 1e-5);
}

#[test]
fn a_flat_slope_area_is_a_part_of_its_own() {
    // The left half rises 2 % towards the valley from 0.04 m below the top, the right one lies
    // flat: 0.25 m thick, the left one 0.23 m on average.
    let mut slab = with_a_valley(0.0, vec![0.25], None);
    slab.slopes[0].plane = Plane {
        point: [2.0, 1.0, 0.0],
        normal: [-0.02, 0.0, 1.0],
    };
    slab.flat_areas = vec![slab.slopes.remove(1).area];

    let meshes = slab
        .display_meshes(&PrismEngine)
        .expect("the slab with a flat slope area should become display meshes");
    assert_close(&[volume(&meshes[0])], &[6.0 * 0.25 + 6.0 * 0.25], 1e-5);
    assert_close(&z_range(&meshes), &[-0.29, 0.0], 1e-5);
}
