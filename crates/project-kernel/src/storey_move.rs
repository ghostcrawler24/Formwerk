//! „Auf Geschoss verschieben“ and „Auf Geschoss kopieren“: 3D Objects go to another Storey,
//! or copies of them to one or more Storeys. A component keeps its offset from its Base
//! Storey (`parameters.baseOffset`), so the z of its axis follows the elevation of the new
//! one; a Top Storey goes up or down by as many Storeys as the Base Storey, in the order of
//! `storeys.json`. The plan stays as it is. Subblocks lie in the coordinate frame of their
//! host and go with it: unchanged when it moves, copied with it when it is copied.
//!
//! Moving dissolves the connections (Verknüpfung, see `connection.rs`) to walls that do not
//! go along, in both walls. Copies get new IDs through `id-counters.json`; the copies of one
//! Storey are connected among themselves as their originals are, and no copy is connected
//! to an original.

use std::collections::BTreeSet;

use serde_json::Value;

use crate::component_copies::copy_round;
use crate::connection::RecordEdits;
use crate::id_counters::IdAssignment;
use crate::numerical_interpretation::{json_number, round_coordinate, wall_base_offset};
use crate::representation::string_field;
use crate::writing::format_project_record;
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// „Auf Geschoss verschieben“ (`copy` false) of the 3D Objects `entity_ids` to the one Storey
/// in `storeys`, or „Auf Geschoss kopieren“ (`copy` true) to each Storey in `storeys`: the
/// IDs of the copies, Storey by Storey and in the order of `entity_ids`, each Block before
/// its Subblocks, and the changed records.
///
/// Moving writes the records of the components that change their Base Storey, then those of
/// the walls that lose a connection to one of them; a component on that Storey already
/// stays as it is, so moving everything to its own Storey changes no file. Copying writes
/// the records of the copies in the order of their IDs, then `id-counters.json`.
///
/// A Subblock listed together with its host drops out. An empty list, an ID that is no 3D
/// Object, a Subblock without its host, a component without a Base Storey, a Storey the
/// project does not have, not exactly one Storey to move to or none to copy to, and a Top
/// Storey that has no Storey as many Storeys away from the new Base Storey are a
/// [`ProjectKernelError::InvalidChange`].
pub(crate) fn move_to_storeys(
    snapshot: &ProjectSnapshot,
    entity_ids: &[String],
    storeys: &[String],
    copy: bool,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let what = if copy { "copying" } else { "moving" };
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(format!(
            "{what} to a storey needs at least one 3D Object"
        )));
    }
    match (copy, storeys.len()) {
        (false, 1) => {}
        (false, _) => {
            return Err(ProjectKernelError::invalid_change(
                "moving to a storey needs exactly one storey",
            ));
        }
        (true, 0) => {
            return Err(ProjectKernelError::invalid_change(
                "copying to storeys needs at least one storey",
            ));
        }
        (true, _) => {}
    }
    let order = StoreyOrder::new(snapshot);
    let mut targets = Vec::<usize>::new();
    for storey in storeys {
        let index = order.index(storey).ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("there is no Storey {storey}"))
        })?;
        if targets.contains(&index) {
            return Err(ProjectKernelError::invalid_change(format!(
                "{storey} is named twice"
            )));
        }
        targets.push(index);
    }
    let components = components(snapshot, entity_ids, &order)?;
    for component in &components {
        for &target in &targets {
            order.top_storey_on(component, target)?;
        }
    }

    if copy {
        copy_to_storeys(snapshot, &components, &targets, &order)
    } else {
        move_to_storey(snapshot, &components, targets[0], &order)
            .map(|records| (Vec::new(), records))
    }
}

/// A component that goes to another Storey: its Base Storey and its Top Storey, if it has
/// one, by their place in `storeys.json`.
struct Component<'a> {
    object: &'a Object3d,
    base: usize,
    top: Option<usize>,
}

/// The components among `entity_ids`, each once and in their order; a Subblock whose host
/// is listed too drops out.
fn components<'a>(
    snapshot: &'a ProjectSnapshot,
    entity_ids: &[String],
    order: &StoreyOrder,
) -> Result<Vec<Component<'a>>, ProjectKernelError> {
    let mut components = Vec::<Component>::new();
    for id in entity_ids {
        let object = snapshot.first_object(id).ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{id} is no 3D Object of the project"))
        })?;
        if components
            .iter()
            .any(|component| component.object.id() == id)
        {
            continue;
        }
        if let Some(host) = object.host_reference() {
            if entity_ids.iter().any(|id| id == host) {
                continue;
            }
            return Err(ProjectKernelError::invalid_change(format!(
                "{id} is a Subblock of {host} and goes to another storey only with its host"
            )));
        }
        let json = snapshot
            .record(object.record_path())
            .and_then(ProjectRecord::json)
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!("{id} has no readable record"))
            })?;
        let storey_of = |key: &str| {
            json.get("references")
                .and_then(|references| string_field(references, key))
        };
        let base_storey = storey_of("baseStorey").ok_or_else(|| {
            ProjectKernelError::invalid_change(format!("{id} has no Base Storey"))
        })?;
        let base = order.index(base_storey).ok_or_else(|| {
            ProjectKernelError::invalid_change(format!(
                "{id} stands on {base_storey}, which the project does not have"
            ))
        })?;
        let top = match storey_of("topStorey") {
            None => None,
            Some(top_storey) => Some(order.index(top_storey).ok_or_else(|| {
                ProjectKernelError::invalid_change(format!(
                    "the Top Storey {top_storey} of {id} is no Storey of the project"
                ))
            })?),
        };
        components.push(Component { object, base, top });
    }
    Ok(components)
}

/// The Storeys of the project in the order of `storeys.json`.
struct StoreyOrder {
    storeys: Vec<(String, f64)>,
}

impl StoreyOrder {
    fn new(snapshot: &ProjectSnapshot) -> Self {
        Self {
            storeys: snapshot
                .storeys()
                .iter()
                .map(|storey| (storey.id().to_string(), storey.elevation()))
                .collect(),
        }
    }

    fn index(&self, id: &str) -> Option<usize> {
        self.storeys.iter().position(|(storey, _)| storey == id)
    }

    fn id(&self, index: usize) -> &str {
        &self.storeys[index].0
    }

    /// The Top Storey of `component` with its Base Storey on the Storey `target`, as many
    /// Storeys away as before; `None` without a Top Storey. One the project does not have
    /// is a [`ProjectKernelError::InvalidChange`].
    fn top_storey_on(
        &self,
        component: &Component,
        target: usize,
    ) -> Result<Option<usize>, ProjectKernelError> {
        let Some(top) = component.top else {
            return Ok(None);
        };
        let distance = top as isize - component.base as isize;
        let index = target as isize + distance;
        if index < 0 || index as usize >= self.storeys.len() {
            let direction = if distance > 0 { "above" } else { "below" };
            return Err(ProjectKernelError::invalid_change(format!(
                "the Top Storey of {} cannot go along: the project has no storey {} {direction} {}",
                component.object.id(),
                distance.unsigned_abs(),
                self.id(target)
            )));
        }
        Ok(Some(index as usize))
    }

    /// Puts the record `json` of `component` on the Storey `target`: `references.baseStorey`,
    /// its Top Storey as many Storeys away as before, and the z of every point of its axis
    /// at the new elevation plus its `parameters.baseOffset`, rounded to 1e-9 m.
    fn put_on(
        &self,
        json: &mut Value,
        component: &Component,
        target: usize,
    ) -> Result<(), ProjectKernelError> {
        let top = self.top_storey_on(component, target)?;
        if let Some(references) = json.get_mut("references").and_then(Value::as_object_mut) {
            references.insert("baseStorey".into(), Value::from(self.id(target)));
            if let Some(top) = top {
                references.insert("topStorey".into(), Value::from(self.id(top)));
            }
        }
        // An offset that is no number is up to validation; the axis stays then.
        let Some(offset) = wall_base_offset(json) else {
            return Ok(());
        };
        let z = round_coordinate(self.storeys[target].1 + offset);
        if let Some(axis) = json
            .pointer_mut("/placement/axis")
            .and_then(Value::as_array_mut)
        {
            for coordinate in axis.iter_mut().filter_map(|point| point.get_mut(2)) {
                *coordinate = json_number(z);
            }
        }
        Ok(())
    }
}

/// „Auf Geschoss verschieben“ of `components` to the Storey `target`.
fn move_to_storey(
    snapshot: &ProjectSnapshot,
    components: &[Component],
    target: usize,
    order: &StoreyOrder,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let mut edits = RecordEdits::new(snapshot);
    let mut moved = BTreeSet::<&str>::new();
    for component in components
        .iter()
        .filter(|component| component.base != target)
    {
        let id = component.object.id();
        if let Some(json) = edits.object_mut(id) {
            order.put_on(json, component, target)?;
        }
        moved.insert(id);
    }
    let going = components
        .iter()
        .map(|component| component.object.id())
        .collect::<BTreeSet<_>>();
    edits.dissolve_connections(moved.iter().copied(), |_, partner| {
        !going.contains(partner.wall_id.as_str())
    });
    edits.dissolve_tees(moved.iter().copied(), |end, through| {
        !(going.contains(end.wall_id.as_str()) && going.contains(through))
    });
    Ok(edits.into_changed_records())
}

/// „Auf Geschoss kopieren“ of `components` to each Storey of `targets`.
fn copy_to_storeys(
    snapshot: &ProjectSnapshot,
    components: &[Component],
    targets: &[usize],
    order: &StoreyOrder,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let mut ids = IdAssignment::new(snapshot);
    let mut new_ids = Vec::new();
    let mut records = Vec::new();
    let objects = components
        .iter()
        .map(|component| component.object)
        .collect::<Vec<_>>();
    for &target in targets {
        let round = copy_round(snapshot, &objects, &mut ids, |object| {
            snapshot
                .record(object.record_path())
                .and_then(ProjectRecord::json)
                .cloned()
        });
        for mut copy in round {
            if let Some(component) = components
                .iter()
                .find(|component| component.object.id() == copy.original.id())
            {
                order.put_on(&mut copy.json, component, target)?;
            }
            records.push(ChangedRecord::new(
                snapshot,
                copy.path,
                Some(format_project_record(&copy.json)),
            ));
            new_ids.push(copy.id);
        }
    }
    records.extend(ids.changed_record());
    Ok((new_ids, records))
}
