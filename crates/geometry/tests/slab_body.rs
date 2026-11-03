//! Neutral slab code of `geometry` (ADR 0006, #303), through its public interface: a slab
//! becomes one extrusion of its outline per layer, from its top face down, its faces named
//! `top`, `bottom`, `edge-<n>` and `boundary-<n>` between the layers (ADR 0007, ADR 0013).

use geometry::{FaceNames, Profile, SlabBody, Solid};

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
        outline: L_OUTLINE.to_vec(),
        top: 3.0,
        layer_thicknesses,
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
