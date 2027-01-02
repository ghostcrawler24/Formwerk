//! Gefördertes Detail (`part`, #643, ADR 0022): a detail of a window or door with an ID and a
//! file of its own, a Subblock of its opening. `parameters.part` names it; where its values stand
//! and how they get there says `opening/details.rs`. Its parameters are those of the detail in
//! the field table of its host, read and written as those of the host, so that a setting at the
//! `part` is the same change as at the window. Its Layer, Storey and Renovation Status are those
//! of its host ([`ComponentModule::inherits_from_host`]).

use std::sync::LazyLock;

use serde_json::{Value, json};

use super::cache_inputs::{CacheInput, material_inputs};
use super::opening::details::{
    HOST_POSITION, OpeningDetail, PART, detail_of_part, listed_details, material_references,
    opening_details, promoted_from,
};
use super::shape::round_length;
use super::{ComponentModule, component_module, types};
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::derived_outputs::BoundingBox;
use crate::object_parameters::{
    ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind, ParameterOption,
    ParameterSetting, ParameterValue,
};
use crate::plan_area::PlanPart;
use crate::representation::{object_host_reference, object_json, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// The code of the error about two `part` of one detail of one opening.
const DUPLICATE_PART: &str = "duplicatePart";

/// The code of the error about an opening that still holds the values of a promoted detail.
const DETAIL_IN_HOST: &str = "detailInHost";

/// The fields of a record a `part` has from its host and never of its own, below its top level
/// and below `references`.
const INHERITED: [&str; 2] = ["layerRef", "renovationStatus"];
const INHERITED_REFERENCES: [&str; 3] = ["baseStorey", "topStorey", "typeRef"];

pub(super) struct Part;

/// The opening of a `part` and what the kernel knows of its kind.
struct Host<'s> {
    detail: &'static OpeningDetail,
    id: &'s str,
    module: &'static dyn ComponentModule,
    json: &'s Value,
}

impl<'s> Host<'s> {
    /// That of the `part` `json`; `None` for one whose detail or host is a Validation Error.
    fn of(snapshot: &'s ProjectSnapshot, json: &Value) -> Option<Self> {
        let (detail, object) = promoted_from(snapshot, json)?;
        Some(Self {
            detail,
            id: object.id(),
            module: component_module(object.kind())?,
            json: snapshot.record(object.record_path())?.json()?,
        })
    }
}

/// The parameters of `detail` at its `part`. A condition on a parameter the `part` lacks, e.g.
/// that a sill is on, holds by the `part` being that detail; writing asks the host again.
fn detail_parameters(detail: &OpeningDetail) -> Vec<ParameterDefinition> {
    let mut list = detail.parameters();
    for parameter in &mut list {
        if parameter
            .condition
            .as_ref()
            .is_none_or(|condition| !detail.has(&condition.key))
        {
            parameter.condition = Some(ParameterCondition {
                key: PART.to_string(),
                values: vec![Some(ParameterValue::Text(detail.name().to_string()))],
                negated: false,
            });
        }
    }
    list
}

/// Which detail it is; „Detail fördern“ decides that once and for all.
fn part_parameter() -> ParameterDefinition {
    let options = opening_details()
        .iter()
        .map(|detail| ParameterOption::new(detail.name(), detail.label()))
        .collect();
    ParameterDefinition {
        read_only: true,
        ..ParameterDefinition::new(
            PART,
            "Detail",
            ParameterGroup::General,
            ParameterKind::Choice(options),
        )
    }
}

impl ComponentModule for Part {
    fn kind(&self) -> ComponentKind {
        ComponentKind::Part
    }

    fn id_prefix(&self) -> &'static str {
        "part"
    }

    fn roles(&self) -> &'static [ComponentRole] {
        &[ComponentRole::Subblock]
    }

    fn criteria(&self) -> &'static [&'static str] {
        &["host", PART]
    }

    fn rules(&self) -> &'static [&'static str] {
        static RULES: LazyLock<Vec<&str>> = LazyLock::new(|| {
            vec![
                format!("Das Detail (part) ist ein gefördertes Teil eines Fensters oder einer Tür mit eigener ID und Datei: parameters.part nennt es, beim Fenster {}, bei der Tür {}.", listed_details(&ComponentKind::Window), listed_details(&ComponentKind::Door))
                    .leak(),
                "Es sitzt als Subblock (role subblock) in genau dem Fenster oder der Tür, aus dem es gefördert wurde (references.hostRef); die Datei liegt im Ordner des obersten Blocks. Nur ein Detail, das der Host hat, und jedes nur einmal (sonst duplicatePart).",
                "Die eigenen Werte des Details stehen nur noch im part, unter demselben Pfad wie vorher im Host (parameters.frame.width), auch ohne Werte als leeres Objekt; der Host hat das Feld nicht mehr (sonst detailInHost). Es gilt der Wert im part vor dem Wert im Typ des Hosts vor dem Standardwert. Einstellungen am Host und am part ändern dieselben Werte.",
                "Layer, Geschoss, Typ, Umbau-Status und AI Access des Hosts gelten auch für das Detail; layerRef, renovationStatus, baseStorey, topStorey und typeRef stehen nie im part.",
                "Ein gefördertes Detail lässt sich nicht wegnehmen (Fensterbank aus, leeres Fenster, Typ ohne das Detail). „Detail zurücknehmen“ (demotePart) gibt seine Werte dem Host zurück und geht nur ohne eigene Subblocks; Löschen des part tut dasselbe und löscht seine Subblocks mit.",
            ]
        });
        &RULES
    }

    /// Of every detail; a component has [`ComponentModule::parameter_list_of`].
    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        let details = opening_details().iter().flat_map(detail_parameters);
        Some(std::iter::once(part_parameter()).chain(details).collect())
    }

    /// Only of its own detail.
    fn parameter_list_of(&self, json: &Value) -> Option<Vec<ParameterDefinition>> {
        let Some(detail) = detail_of_part(json) else {
            return self.parameter_list();
        };
        let parameters = detail_parameters(detail);
        Some(
            std::iter::once(part_parameter())
                .chain(parameters)
                .collect(),
        )
    }

    fn record_path(&self, key: &str) -> Option<String> {
        if key == PART {
            return Some(format!("parameters.{PART}"));
        }
        let detail = opening_details().iter().find(|detail| detail.has(key))?;
        component_module(detail.host())?.record_path(key)
    }

    /// The value its host has.
    fn read(&self, snapshot: &ProjectSnapshot, json: &Value, key: &str) -> Option<ParameterValue> {
        if key == PART {
            return detail_of_part(json)
                .map(|detail| ParameterValue::Text(detail.name().to_string()));
        }
        let host = Host::of(snapshot, json).filter(|host| host.detail.has(key))?;
        host.module.read(snapshot, host.json, key)
    }

    /// The settings written at the hosts, which hold their conditions and write them here.
    fn write(
        &self,
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        let mut hosts = Vec::<Host>::new();
        for id in entity_ids {
            let host = object_json(snapshot, id)
                .and_then(|json| Host::of(snapshot, json))
                .ok_or_else(|| {
                    ProjectKernelError::invalid_change(format!(
                        "{id} is no detail of a window or door"
                    ))
                })?;
            if !hosts.iter().any(|known| known.id == host.id) {
                hosts.push(host);
            }
        }
        // The components of one selection have the parameters of one detail, so hosts of one kind.
        let Some(module) = hosts.first().map(|host| host.module) else {
            return Ok(Vec::new());
        };
        let ids: Vec<String> = hosts.iter().map(|host| host.id.to_string()).collect();
        module.write(snapshot, &ids, settings)
    }

    /// `part` and the few values of the detail that apply.
    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        let Some(detail) = detail_of_part(json) else {
            return Vec::new();
        };
        let parameters = detail_parameters(detail);
        let values = detail.key_values().iter().filter_map(|(name, key)| {
            let condition = parameters
                .iter()
                .find(|parameter| parameter.key == *key)?
                .condition
                .as_ref();
            if condition.is_some_and(|condition| {
                !condition.holds(self.read(snapshot, json, &condition.key).as_ref())
            }) {
                return None;
            }
            match self.read(snapshot, json, key)? {
                ParameterValue::Number(length) => Some((*name, json!(round_length(length)))),
                ParameterValue::Text(text) => Some((*name, json!(text))),
                ParameterValue::Switch(_) | ParameterValue::Rows(_) => None,
            }
        });
        std::iter::once((PART, json!(detail.name())))
            .chain(values)
            .collect()
    }

    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let error = |message: String| {
            ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("part {id} {message}"),
            )
        };
        let references = json.get("references");
        let mut diagnostics = INHERITED
            .iter()
            .filter(|field| json.get(**field).is_some())
            .map(|field| (*field).to_string())
            .chain(
                INHERITED_REFERENCES
                    .iter()
                    .filter(|field| {
                        references.is_some_and(|references| references.get(**field).is_some())
                    })
                    .map(|field| format!("references.{field}")),
            )
            .map(|field| error(format!("must not declare {field}: its host decides it")))
            .collect::<Vec<_>>();

        let Some(detail) = detail_of_part(json) else {
            let names: Vec<&str> = opening_details().iter().map(OpeningDetail::name).collect();
            diagnostics.push(error(format!(
                "must declare parameters.{PART} as one of {}",
                names.join(", ")
            )));
            return diagnostics;
        };
        let (name, field) = (detail.name(), detail.field());
        if detail.values(json).is_none() {
            diagnostics.push(error(format!(
                "must declare parameters.{field}, the values of the detail {name}, as an object"
            )));
        }
        let parameters = json.get("parameters").and_then(Value::as_object);
        diagnostics.extend(
            parameters
                .into_iter()
                .flat_map(|parameters| parameters.keys())
                .filter(|key| ![PART, HOST_POSITION, field].contains(&key.as_str()))
                .map(|key| error(format!("parameters.{key} is no value of the detail {name}"))),
        );
        if parameters
            .and_then(|parameters| parameters.get(HOST_POSITION))
            .is_some_and(|position| position.as_u64().is_none())
        {
            diagnostics.push(error(format!(
                "parameters.{HOST_POSITION} must be a whole number of at least 0"
            )));
        }

        // A missing host is reported for every Subblock alike.
        let Some(object) = object_host_reference(json).and_then(|id| snapshot.first_object(id))
        else {
            return diagnostics;
        };
        let (kind, host_id) = (object.object_type(), object.id());
        let Some(host) = Host::of(snapshot, json) else {
            if object.kind() != detail.host() {
                diagnostics.push(error(format!(
                    "is the detail {name} and requires a {} host, got {kind} host {host_id}",
                    detail.host().record_text()
                )));
            }
            return diagnostics;
        };
        if !detail.is_in(&types::resolved(snapshot, host.json)) {
            diagnostics.push(error(format!(
                "is the detail {name}, which its {kind} {host_id} does not have: „Detail zurücknehmen“ takes it back"
            )));
        }
        if detail.written(host.json).is_some() {
            diagnostics.push(
                error(format!(
                    "holds the values of the detail {name}, but its {kind} {host_id} declares parameters.{field} too"
                ))
                .with_code(DETAIL_IN_HOST),
            );
        }
        // A pair is reported once, at the larger ID.
        let earlier = snapshot
            .objects_hosted_by([host_id])
            .filter(|other| other.kind() == &ComponentKind::Part && other.id() < id)
            .find(|other| {
                object_json(snapshot, other.id()).and_then(detail_of_part) == Some(detail)
            });
        if let Some(other) = earlier {
            diagnostics.push(
                error(format!(
                    "is the detail {name} of {kind} {host_id} a second time, beside part {}",
                    other.id()
                ))
                .with_code(DUPLICATE_PART),
            );
        }
        diagnostics
    }

    fn inherits_from_host(&self) -> bool {
        true
    }

    /// Its values are part of the shape of the window or door.
    fn shapes_host(&self) -> bool {
        true
    }

    /// The Building Materials its detail names; its Layer and Storey are those of its host.
    fn shape_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        let materials = material_references(json)
            .into_iter()
            .map(|(_, material)| material.to_string())
            .collect();
        material_inputs(snapshot, materials)
    }

    /// Its host with all the shape of that depends on: its type, its wall with the Storeys, the
    /// other promoted details.
    fn cache_inputs(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        _partners: &[String],
    ) -> Vec<CacheInput> {
        let mut inputs = self.shape_inputs(snapshot, json);
        inputs.extend(self.output_inputs(snapshot, json));
        inputs
    }

    /// See [`Part::cache_inputs`]; its box is that of its host.
    fn output_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        let Some(host) = Host::of(snapshot, json) else {
            return Vec::new();
        };
        let Some(record) = snapshot
            .first_object(host.id)
            .and_then(|object| snapshot.record(object.record_path()))
        else {
            return Vec::new();
        };
        let mut inputs = vec![CacheInput::new(
            host.id,
            format!("\n# host\n{}", record.text()),
        )];
        inputs.extend(host.module.output_inputs(snapshot, host.json));
        inputs
    }

    /// That of its host, in which it lies. It has no quantities: those of the host count it.
    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        let host = Host::of(snapshot, json)?;
        host.module.bounding_box(snapshot, host.json)
    }

    fn plan_parts(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
        Host::of(snapshot, json)
            .map_or_else(Vec::new, |host| host.module.plan_parts(snapshot, host.json))
    }
}
