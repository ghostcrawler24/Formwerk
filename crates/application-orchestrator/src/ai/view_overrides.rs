//! The commands of the AI for View Overrides (#596): how a component is drawn in one View. The
//! fields are those of the UI ([`project_kernel::view_override_parameter_list`]), so the result
//! is the View Override the user would have made by hand.
//!
//! A geometry of one View alone does not exist: such a field is refused with the reason and the
//! way that changes the component in every View. A component locked for the AI keeps its drawing
//! too, which the kernel checks (`ai_access.rs` there).

use project_kernel::{
    CadAttributeKind, ProjectChange, ProjectSnapshot, ViewOverrideReset, ViewOverrideSetting,
    view_of_component, view_override_parameter_list,
};
use serde::Deserialize;

use super::catalogues::entries_of;
use super::change_set::label;
use super::saved_views::{missing, unknown_view};
use crate::working_changes::cad_attribute_label;
use crate::{ParameterSetting, ParameterValue};

/// A View Override as the AI proposes it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProposedViewOverride {
    /// The View, the floor plan of the Storey of the components, e.g. `view-001`.
    pub view_id: String,
    /// IDs of the components, at least one.
    pub entity_ids: Vec<String>,
    /// What changes: `visibility` (`visible` or `hidden`), `pen` (its number), `color` and `fill`
    /// (`#rrggbb`) and `lineTypeRef`; with `null` the field goes, the others stay.
    pub settings: Vec<ParameterSetting>,
}

/// The View Overrides the AI proposes to remove.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProposedViewOverrideReset {
    /// The View, e.g. `view-001`.
    pub view_id: String,
    /// IDs of the components that are drawn as everywhere again, at least one; also the ID of a
    /// View Override itself, e.g. of one whose component is missing.
    pub entity_ids: Vec<String>,
}

impl ProposedViewOverride {
    /// The change of the kernel for it.
    pub(super) fn for_kernel(&self) -> ProjectChange {
        ProjectChange::SetViewOverride(ViewOverrideSetting {
            view_id: self.view_id.clone(),
            entity_ids: self.entity_ids.clone(),
            settings: self.settings.iter().cloned().map(Into::into).collect(),
        })
    }

    /// Why the project cannot have it, if it is refused here.
    pub(super) fn refusal(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        self.not_the_drawing()
            .or_else(|| unknown_view(snapshot, &self.view_id))
            .or_else(|| self.drawn_elsewhere(snapshot))
            .or_else(|| self.unknown_line_type(snapshot))
    }

    /// The reason if a field is not about the drawing, e.g. the thickness of a wall.
    fn not_the_drawing(&self) -> Option<String> {
        let fields = view_override_parameter_list();
        let other = self
            .settings
            .iter()
            .find(|setting| fields.iter().all(|field| field.key != setting.key))?;
        let fields: Vec<String> = fields
            .iter()
            .map(|field| format!("{} ({})", field.key, field.label))
            .collect();
        Some(format!(
            "{} gehört nicht zur Darstellung: Ein View Override ändert nur, wie eine View ein \
             Bauteil zeichnet, nie seine Geometrie. Möglich sind {}. Die Geometrie gilt in jeder \
             View; du änderst sie am Bauteil selbst, z. B. mit changeObjectParameters",
            other.key,
            fields.join(", ")
        ))
    }

    /// The reason if a component is drawn in another View, with that View.
    fn drawn_elsewhere(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        self.entity_ids.iter().find_map(|id| {
            let view = view_of_component(snapshot, id).filter(|view| view.id() != self.view_id)?;
            Some(format!(
                "{} steht nicht in {}, sondern in {}",
                label(id, &[snapshot]),
                label(&self.view_id, &[snapshot]),
                label(view.id(), &[snapshot])
            ))
        })
    }

    /// The reason if the project lacks the Line Type, with those it has.
    fn unknown_line_type(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        let line_type = self
            .settings
            .iter()
            .filter(|setting| setting.key == "lineTypeRef")
            .find_map(|setting| match &setting.value {
                Some(ParameterValue::Text(id)) => Some(id),
                _ => None,
            })?;
        let known = entries_of(snapshot, CadAttributeKind::LineType);
        known.iter().all(|entry| entry.id() != line_type).then(|| {
            missing(
                cad_attribute_label(CadAttributeKind::LineType),
                line_type,
                known.iter().map(|entry| (entry.id(), entry.name())),
            )
        })
    }
}

impl ProposedViewOverrideReset {
    /// The change of the kernel for it.
    pub(super) fn for_kernel(&self) -> ProjectChange {
        ProjectChange::ResetViewOverrides(ViewOverrideReset {
            view_id: self.view_id.clone(),
            ids: self.entity_ids.clone(),
        })
    }

    /// Why the project cannot have it, if it is refused here: an unknown View, or components that
    /// have no View Override in it. An ID that is neither is left to the kernel.
    pub(super) fn refusal(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        if let Some(reason) = unknown_view(snapshot, &self.view_id) {
            return Some(reason);
        }
        let named = |id: &str| self.entity_ids.iter().any(|named| named == id);
        let nothing = !self.entity_ids.is_empty()
            && self
                .entity_ids
                .iter()
                .all(|id| snapshot.first_object(id).is_some())
            && !snapshot
                .view_overrides_of(&self.view_id)
                .any(|view_override| view_override.related_object_reference().is_some_and(named));
        nothing.then(|| {
            let components: Vec<String> = self
                .entity_ids
                .iter()
                .map(|id| label(id, &[snapshot]))
                .collect();
            format!(
                "Keinen View Override in {} hat: {}",
                label(&self.view_id, &[snapshot]),
                components.join(", ")
            )
        })
    }
}
