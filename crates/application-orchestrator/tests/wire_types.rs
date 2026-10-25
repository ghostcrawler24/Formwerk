//! The wire types of the commands and their twins in the Project Kernel: one conversion
//! per pair, which the orchestrator's commands and the AI's proposals share. Each is
//! checked field by field.

use application_orchestrator::{CornerMove, StoreyEntry, WallEnd, WallEndRef, WallSplit};

fn wall_end(wall_id: &str, end: WallEnd) -> WallEndRef {
    WallEndRef {
        wall_id: wall_id.to_string(),
        end,
    }
}

#[test]
fn a_corner_move_becomes_the_kernels_corner_move_field_by_field() {
    let wire = CornerMove {
        corner: wall_end("wall-001", WallEnd::End),
        target: [1.5, -2.0],
        connections: vec![wall_end("wall-002", WallEnd::Start)],
        bodies: vec!["wall-003".to_string()],
        staying: vec!["wall-004".to_string()],
    };

    let kernel = project_kernel::CornerMove::from(&wire);

    assert_eq!(
        kernel,
        project_kernel::CornerMove {
            corner: project_kernel::WallEndRef {
                wall_id: "wall-001".to_string(),
                end: project_kernel::WallEnd::End,
            },
            target: [1.5, -2.0],
            connections: vec![project_kernel::WallEndRef {
                wall_id: "wall-002".to_string(),
                end: project_kernel::WallEnd::Start,
            }],
            bodies: vec!["wall-003".to_string()],
            staying: vec!["wall-004".to_string()],
        }
    );
}

#[test]
fn a_wall_split_becomes_the_kernels_wall_split_field_by_field() {
    let wire = WallSplit {
        wall_id: "wall-001".to_string(),
        distance: 2.5,
        target: [2.5, 1.0],
        connections: vec![wall_end("wall-002", WallEnd::End)],
    };

    let kernel = project_kernel::WallSplit::from(&wire);

    assert_eq!(
        kernel,
        project_kernel::WallSplit {
            wall_id: "wall-001".to_string(),
            distance: 2.5,
            target: [2.5, 1.0],
            connections: vec![project_kernel::WallEndRef {
                wall_id: "wall-002".to_string(),
                end: project_kernel::WallEnd::End,
            }],
        }
    );
}

#[test]
fn a_storey_entry_becomes_the_kernels_storey_entry_field_by_field() {
    let wire = StoreyEntry {
        id: None,
        name: "Dachgeschoss".to_string(),
        elevation: 5.5,
        height: 2.75,
    };

    let kernel = project_kernel::StoreyEntry::from(&wire);

    assert_eq!(
        kernel,
        project_kernel::StoreyEntry {
            id: None,
            name: "Dachgeschoss".to_string(),
            elevation: 5.5,
            height: 2.75,
        }
    );
}
