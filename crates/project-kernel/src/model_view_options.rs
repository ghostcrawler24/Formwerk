//! The Modellansichtsoptionen (#588): named entries in `cad/model-view-options.json` that say
//! how a floor plan draws the components, never what they are: `hatches` whether it hatches,
//! `assemblies` whether an Assembly shows all its layers (`"full"`) or those of the Schichtart
//! `core` only (`"core"`), and for each kind of component that knows more than one stage how
//! detailed it is drawn (#589), e.g. `window.display` with a [`PlanDisplay`]: which stages a
//! kind knows says its Component Module ([`crate::ComponentModule::plan_displays`]), its lines
//! make the geometry. Formwerk supplies „Detailliert“ and „Übersicht“, as data in
//! `data/model-view-options.json`; like the Umbau-Filters (`renovation_filters.rs`) a new
//! project gets them in its file, and a project from before has them without one until
//! opening migrates it (`view_migration.rs`, #579).

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::{CadAttribute, CadAttributeKind, ProjectSnapshot};

/// The supplied Modellansichtsoptionen, each `{ name, hatches, assemblies }` and
/// per kind `{ display }`.
const SUPPLIED_MODEL_VIEW_OPTIONS: &str = include_str!("../data/model-view-options.json");

/// The switch that says whether the floor plan hatches; missing, it does.
pub(crate) const HATCHES: &str = "hatches";
/// The field that says which layers of an Assembly the floor plan shows; missing, all.
pub(crate) const ASSEMBLIES: &str = "assemblies";
/// The values of [`ASSEMBLIES`] with their labels.
pub(crate) const ASSEMBLY_DISPLAYS: [(&str, &str); 2] = [("full", "Voll"), (CORE, "Nur Kern")];
const CORE: &str = "core";
/// The field in the object of a Component Kind, e.g. `window`, that says how detailed the
/// floor plan draws its components (#589); missing, [`PlanDisplay::Detailed`].
pub(crate) const DISPLAY: &str = "display";

/// How detailed the floor plan draws the components of a kind (#589).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlanDisplay {
    /// With all their parts, e.g. the frame of a window.
    #[default]
    Detailed,
    /// Reduced to what tells them apart, e.g. the opening and one line for the glass.
    Simplified,
}

impl PlanDisplay {
    /// The value in the file, e.g. `simplified`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::Detailed => "detailed",
            Self::Simplified => "simplified",
        }
    }

    /// What the editor calls it, e.g. „Vereinfacht“.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Detailed => "Detailliert",
            Self::Simplified => "Vereinfacht",
        }
    }
}

/// The Component Kinds whose module names stages for the floor plan, with them (#589).
pub(crate) fn kinds_with_plan_displays()
-> impl Iterator<Item = (ComponentKind, &'static [PlanDisplay])> {
    ComponentKind::KNOWN.into_iter().filter_map(|kind| {
        let displays = component_module(&kind)?.plan_displays();
        (!displays.is_empty()).then_some((kind, displays))
    })
}

/// What the Modellansichtsoptionen of a floor plan set; by default it shows everything.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelViewSettings {
    /// Whether cut areas and cover hatches are hatched.
    pub hatches: bool,
    /// Whether an Assembly with a core shows its core layers only.
    pub core_only: bool,
    /// The kinds whose components are not drawn [`PlanDisplay::Detailed`], with how they are
    /// (#589).
    pub plan_displays: HashMap<ComponentKind, PlanDisplay>,
}

impl ModelViewSettings {
    /// How detailed the floor plan draws the components of `kind`.
    pub fn plan_display(&self, kind: &ComponentKind) -> PlanDisplay {
        self.plan_displays.get(kind).copied().unwrap_or_default()
    }

    /// What `options`, the fields of Modellansichtsoptionen, set.
    pub fn of(options: &Value) -> Self {
        let displayed = |kind: &ComponentKind, displays: &[PlanDisplay]| {
            let value = options.get(kind.record_text())?.get(DISPLAY)?.as_str()?;
            displays
                .iter()
                .copied()
                .find(|display| display.value() == value)
        };
        Self {
            hatches: options.get(HATCHES).and_then(Value::as_bool) != Some(false),
            core_only: options.get(ASSEMBLIES).and_then(Value::as_str) == Some(CORE),
            plan_displays: kinds_with_plan_displays()
                .filter_map(|(kind, displays)| {
                    let display = displayed(&kind, displays)?;
                    (display != PlanDisplay::default()).then_some((kind, display))
                })
                .collect(),
        }
    }
}

impl Default for ModelViewSettings {
    fn default() -> Self {
        Self {
            hatches: true,
            core_only: false,
            plan_displays: HashMap::new(),
        }
    }
}

/// The entries of the supplied Modellansichtsoptionen for `cad/model-view-options.json`, each
/// with the ID `next_id` gives before its other fields.
pub(crate) fn supplied_model_view_options_entries(
    mut next_id: impl FnMut() -> String,
) -> Vec<Value> {
    let supplied: Vec<Map<String, Value>> = serde_json::from_str(SUPPLIED_MODEL_VIEW_OPTIONS)
        .expect("the supplied Modellansichtsoptionen are a JSON array of objects");
    supplied
        .into_iter()
        .map(|options| {
            let mut entry = Map::new();
            entry.insert("id".to_string(), Value::from(next_id()));
            entry.extend(options);
            Value::Object(entry)
        })
        .collect()
}

/// The supplied entries as a project without the file has them: with the IDs
/// `model-view-options-001` and following, those of a new project.
pub(crate) fn entries_without_file() -> Vec<Value> {
    let prefix = CadAttributeKind::ModelViewOptions.id_prefix();
    let mut number = 0;
    supplied_model_view_options_entries(|| {
        number += 1;
        format!("{prefix}-{number:03}")
    })
}

/// The Modellansichtsoptionen of `snapshot` in the order of its file; the supplied ones for a
/// project without `cad/model-view-options.json`.
pub fn model_view_options(snapshot: &ProjectSnapshot) -> Vec<CadAttribute> {
    let path = CadAttributeKind::ModelViewOptions.record_path();
    if snapshot.record(path).is_some() {
        return snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::ModelViewOptions)
            .cloned()
            .collect();
    }
    entries_without_file()
        .into_iter()
        .filter_map(|json| {
            CadAttribute::of(
                CadAttributeKind::ModelViewOptions,
                PathBuf::from(path),
                json,
            )
        })
        .collect()
}

/// The entry of `snapshot` that applies with `chosen` chosen: that one if the project has it,
/// else the first; `None` without an entry.
pub fn model_view_option(snapshot: &ProjectSnapshot, chosen: Option<&str>) -> Option<CadAttribute> {
    let mut entries = model_view_options(snapshot);
    let index = entries
        .iter()
        .position(|entry| Some(entry.id()) == chosen)
        .unwrap_or(0);
    (index < entries.len()).then(|| entries.swap_remove(index))
}

/// What the entry [`model_view_option`] gives sets.
pub fn model_view_settings(snapshot: &ProjectSnapshot, chosen: Option<&str>) -> ModelViewSettings {
    model_view_option(snapshot, chosen)
        .map(|entry| ModelViewSettings::of(entry.json()))
        .unwrap_or_default()
}
