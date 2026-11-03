//! Neutral slab code of `geometry` (ADR 0006, #303), through its public interface: a slab
//! becomes one extrusion of its outline per layer, from its top face down, its faces named
//! `top`, `bottom`, `edge-<n>` and `boundary-<n>` between the layers (ADR 0007, ADR 0013).
//! A piece with a bulge becomes an arc of the profile (#304). Each cut-out is taken out of
//! every layer, its faces named `cutout-<k>-edge-<n>` (#307).

use geometry::{FaceNames, Profile, Segment, SlabBody, Solid};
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
