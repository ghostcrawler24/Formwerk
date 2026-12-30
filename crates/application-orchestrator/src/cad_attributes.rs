//! The CAD Attributes of the open project for the attribute editor: per kind the kernel's
//! parameter list, the values of each entry and how often it is used, and „Attribute
//! ändern“ on the path of `changes.rs`. What an entry is and what is valid comes from the
//! Project Kernel.

use project_kernel::{ProjectChange, ProjectSnapshot};
use serde::{Deserialize, Serialize};

use crate::changes::ChangeResult;
use crate::parameters::definition;
use crate::{
    CadAttributeKind, ObjectParameter, Orchestrator, OrchestratorError, ParameterDefinition,
    ParameterSetting, ParameterValue,
};

/// The entries of one kind of CAD Attribute, for its editor.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CadAttributeList {
    pub kind: CadAttributeKind,
    /// The parameter list of an entry of the kind, e.g. name and „Sichtbar“ of a Layer.
    pub parameters: Vec<ParameterDefinition>,
    /// The values a new entry starts with, e.g. „Neuer Layer“, shown.
    pub new_values: Vec<ObjectParameter>,
    /// The entries, in the order of their file.
    pub entries: Vec<CadAttributeEntry>,
    /// The entries Formwerk supplies, each a start for a new entry: the Pen Sets
    /// „Standard“, „Graustufen“ and „Entwurf“ (#184); none for the other kinds.
    pub supplied: Vec<SuppliedCadAttribute>,
}

/// An entry Formwerk supplies, from which a new entry can start.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SuppliedCadAttribute {
    pub name: String,
    /// The values a new entry from it starts with, its name among them.
    pub values: Vec<ObjectParameter>,
}

/// One entry of a CAD Attribute.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CadAttributeEntry {
    pub id: String,
    pub name: String,
    /// The value of each parameter of its kind's list (never `varied`).
    pub values: Vec<ObjectParameter>,
    /// How many components, other entries and Saved Views use it; it cannot be deleted while above 0.
    pub usages: u32,
}

/// One edit of „Attribute ändern“, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum CadAttributeEdit {
    /// A new entry of `kind` with the values of `settings`; the kernel gives it its ID.
    Create {
        kind: CadAttributeKind,
        settings: Vec<ParameterSetting>,
    },
    /// The entry `id` gets the values of `settings`.
    Change {
        id: String,
        settings: Vec<ParameterSetting>,
    },
    /// The entry `id` is deleted.
    Delete { id: String },
}

impl Orchestrator {
    /// The CAD Attributes of the open project, one list per kind in the order Layer, Pen
    /// Set, Hatch Pattern, Surface, Building Material, Assembly, Line Type, Criteria Set (the
    /// saved criteria of *Suchen & Auswählen*, none without `cad/criteria.json`), Layer
    /// Combination (none without `cad/layer-combinations.json`, #176), Window Type and Door
    /// Type (none without their files, #344). An error without an open project.
    pub fn cad_attributes(&self) -> Result<Vec<CadAttributeList>, OrchestratorError> {
        Ok(cad_attributes_of(&self.current_project()?.snapshot))
    }

    /// „Attribute ändern“: applies `edits` to the CAD Attributes of the open project, all
    /// in one change of the Project Kernel. An accepted change is one Undo Step „Attribute
    /// ändern“; the scene follows, e.g. without the components on a Layer now hidden.
    ///
    /// A change the kernel blocks (e.g. deleting a Layer a wall is on) is a result with
    /// [`crate::ChangeStatus::Blocked`] („Die Attribute wurden nicht geändert: …“). An
    /// error means there is no open project, the kernel refuses the change as invalid (an
    /// unknown ID or key, a value of the wrong kind), or it could not read or write the
    /// project folder.
    pub fn change_cad_attributes(
        &mut self,
        edits: &[CadAttributeEdit],
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&kernel_change(edits))
    }

    /// „Attribute ändern“ like [`Self::change_cad_attributes`], but an accepted change is the
    /// Undo Step `step_name` (#174), which Rückgängig and Wiederholen show: the actions of
    /// the Ebenen-Panel, the right-click menu, the Layer Combinations and the surface
    /// catalogue each give theirs, e.g. „Layer ändern“, „Layer ausblenden“, „Layer
    /// sperren“, „Layer entsperren“, „Alle anderen Layer ausblenden“, „Alle Layer
    /// einblenden“, „Layer-Kombination anwenden“, „Layer-Kombination speichern“ or
    /// „Oberfläche übernehmen“.
    pub fn change_cad_attributes_named(
        &mut self,
        edits: &[CadAttributeEdit],
        step_name: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        let change = kernel_change(edits);
        let failure = change.describe().failure();
        self.apply_as(&change, step_name, failure)
    }
}

/// The CAD Attributes of the state `snapshot`, one list per kind as
/// [`Orchestrator::cad_attributes`] says: the open project, or the state of a commit for a
/// view on a Model Branch (#472).
pub(crate) fn cad_attributes_of(snapshot: &ProjectSnapshot) -> Vec<CadAttributeList> {
    let usages = project_kernel::cad_attribute_usages(snapshot);
    let shown = |settings: Vec<project_kernel::ParameterSetting>| {
        settings
            .into_iter()
            .map(|setting| ObjectParameter {
                key: setting.key,
                value: setting.value.map(ParameterValue::from),
                varied: false,
                origin: None,
            })
            .collect()
    };
    project_kernel::CadAttributeKind::ALL
        .into_iter()
        .map(|kind| CadAttributeList {
            kind: kind.into(),
            parameters: project_kernel::cad_attribute_parameter_list(kind)
                .into_iter()
                .map(|parameter| definition(snapshot, parameter))
                .collect(),
            new_values: shown(project_kernel::new_cad_attribute_values(snapshot, kind)),
            entries: entries_of(snapshot, kind)
                .iter()
                .map(|entry| CadAttributeEntry {
                    id: entry.id().to_string(),
                    name: entry.name().to_string(),
                    values: shown(project_kernel::cad_attribute_values(entry)),
                    usages: usages
                        .get(entry.id())
                        .map_or(0, |count| u32::try_from(*count).unwrap_or(u32::MAX)),
                })
                .collect(),
            supplied: supplied(kind, shown),
        })
        .collect()
}

/// The entries of `kind` in `snapshot`; a project without their file has the supplied
/// Umbau-Filters and Modellansichtsoptionen all the same (#586, #588).
fn entries_of(
    snapshot: &ProjectSnapshot,
    kind: project_kernel::CadAttributeKind,
) -> Vec<project_kernel::CadAttribute> {
    match kind {
        project_kernel::CadAttributeKind::RenovationFilter => {
            project_kernel::renovation_filters(snapshot)
        }
        project_kernel::CadAttributeKind::ModelViewOptions => {
            project_kernel::model_view_options(snapshot)
        }
        _ => snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == kind)
            .cloned()
            .collect(),
    }
}

/// The change „Attribute ändern“ of the Project Kernel for `edits`.
fn kernel_change(edits: &[CadAttributeEdit]) -> ProjectChange {
    ProjectChange::ChangeCadAttributes(edits.iter().map(Into::into).collect())
}

/// The entries Formwerk supplies of `kind`, each with its values as `shown` makes them.
fn supplied(
    kind: project_kernel::CadAttributeKind,
    shown: impl Fn(Vec<project_kernel::ParameterSetting>) -> Vec<ObjectParameter>,
) -> Vec<SuppliedCadAttribute> {
    project_kernel::supplied_cad_attribute_values(kind)
        .into_iter()
        .map(|settings| {
            let name = settings
                .iter()
                .find(|setting| setting.key == "name")
                .and_then(|setting| match &setting.value {
                    Some(project_kernel::ParameterValue::Text(name)) => Some(name.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            SuppliedCadAttribute {
                name,
                values: shown(settings),
            }
        })
        .collect()
}

impl From<CadAttributeKind> for project_kernel::CadAttributeKind {
    fn from(kind: CadAttributeKind) -> Self {
        match kind {
            CadAttributeKind::Layer => Self::Layer,
            CadAttributeKind::PenSet => Self::PenSet,
            CadAttributeKind::HatchPattern => Self::HatchPattern,
            CadAttributeKind::Surface => Self::Surface,
            CadAttributeKind::BuildingMaterial => Self::BuildingMaterial,
            CadAttributeKind::Assembly => Self::Assembly,
            CadAttributeKind::LineType => Self::LineType,
            CadAttributeKind::CriteriaSet => Self::CriteriaSet,
            CadAttributeKind::LayerCombination => Self::LayerCombination,
            CadAttributeKind::WindowType => Self::WindowType,
            CadAttributeKind::DoorType => Self::DoorType,
            CadAttributeKind::RenovationFilter => Self::RenovationFilter,
            CadAttributeKind::ModelViewOptions => Self::ModelViewOptions,
            CadAttributeKind::OverrideRule => Self::OverrideRule,
        }
    }
}
