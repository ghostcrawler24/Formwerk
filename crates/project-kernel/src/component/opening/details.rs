//! Die Details von Fenster und Tür (#638): the frame, the glazing, the sills, the door frame
//! and the leaf, each with the field of `parameters` that holds its values and its groups in
//! the mesh, and the one way to the values of an opening in its record.
//!
//! Whoever reads the values of an opening takes them from [`own_values`] (with the values of
//! its type from [`super::super::types::resolved`]), whoever writes them does so in
//! [`edit_values`]. Between the two everything works on one record with all details at their
//! paths: the field tables, the mirroring, the types. No other code gets `parameters.frame`
//! and its like out of a Project Record (`tests/opening_details.rs`), so where the values of a
//! detail are stored is decided here alone.

use std::borrow::Cow;

use serde_json::{Map, Value};

use crate::component::types::{ComponentTypes, types_of_record};
use crate::connection::RecordEdits;
use crate::object_parameters::ParameterKind;
use crate::representation::string_field;
use crate::{CadAttributeKind, ProjectSnapshot};

/// A part of a window or door with values of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpeningDetail {
    name: &'static str,
    field: &'static str,
    mesh_groups: &'static [&'static str],
}

/// The frame of a window with its mullions, transoms and sashes and the post of its corner.
pub(in crate::component) const FRAME: OpeningDetail = OpeningDetail {
    name: "frame",
    field: "frame",
    // The post of a corner window is in the group `frame` too.
    mesh_groups: &["frame", "mullion", "transom", "sash"],
};

/// Every detail, those of the window before those of the door. The handle is none: it stays
/// with the door.
const DETAILS: [OpeningDetail; 6] = [
    FRAME,
    OpeningDetail {
        name: "glazing",
        field: "glazing",
        mesh_groups: &["glass"],
    },
    OpeningDetail {
        name: "sill-interior",
        field: "sillInterior",
        mesh_groups: &["sill-interior"],
    },
    OpeningDetail {
        name: "sill-exterior",
        field: "sillExterior",
        mesh_groups: &["sill-exterior"],
    },
    OpeningDetail {
        name: "door-frame",
        field: "doorFrame",
        mesh_groups: &["door-frame"],
    },
    OpeningDetail {
        name: "leaf",
        field: "leaf",
        mesh_groups: &["leaf", "leaf-glass"],
    },
];

/// The details of windows and doors.
pub fn opening_details() -> &'static [OpeningDetail] {
    &DETAILS
}

/// The detail whose mesh has the group `group`; `None` for a group of no detail, e.g. `handle`.
pub fn opening_detail_of_mesh_group(group: &str) -> Option<&'static OpeningDetail> {
    DETAILS
        .iter()
        .find(|detail| detail.mesh_groups.contains(&group))
}

impl OpeningDetail {
    /// Its name, e.g. `sill-interior`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The field of `parameters` that holds its values, e.g. `sillInterior`.
    pub fn field(&self) -> &'static str {
        self.field
    }

    /// The names of its groups in the mesh of the opening.
    pub fn mesh_groups(&self) -> &'static [&'static str] {
        self.mesh_groups
    }

    /// Its values in the opening `json` (see [`own_values`]); `None` without an object of them.
    pub(in crate::component) fn values<'j>(
        &self,
        json: &'j Value,
    ) -> Option<&'j Map<String, Value>> {
        json.get("parameters")?.get(self.field)?.as_object()
    }

    /// The same for editing.
    pub(in crate::component) fn values_mut<'j>(
        &self,
        json: &'j mut Value,
    ) -> Option<&'j mut Map<String, Value>> {
        json.get_mut("parameters")?
            .get_mut(self.field)?
            .as_object_mut()
    }

    /// The same, an empty object where the opening has none; `None` without `parameters` and
    /// for a detail that is no object.
    pub(in crate::component) fn values_or_new<'j>(
        &self,
        json: &'j mut Value,
    ) -> Option<&'j mut Map<String, Value>> {
        json.get_mut("parameters")?
            .as_object_mut()?
            .entry(self.field)
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
    }
}

/// The opening `json`, a record of `snapshot`, with the values of all its details at their paths
/// below `parameters`, without those of its type. Every detail stands in the record of its
/// opening, so that is the record itself.
///
/// Only for a record as `snapshot` has it: one under edit has its values from [`edit_values`].
pub(crate) fn own_values<'j>(_snapshot: &ProjectSnapshot, json: &'j Value) -> Cow<'j, Value> {
    Cow::Borrowed(json)
}

/// Edits the opening `entity_id` in `edits`: `edit` gets it as [`own_values`] gives it, as
/// edited so far, and what it leaves there is written where each value is stored. `None` if
/// there is no such 3D Object or its record is no JSON.
pub(crate) fn edit_values<R>(
    edits: &mut RecordEdits<'_>,
    entity_id: &str,
    edit: impl FnOnce(&mut Value) -> R,
) -> Option<R> {
    edits.object_mut(entity_id).map(edit)
}

/// The Building Materials the details in the record `json` of an opening name, those of its
/// type not among them, each with its key, e.g. `frame.materialRef`, in the order of the
/// fields; none for a record of another kind. It asks the record, not the opening: what stands
/// in another file is a reference of that file.
pub(crate) fn material_references(json: &Value) -> Vec<(&'static str, &str)> {
    types_of_record(json).map_or_else(Vec::new, |types| {
        material_references_below(types, json, "parameters")
    })
}

/// The same for the values of the type `entry` of `types`.
pub(crate) fn type_material_references<'j>(
    types: &ComponentTypes,
    entry: &'j Value,
) -> Vec<(&'static str, &'j str)> {
    material_references_below(types, entry, "values")
}

fn material_references_below<'j>(
    types: &ComponentTypes,
    json: &'j Value,
    values: &str,
) -> Vec<(&'static str, &'j str)> {
    let material = ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial);
    types
        .schema()
        .fields()
        .iter()
        .filter(|field| field.definition.kind == material)
        .filter_map(|field| {
            let (key, parents) = field.path.get(1..)?.split_last()?;
            let parent = parents
                .iter()
                .try_fold(json.get(values)?, |json, key| json.get(key))?;
            let id = string_field(parent, key).filter(|id| !id.is_empty())?;
            Some((field.definition.key.as_str(), id))
        })
        .collect()
}
