//! The module of an opening (#550): what the modules of the window and the door
//! (`window/mod.rs`, `door/mod.rs`) do the same way, once. Each of them is an [`Opening`], which
//! has only what is its own; everything else of its [`ComponentModule`] stands here.

use std::collections::BTreeMap;

use serde_json::Value;

use super::details::{edit_values, lost_part, promoted_detail_stays};
use super::mirror::mirrored_in_host;
use super::{bounding_box, height, inputs, plan_parts, quantities, slab_below};
use crate::component::ComponentModule;
use crate::component::cache_inputs::{CacheInput, hosted_ids};
use crate::component::types::{self, ComponentTypes};
use crate::component_kind::{ComponentKind, ComponentRole};
use crate::connection::RecordEdits;
use crate::derived_outputs::BoundingBox;
use crate::model_view_options::PlanDisplay;
use crate::object_parameters::{
    ParameterDefinition, ParameterSetting, ParameterValue, check_condition, component,
};
use crate::plan_area::PlanPart;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, DerivedModel, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// What the module of one kind of opening has of its own.
pub(in crate::component) trait Opening: Sync {
    /// Its types (#344), which name its Component Kind and the access to its field table.
    fn types() -> &'static ComponentTypes;

    /// See [`ComponentModule::rules`].
    fn opening_rules() -> &'static [&'static str];

    /// See [`ComponentModule::criteria`].
    fn opening_criteria() -> &'static [&'static str];

    /// The Building Materials of the parts of the opening `resolved` (with the values of its
    /// type), for its cache key.
    fn part_materials(resolved: &Value) -> Vec<String>;

    /// See [`ComponentModule::key_values`].
    fn opening_key_values(snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)>;

    /// See [`ComponentModule::validate`].
    fn check(
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic>;
}

impl<O: Opening> ComponentModule for O {
    fn kind(&self) -> ComponentKind {
        O::types().component.clone()
    }

    /// The text of its kind, e.g. `window`.
    fn id_prefix(&self) -> &'static str {
        O::types().component.record_text()
    }

    fn roles(&self) -> &'static [ComponentRole] {
        &[ComponentRole::Subblock]
    }

    fn rules(&self) -> &'static [&'static str] {
        O::opening_rules()
    }

    fn criteria(&self) -> &'static [&'static str] {
        O::opening_criteria()
    }

    fn types(&self) -> Option<&'static ComponentTypes> {
        Some(O::types())
    }

    fn parameter_list(&self) -> Option<Vec<ParameterDefinition>> {
        Some(O::types().schema().parameter_list())
    }

    fn record_path(&self, key: &str) -> Option<String> {
        (O::types().fields.record_path)(key)
    }

    fn standard_values(&self, snapshot: &ProjectSnapshot) -> Option<Vec<ParameterSetting>> {
        Some(O::types().schema().preset_values(snapshot))
    }

    /// The value of the opening, else of its type, else the standard value (#344).
    fn read(&self, snapshot: &ProjectSnapshot, json: &Value, key: &str) -> Option<ParameterValue> {
        (O::types().fields.read)(key, &types::resolved(snapshot, json))
    }

    /// The settings written into the openings at the paths of their fields ([`edit_values`]),
    /// the type as „Typ zuweisen“ (see [`types::assign`]); a setting whose condition does not
    /// hold afterwards is an invalid change, and one that takes a promoted detail off the opening
    /// is refused.
    fn write(
        &self,
        snapshot: &ProjectSnapshot,
        entity_ids: &[String],
        settings: &[ParameterSetting],
    ) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
        let mut edits = RecordEdits::new(snapshot);
        for id in entity_ids {
            let (_, list, _) = component(snapshot, id)?;
            let (values, lost) = edit_values(&mut edits, id, |json| {
                height::keep_fixed_edge(json, settings);
                for setting in O::types().schema().in_field_order(settings) {
                    if setting.key == types::TYPE_REF {
                        types::assign(snapshot, O::types(), json, setting.value.as_ref());
                    } else {
                        // What the opening holds and the condition of a field by the values
                        // with its type (#344, #345), e.g. the sill of the type whose thickness
                        // the window overrides, the share of the active leaf of a door whose
                        // type is double.
                        let reads = types::with_type(snapshot, json).into_owned();
                        (O::types().fields.write)(json, setting, &reads);
                    }
                }
                let reads = types::with_type(snapshot, json);
                let values = list
                    .iter()
                    .map(|parameter| ParameterSetting {
                        key: parameter.key.clone(),
                        value: (O::types().fields.read)(&parameter.key, &reads),
                    })
                    .collect::<Vec<_>>();
                (values, lost_part(snapshot, id, &reads))
            })
            .expect("a component with a readable record can be edited");
            if let Some((detail, part)) = lost {
                return Err(promoted_detail_stays(id, detail, &part));
            }
            for setting in settings.iter().filter(|setting| setting.value.is_some()) {
                check_condition(&list, &values, id, &setting.key)?;
            }
        }
        let mut records = edits.into_changed_records();
        records.retain(|record| record.before() != record.after());
        Ok(records)
    }

    fn key_values(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<(&'static str, Value)> {
        O::opening_key_values(snapshot, json)
    }

    fn validate(
        &self,
        snapshot: &ProjectSnapshot,
        record: &ProjectRecord,
        json: &Value,
    ) -> Vec<ValidationDiagnostic> {
        O::check(snapshot, record, json)
    }

    /// Its hole is in the body of the wall (#331).
    fn shapes_host(&self) -> bool {
        true
    }

    fn shape_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        inputs::shape_inputs(snapshot, json)
    }

    fn cache_inputs(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        _partners: &[String],
    ) -> Vec<CacheInput> {
        let materials = O::part_materials(&types::resolved(snapshot, json));
        inputs::cache_inputs(snapshot, json, materials)
    }

    /// What in it changes its shape, e.g. its promoted details, and the slab its height is
    /// measured from.
    fn searched_components(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<Vec<String>> {
        let mut found = hosted_ids(snapshot, string_field(json, "id")?);
        if let Some(slab) = slab_below::searched_slab(snapshot, &types::resolved(snapshot, json)) {
            found.push(String::new());
            found.extend(slab);
        }
        Some(found)
    }

    fn output_inputs(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
        inputs::output_inputs(snapshot, json)
    }

    fn mirror_hosted(
        &self,
        snapshot: &ProjectSnapshot,
        values: &Value,
        host: &Value,
    ) -> Option<Value> {
        mirrored_in_host(snapshot, values, host)
    }

    fn bounding_box(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<BoundingBox> {
        bounding_box(snapshot, json)
    }

    fn plan_parts(&self, snapshot: &ProjectSnapshot, json: &Value) -> Vec<PlanPart> {
        plan_parts(snapshot, json)
    }

    /// With the profile of its frame, or as the opening with its glass or leaf only (#589).
    fn plan_displays(&self) -> &'static [PlanDisplay] {
        &[PlanDisplay::Detailed, PlanDisplay::Simplified]
    }

    fn quantities(
        &self,
        snapshot: &ProjectSnapshot,
        json: &Value,
        derived: &DerivedModel,
    ) -> BTreeMap<String, f64> {
        quantities(snapshot, json, derived)
    }

    fn lists_quantities(&self) -> bool {
        true
    }
}
