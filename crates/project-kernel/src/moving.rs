//! „Verschieben“: components with an axis in the project's coordinate frame move by an
//! offset in plan. Only x and y of each axis point change, rounded to 1e-9 m; everything
//! else in their records stays as it was, fields the kernel does not know and their order
//! included. Subblocks lie in the coordinate frame of their host, so they move with it
//! without a change to their records. A wall that moves without a wall it is connected to
//! loses that connection, in both walls (Verknüpfung, see `connection.rs`), an L corner and
//! a T joint alike.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::component_list::listed_components;
use crate::connection::RecordEdits;
use crate::numerical_interpretation::{json_number, round_coordinate};
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// The records of the components `entity_ids` moved by `offset`, `[dx, dy]` in metres. A
/// Subblock listed together with its host drops out. An empty list, an ID that is no 3D
/// Object, a Subblock without its host and a component without an axis in the project's
/// coordinate frame are a [`ProjectKernelError::InvalidChange`] naming the ID. A coordinate
/// that is not finite afterwards is written as `null`, which validation blocks. After the
/// moved records come those of the walls that lose a connection to a moved wall because
/// they stay where they are.
pub(crate) fn move_objects(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    offset: [f64; 2],
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "moving needs at least one 3D Object".to_string(),
        ));
    }
    let components = listed_components(snapshot, entity_ids, "moves")?;

    let mut edits = RecordEdits::new(snapshot);
    let mut moved_ids = Vec::<&str>::new();
    for object in components {
        let frame = snapshot
            .record(object.record_path())
            .and_then(ProjectRecord::json)
            .and_then(|json| json.pointer("/placement/coordinateFrame"))
            .and_then(Value::as_str);
        let no_axis = || {
            ProjectKernelError::invalid_change(format!(
                "{} has no axis in plan to move",
                object.id()
            ))
        };
        if frame != Some("project") {
            return Err(no_axis());
        }
        let Some(axis) = edits
            .object_mut(object.id())
            .and_then(|moved| moved.pointer_mut("/placement/axis"))
            .and_then(Value::as_array_mut)
        else {
            return Err(no_axis());
        };
        for point in axis.iter_mut().filter_map(Value::as_array_mut) {
            // x and y; z stays.
            for (coordinate, delta) in point.iter_mut().zip(offset) {
                if let Some(value) = coordinate.as_f64() {
                    *coordinate = json_number(round_coordinate(value + delta));
                }
            }
        }
        moved_ids.push(object.id());
    }

    let moved_ids = moved_ids.into_iter().collect::<BTreeSet<_>>();
    edits.dissolve_connections(moved_ids.iter().copied(), |_, partner| {
        !moved_ids.contains(partner.wall_id.as_str())
    });
    edits.dissolve_tees(moved_ids.iter().copied(), |end, through| {
        !(moved_ids.contains(end.wall_id.as_str()) && moved_ids.contains(through))
    });
    Ok(edits.into_changed_records())
}
