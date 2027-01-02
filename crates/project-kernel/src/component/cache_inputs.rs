//! What the cache key of a component holds beside its own Project Record (ADR 0004, #549): the
//! records and entries whose content decides its shape, each a [`CacheInput`]. The module of a
//! Component Kind names them in the order they stand in the key
//! ([`ComponentModule::shape_inputs`], [`ComponentModule::cache_inputs`],
//! [`ComponentModule::output_inputs`]), and whoever makes a key asks only the module. Here
//! stand the inputs several kinds have; those only one kind has stand with it, e.g. the walls
//! connected to a wall in `wall/inputs.rs`.
//!
//! AI Access shapes nothing, so the texts of the records are without it (#618).
//!
//! The texts and their order are part of every cache key: a change to them gives every
//! component of every project a new key, so all of them are built again.

use serde_json::Value;

#[cfg(doc)]
use super::ComponentModule;
use super::component_module;
use crate::ProjectSnapshot;
use crate::ai_access::{text_without_ai_access, without_ai_access};
use crate::cad_attributes::CadAttributeKind;
use crate::connection::without_connections;
use crate::derivation::assembly_layers;
use crate::host_chain::{HostChain, hosted_where};
use crate::intersection_group::layer_derivation_input;
use crate::numerical_interpretation::wall_top_storey;
use crate::representation::{
    CadAttribute, Object3d, deduplicate_preserving_order, object_host_reference, string_field,
};
use crate::side_surfaces::{all_sides_surface_id, side_surface_ids};

/// One thing a cache key depends on beside the Project Record of its component.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheInput {
    entity_id: Option<String>,
    text: String,
}

impl CacheInput {
    /// What the entity `entity_id` gives to the key: `text`, which starts a new line with `#`
    /// and what it is to the component.
    pub(crate) fn new(entity_id: &str, text: String) -> Self {
        Self {
            entity_id: Some(entity_id.to_string()),
            text,
        }
    }

    /// What the Project Settings give to the key: `text` as with [`CacheInput::new`].
    pub(crate) fn of_project_settings(snapshot: &ProjectSnapshot, text: String) -> Self {
        Self {
            entity_id: snapshot
                .project_metadata()
                .map(|project| project.id().to_string()),
            text,
        }
    }

    /// The ID of the Project Entity whose content is in the key, for the Project Settings that
    /// of the project; `None` where there is none to name, e.g. for a component without a
    /// Layer.
    pub fn entity_id(&self) -> Option<&str> {
        self.entity_id.as_deref()
    }
}

/// The text whose hash is the cache key of a component: its Project Record's text `record` and
/// then its `inputs`.
pub(crate) fn input_text(record: &str, inputs: &[CacheInput]) -> String {
    std::iter::once(record)
        .chain(inputs.iter().map(|input| input.text.as_str()))
        .collect()
}

/// What the Project Record `json` of any component refers to: its CAD Attributes, its Storeys
/// and its Layer.
pub(crate) fn record_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let mut inputs = cad_inputs(snapshot, json);
    inputs.extend(storey_inputs(snapshot, json));
    inputs.push(layer_input(snapshot, json));
    inputs
}

/// The entries of the Assembly, the Building Materials and their Surfaces the 3D Object
/// `json` references, and the Surfaces of its sides: what its layers, thickness and sides
/// depend on besides its record. Missing entries are left out.
pub(crate) fn cad_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let Some(parameters) = json.get("parameters") else {
        return Vec::new();
    };
    let mut inputs = Vec::new();
    let mut materials: Vec<String> = string_field(parameters, "materialRef")
        .map(str::to_string)
        .into_iter()
        .collect();
    if let Some(assembly) = string_field(parameters, "assemblyRef")
        .and_then(|id| snapshot.cad_attribute_of(CadAttributeKind::Assembly, id))
    {
        inputs.push(entry_input(assembly));
        materials.extend(
            assembly_layers(assembly)
                .into_iter()
                .flatten()
                .filter_map(|layer| string_field(layer, "materialRef"))
                .map(str::to_string),
        );
    }
    inputs.extend(material_inputs(snapshot, materials));
    // The Surfaces of the sides (#187) and of all sides (#196): whether they exist decides
    // what a side shows.
    inputs.extend(
        side_surface_ids(json)
            .into_iter()
            .map(|(_, surface)| surface)
            .chain(all_sides_surface_id(json))
            .filter_map(|surface| snapshot.cad_attribute_of(CadAttributeKind::Surface, surface))
            .map(entry_input),
    );
    inputs
}

/// The entries of the Building Materials `materials`, each once and with its Surface.
pub(crate) fn material_inputs(
    snapshot: &ProjectSnapshot,
    materials: Vec<String>,
) -> Vec<CacheInput> {
    deduplicate_preserving_order(materials)
        .iter()
        .filter_map(|id| snapshot.cad_attribute_of(CadAttributeKind::BuildingMaterial, id))
        .flat_map(|material| {
            let surface = string_field(material.json(), "surfaceRef")
                .and_then(|surface| snapshot.cad_attribute_of(CadAttributeKind::Surface, surface));
            std::iter::once(material).chain(surface)
        })
        .map(entry_input)
        .collect()
}

fn entry_input(entry: &CadAttribute) -> CacheInput {
    CacheInput::new(
        entry.id(),
        format!("\n# cad {}\n{}", entry.id(), entry.json()),
    )
}

/// The Base and Top Storey of the component `json` with their elevations: its z and height
/// follow them. Missing Storeys are left out.
pub(crate) fn storey_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let base_storey = json
        .get("references")
        .and_then(|references| string_field(references, "baseStorey"));
    [("base", base_storey), ("top", wall_top_storey(json))]
        .into_iter()
        .filter_map(|(role, id)| {
            let storey = snapshot.first_storey(id?)?;
            Some(CacheInput::new(
                storey.id(),
                format!(
                    "\n# {role} storey {} elevation {}",
                    storey.id(),
                    storey.elevation()
                ),
            ))
        })
        .collect()
}

/// The Layer of the component `json`, of which only the intersection group and whether it is
/// shown are in the key (#173).
fn layer_input(snapshot: &ProjectSnapshot, json: &Value) -> CacheInput {
    CacheInput {
        entity_id: string_field(json, "layerRef").map(str::to_string),
        text: layer_derivation_input(snapshot, json),
    }
}

/// The components `ids` that decide where a component is cut (#316) or that hold it, each in
/// their order with its Project Record's text and its [`ComponentModule::shape_inputs`]. One
/// that does not exist adds nothing.
pub(crate) fn met_inputs(snapshot: &ProjectSnapshot, ids: &[String]) -> Vec<CacheInput> {
    ids.iter()
        .filter_map(|id| {
            let object = snapshot.first_object(id)?;
            let record = snapshot.record(object.record_path())?;
            let met = CacheInput::new(
                id,
                format!("\n# meets {id}\n{}", text_without_ai_access(record)),
            );
            let shape = component_module(object.kind())?.shape_inputs(snapshot, record.json()?);
            Some(std::iter::once(met).chain(shape))
        })
        .flatten()
        .collect()
}

/// The wall `id`, which is `role` to the component whose key this is, as far as its own values
/// go: its Project Record's text without `references.connections`, then what the record refers
/// to ([`record_inputs`]). What the wall is joined to is left out, since a component beside or
/// in it does not follow all of its joints (#633); whoever follows one names it with its own
/// input. Nothing for a wall that does not exist.
pub(crate) fn wall_inputs(snapshot: &ProjectSnapshot, role: &str, id: &str) -> Vec<CacheInput> {
    let Some(record) = snapshot
        .first_object(id)
        .and_then(|object| snapshot.record(object.record_path()))
    else {
        return Vec::new();
    };
    let text = match record.json() {
        Some(json) => without_ai_access(&without_connections(json)),
        None => record.text().to_string(),
    };
    let mut inputs = vec![CacheInput::new(id, format!("\n# {role} {id}\n{text}"))];
    inputs.extend(
        record
            .json()
            .into_iter()
            .flat_map(|json| record_inputs(snapshot, json)),
    );
    inputs
}

/// What the bounding box and the quantities of any component `json` depend on: its CAD
/// Attributes, and for one with a host those of [`host_inputs`].
pub(crate) fn output_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let mut inputs = cad_inputs(snapshot, json);
    inputs.extend(host_inputs(snapshot, json));
    inputs
}

/// The same for a component that stands on a Storey, whose height or z follows its Storeys: a
/// wall, a slab.
pub(crate) fn storey_output_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let mut inputs = cad_inputs(snapshot, json);
    inputs.extend(storey_inputs(snapshot, json));
    inputs.extend(host_inputs(snapshot, json));
    inputs
}

/// Every host of the component `json` from its own up to its topmost Block (#640), each its
/// Project Record's text and its CAD Attributes; nothing without one.
pub(crate) fn host_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let Some(host) = object_host_reference(json).and_then(|id| snapshot.first_object(id)) else {
        return Vec::new();
    };
    let above = HostChain::of(snapshot, host);
    std::iter::once(host)
        .chain(above.hosts().iter().copied())
        .filter_map(|host| Some((host, snapshot.record(host.record_path())?)))
        .flat_map(|(host, record)| {
            let text = CacheInput::new(host.id(), format!("\n# host\n{}", record.text()));
            let attributes = record
                .json()
                .into_iter()
                .flat_map(|json| cad_inputs(snapshot, json));
            std::iter::once(text).chain(attributes)
        })
        .collect()
}

/// What sits in the component `json` and changes its shape ([`shaping`]): the text of each
/// Project Record, its values readable or not, with its [`ComponentModule::shape_inputs`], e.g.
/// the windows and doors of a wall. Nothing for a component without any, so that its cache key
/// stays as it was.
pub(crate) fn hosted_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let Some(host_id) = string_field(json, "id") else {
        return Vec::new();
    };
    shaping(snapshot, host_id)
        .into_iter()
        .filter_map(|object| {
            let record = snapshot.record(object.record_path())?;
            let hosted = CacheInput::new(
                object.id(),
                format!(
                    "\n# hosts {}\n{}",
                    object.id(),
                    text_without_ai_access(record)
                ),
            );
            let shape = component_module(object.kind())?.shape_inputs(snapshot, record.json()?);
            Some(std::iter::once(hosted).chain(shape))
        })
        .flatten()
        .collect()
}

/// The IDs of the components [`hosted_inputs`] finds in the component `host_id`, in their order,
/// for its [`ComponentModule::searched_components`]: no record of the host names them.
pub(crate) fn hosted_ids(snapshot: &ProjectSnapshot, host_id: &str) -> Vec<String> {
    shaping(snapshot, host_id)
        .into_iter()
        .map(|object| object.id().to_string())
        .collect()
}

/// The components in `host_id` that change its shape, at any depth (#640), as their modules say
/// ([`ComponentModule::shapes_host`]), level by level in the order of the snapshot's 3D Objects.
/// Also one whose record says another role than its kind has, a Validation Error: its values may
/// still be read.
fn shaping<'s>(snapshot: &'s ProjectSnapshot, host_id: &str) -> Vec<&'s Object3d> {
    hosted_where(snapshot, [host_id], |object| {
        component_module(object.kind()).is_some_and(|module| module.shapes_host())
    })
}
