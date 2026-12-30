//! The commands of the AI for Views and Saved Views (#595): creating a Saved View, setting it,
//! and the floor plan View of a Storey that lacks one. The settings are those the UI sends
//! ([`SavedViewSetting`]), so the result is the Saved View the user would have made by hand.
//!
//! [`view_entry`] and [`saved_view_entry`] name them in the context, in the same form.
//!
//! What the project cannot do is refused before the kernel checks it, in German and with the
//! entries there are ([`missing`]), so that the one repair of the AI can name a right one.

use project_kernel::{
    CadAttributeKind, ProjectChange, ProjectKernelError, ProjectSnapshot, SavedView, SavedViewEdit,
    SavedViewSettings, View, saved_view_of,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::catalogues::entries_of;
use super::change_set::label;
use crate::SavedViewSetting;
use crate::working_changes::cad_attribute_label;

/// A new Saved View as the AI proposes it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProposedSavedView {
    /// The View it shows, e.g. `view-001`.
    pub view_id: String,
    /// Its name, e.g. „Umbau 1:50“.
    pub name: String,
    /// The denominator of its scale, 50 for 1:50.
    pub scale: f64,
    /// What else it is shown with; left out, the standards.
    #[serde(default)]
    #[specta(optional)]
    pub settings: Vec<SavedViewSetting>,
}

/// New settings of a Saved View as the AI proposes them.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProposedSavedViewEdit {
    /// The Saved View, e.g. `saved-view-001`.
    pub saved_view_id: String,
    /// What it gets, at least one setting; every other stays as it is.
    pub settings: Vec<SavedViewSetting>,
}

impl ProposedSavedView {
    /// The change of the kernel for it, with the settings up to the first that is refused.
    pub(super) fn for_kernel(&self, snapshot: &ProjectSnapshot) -> ProjectChange {
        let shown = self.applied(snapshot).shown;
        ProjectChange::CreateSavedView(project_kernel::NewSavedView {
            view_id: self.view_id.clone(),
            name: self.name.clone(),
            scale: shown.scale,
            settings: beside_the_standards(shown),
        })
    }

    /// Why the project cannot have it, if it is refused here.
    pub(super) fn refusal(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        unknown_view(snapshot, &self.view_id).or_else(|| self.applied(snapshot).refused)
    }

    fn applied(&self, snapshot: &ProjectSnapshot) -> Applied {
        let start = SavedViewSettings {
            scale: self.scale,
            ..SavedViewSettings::default()
        };
        Applied::of(&self.settings, start, snapshot)
    }
}

impl ProposedSavedViewEdit {
    /// The change of the kernel for it, with the settings up to the first that is refused.
    pub(super) fn for_kernel(&self, snapshot: &ProjectSnapshot) -> ProjectChange {
        let settings = saved_view_of(snapshot, &self.saved_view_id)
            .map(|saved_view| Applied::of(&self.settings, saved_view.settings(), snapshot).settings)
            .unwrap_or_default();
        ProjectChange::ChangeSavedView(SavedViewEdit {
            id: self.saved_view_id.clone(),
            settings,
        })
    }

    /// Why the project cannot have it, if it is refused here.
    pub(super) fn refusal(&self, snapshot: &ProjectSnapshot) -> Option<String> {
        let id = &self.saved_view_id;
        let Ok(saved_view) = saved_view_of(snapshot, id) else {
            let saved_views = snapshot
                .saved_views()
                .iter()
                .map(|saved_view| (saved_view.id(), saved_view.name()));
            return Some(missing("Saved View", id, saved_views));
        };
        let saved = saved_view.settings();
        let applied = Applied::of(&self.settings, saved.clone(), snapshot);
        applied.refused.or_else(|| {
            (applied.shown == saved)
                .then(|| format!("{} hat diese Einstellungen schon", label(id, &[snapshot])))
        })
    }
}

/// Why nothing can name the View `id`, with the Views there are: the project lacks it.
pub(super) fn unknown_view(snapshot: &ProjectSnapshot, id: &str) -> Option<String> {
    let views = snapshot.views();
    views.iter().all(|view| view.id() != id).then(|| {
        let known = views
            .iter()
            .map(|view| (view.id(), view.name().unwrap_or_default()));
        missing("View", id, known)
    })
}

/// Why the Storey `storey_id` gets no floor plan View: the project lacks it, or it has one.
pub(super) fn floor_plan_view_refusal(
    snapshot: &ProjectSnapshot,
    storey_id: &str,
) -> Option<String> {
    if snapshot.first_storey(storey_id).is_none() {
        let storeys = snapshot
            .storeys()
            .iter()
            .map(|storey| (storey.id(), storey.name()));
        return Some(missing("Geschoss", storey_id, storeys));
    }
    let view = snapshot.floor_plan_view(storey_id)?;
    Some(format!(
        "{} hat seine Grundriss-View schon: {}",
        label(storey_id, &[snapshot]),
        label(view.id(), &[snapshot])
    ))
}

/// What the settings of the AI do to a Saved View, one after the other.
struct Applied {
    /// Those that change something, as the kernel takes them, up to the first refused.
    settings: Vec<project_kernel::SavedViewSetting>,
    /// What the Saved View is shown with after them.
    shown: SavedViewSettings,
    /// Why the next one is refused.
    refused: Option<String>,
}

impl Applied {
    /// `settings` on a Saved View shown with `shown` in the project `snapshot`.
    fn of(
        settings: &[SavedViewSetting],
        shown: SavedViewSettings,
        snapshot: &ProjectSnapshot,
    ) -> Self {
        let mut applied = Self {
            settings: Vec::new(),
            shown,
            refused: None,
        };
        for setting in settings {
            match for_kernel(setting, &applied.shown, snapshot) {
                Ok(setting) => {
                    let shown = applied.shown.with(&setting);
                    if shown != applied.shown {
                        applied.shown = shown;
                        applied.settings.push(setting);
                    }
                }
                Err(reason) => {
                    applied.refused = Some(reason);
                    break;
                }
            }
        }
        applied
    }
}

/// `setting` as the kernel takes it for a Saved View shown with `shown`, or why the project
/// cannot have it. Own values (#594) of a kind the Saved View has none of start with those it is
/// shown with, as after „Eigene Einstellungen“.
fn for_kernel(
    setting: &SavedViewSetting,
    shown: &SavedViewSettings,
    snapshot: &ProjectSnapshot,
) -> Result<project_kernel::SavedViewSetting, String> {
    let checked = || -> Result<project_kernel::SavedViewSetting, ProjectKernelError> {
        let checked = match setting {
            SavedViewSetting::Own { kind, .. } if shown.own_values((*kind).into()).is_none() => {
                let made_own = shown.made_own(snapshot, (*kind).into())?;
                setting.on(&shown.with(&made_own))?
            }
            _ => setting.on(shown)?,
        };
        checked.check(snapshot)?;
        Ok(checked)
    };
    checked().map_err(|error| unknown_entry(setting, snapshot).unwrap_or_else(|| error.to_string()))
}

/// The entry `setting` names that the project lacks, with those it has; `None` if it names none
/// such.
fn unknown_entry(setting: &SavedViewSetting, snapshot: &ProjectSnapshot) -> Option<String> {
    let (kind, ids): (CadAttributeKind, &[String]) = match setting {
        SavedViewSetting::Combination { kind, id } => ((*kind).into(), id.as_slice()),
        SavedViewSetting::OverrideRules { ids } => (CadAttributeKind::OverrideRule, ids),
        _ => return None,
    };
    // A kind no Saved View names has another reason.
    if matches!(setting, SavedViewSetting::Combination { .. })
        && project_kernel::SavedViewSetting::Combination(kind, None)
            .check(snapshot)
            .is_err()
    {
        return None;
    }
    let entries = entries_of(snapshot, kind);
    let id = ids
        .iter()
        .find(|id| entries.iter().all(|entry| entry.id() != id.as_str()))?;
    Some(missing(
        cad_attribute_label(kind),
        id,
        entries.iter().map(|entry| (entry.id(), entry.name())),
    ))
}

/// The settings of a new Saved View shown with `shown`, without its scale: only what differs from
/// the standards, in the order the UI sends them, so that its record is the same however the AI
/// ordered them.
fn beside_the_standards(shown: SavedViewSettings) -> Vec<project_kernel::SavedViewSetting> {
    use project_kernel::SavedViewSetting as Setting;

    let mut settings = Vec::new();
    if shown.region.is_some() {
        settings.push(Setting::Region(shown.region));
    }
    settings.extend(
        shown
            .combinations
            .into_iter()
            .map(|(kind, id)| Setting::Combination(kind, Some(id))),
    );
    if !shown.override_rules.is_empty() {
        settings.push(Setting::OverrideRules(shown.override_rules));
    }
    if shown.style != project_kernel::DisplayStyle::default() {
        settings.push(Setting::Style(shown.style));
    }
    settings.extend(
        shown
            .own
            .into_iter()
            .map(|(kind, values)| Setting::Own(kind, values)),
    );
    settings
}

/// `view` of `snapshot` as the overview names it: ID, name and Storey, and in `overrides` its View
/// Overrides (#596), the ID of each with the one of its component.
pub(super) fn view_entry(snapshot: &ProjectSnapshot, view: &View) -> Value {
    let mut entry = Map::new();
    entry.insert("id".to_string(), json!(view.id()));
    if let Some(name) = view.name() {
        entry.insert("name".to_string(), json!(name));
    }
    if let Some(storey) = view.storey_reference() {
        entry.insert("storey".to_string(), json!(storey));
    }
    let overrides: Map<String, Value> = snapshot
        .view_overrides_of(view.id())
        .map(|view_override| {
            let component = view_override.related_object_reference();
            (view_override.id().to_string(), json!(component))
        })
        .collect();
    if !overrides.is_empty() {
        entry.insert("overrides".to_string(), Value::Object(overrides));
    }
    Value::Object(entry)
}

/// `saved_view` as the overview names it: ID, name, View and scale, and in `settings` what differs
/// from the standards, each as the commands take it; of own values only their kind.
pub(super) fn saved_view_entry(saved_view: &SavedView) -> Value {
    use project_kernel::SavedViewSetting as Setting;

    let shown = saved_view.settings();
    let kind = |kind: CadAttributeKind| crate::CadAttributeKind::from(kind);
    let mut entry = Map::new();
    entry.insert("id".to_string(), json!(saved_view.id()));
    entry.insert("name".to_string(), json!(saved_view.name()));
    if let Some(view) = saved_view.view_reference() {
        entry.insert("view".to_string(), json!(view));
    }
    entry.insert("scale".to_string(), json!(shown.scale));
    let settings: Vec<Value> = beside_the_standards(shown)
        .into_iter()
        .map(|setting| match setting {
            Setting::Scale(scale) => json!({ "setting": "scale", "value": scale }),
            Setting::Region(region) => {
                json!({ "setting": "region", "value": region.map(crate::ViewRegion::from) })
            }
            Setting::Combination(of, id) => {
                json!({ "setting": "combination", "kind": kind(of), "id": id })
            }
            Setting::OverrideRules(ids) => json!({ "setting": "overrideRules", "ids": ids }),
            Setting::Own(of, _) => json!({ "setting": "own", "kind": kind(of) }),
            Setting::Style(style) => {
                json!({ "setting": "style", "value": crate::DisplayStyle::from(style) })
            }
        })
        .collect();
    if !settings.is_empty() {
        entry.insert("settings".to_string(), Value::Array(settings));
    }
    Value::Object(entry)
}

/// „Stiftset pen-set-009 gibt es im Projekt nicht; vorhanden: pen-set-001 „Standard“, …“ for the
/// `what` called `id`, with the ID and name of each of the `known` ones.
pub(super) fn missing<'a>(
    what: &str,
    id: &str,
    known: impl Iterator<Item = (&'a str, &'a str)>,
) -> String {
    let known: Vec<String> = known
        .map(|(id, name)| {
            if name.is_empty() {
                id.to_string()
            } else {
                format!("{id} „{name}“")
            }
        })
        .collect();
    let known = if known.is_empty() {
        "keine".to_string()
    } else {
        known.join(", ")
    };
    format!("{what} {id} gibt es im Projekt nicht; vorhanden: {known}")
}
