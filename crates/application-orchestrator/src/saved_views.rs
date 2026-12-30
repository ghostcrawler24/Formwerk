//! The Saved Views of the open project: „Saved View anlegen“ (#580) and „Ändern heißt speichern“
//! (#581). What the user sets of an open Saved View holds for the session only
//! ([`UnsavedSettings`]): no file, no Working Change, no Undo Step. „Speichern“ writes it on the
//! common path of every change ([`Orchestrator::apply`] in `changes.rs`) as one Undo Step,
//! „Zurücksetzen“ forgets it.
//!
//! This is the one place for every setting of a Saved View: each is a
//! [`project_kernel::SavedViewSetting`], and the state gives what is saved, what is shown and
//! whether they differ ([`ProjectSavedView`]). A further setting needs its variant in the kernel
//! and in [`SavedViewSetting`] here, and whoever draws with it reads [`UnsavedSettings::shown`].

use std::collections::HashMap;

use project_kernel::{ProjectChange, ProjectSnapshot, SavedView, SavedViewEdit, saved_view_of};
use serde::{Deserialize, Serialize};

use crate::projects::kernel_error;
use crate::{ChangeResult, Orchestrator, OrchestratorError, ProjectState};

/// Input of „Saved View anlegen“, as the UI sends it.
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct NewSavedView {
    /// The View it shows, e.g. `view-001`.
    pub view_id: String,
    /// Its name, e.g. „Umbau 1:50“.
    pub name: String,
    /// The denominator of its scale, 50 for 1:50.
    pub scale: f64,
}

impl From<&NewSavedView> for project_kernel::NewSavedView {
    fn from(saved_view: &NewSavedView) -> Self {
        Self {
            view_id: saved_view.view_id.clone(),
            name: saved_view.name.clone(),
            scale: saved_view.scale,
        }
    }
}

/// A Saved View of the open project (#580) with its settings as saved and as shown (#581).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSavedView {
    /// ID of the Saved View, e.g. `saved-view-001`.
    pub id: String,
    /// Its name, e.g. „Umbau 1:50“; empty if its record has none.
    pub name: String,
    /// The View it shows, one of [`ProjectState::views`]; `null` if its record names none.
    pub view_id: Option<String>,
    /// Its settings as the project has them, which count when it is opened.
    pub saved: SavedViewSettings,
    /// Its settings as its tab shows them now: the saved ones with what was set since.
    pub shown: SavedViewSettings,
    /// Whether something set is not saved yet, so that `shown` differs from `saved`.
    pub unsaved: bool,
}

/// What a Saved View shows its View with (#581).
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SavedViewSettings {
    /// The denominator of the scale, 50 for 1:50; 100 if the record has none that counts.
    pub scale: f64,
}

impl From<project_kernel::SavedViewSettings> for SavedViewSettings {
    fn from(settings: project_kernel::SavedViewSettings) -> Self {
        Self {
            scale: settings.scale,
        }
    }
}

/// One setting of a Saved View with a new value, as the UI sends it (#581).
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "setting", rename_all = "camelCase")]
pub enum SavedViewSetting {
    /// The denominator of the scale, 50 for 1:50; above 0.
    Scale { value: f64 },
}

impl From<&SavedViewSetting> for project_kernel::SavedViewSetting {
    fn from(setting: &SavedViewSetting) -> Self {
        match setting {
            SavedViewSetting::Scale { value } => Self::Scale(*value),
        }
    }
}

/// What was set of the Saved Views and is not saved, by the ID of the Saved View: at most one
/// value per setting, each another than the saved one. Per setting, so that a change of the
/// project from elsewhere, e.g. Rückgängig, a Pull or a switch of the branch, still shows in the
/// settings the user did not touch, and „Speichern“ writes only those the user did.
#[derive(Debug, Default)]
pub(crate) struct UnsavedSettings {
    by_saved_view: HashMap<String, Vec<project_kernel::SavedViewSetting>>,
}

impl UnsavedSettings {
    /// What `saved_view` is shown with: its settings with what was set.
    pub(crate) fn shown(&self, saved_view: &SavedView) -> project_kernel::SavedViewSettings {
        self.of(saved_view.id())
            .iter()
            .fold(saved_view.settings(), |settings, setting| {
                settings.with(setting)
            })
    }

    /// The Saved Views of `snapshot` for the state of the project.
    pub(crate) fn listed(&self, snapshot: &ProjectSnapshot) -> Vec<ProjectSavedView> {
        snapshot
            .saved_views()
            .iter()
            .map(|saved_view| ProjectSavedView {
                id: saved_view.id().to_string(),
                name: saved_view.name().to_string(),
                view_id: saved_view.view_reference().map(String::from),
                saved: saved_view.settings().into(),
                shown: self.shown(saved_view).into(),
                unsaved: !self.of(saved_view.id()).is_empty(),
            })
            .collect()
    }

    /// Goes over to the state `snapshot` of the project: forgets what was set of a Saved View it
    /// has no more, and every value that is the saved one now, e.g. after „Speichern“.
    pub(crate) fn settle(&mut self, snapshot: &ProjectSnapshot) {
        self.by_saved_view.retain(|id, settings| {
            let Ok(saved_view) = saved_view_of(snapshot, id) else {
                return false;
            };
            settings.retain(|setting| is_new(saved_view, setting));
            !settings.is_empty()
        });
    }

    /// Forgets everything set, e.g. when a project is opened.
    pub(crate) fn clear(&mut self) {
        self.by_saved_view.clear();
    }

    fn of(&self, id: &str) -> &[project_kernel::SavedViewSetting] {
        self.by_saved_view.get(id).map_or(&[], Vec::as_slice)
    }

    /// Sets `setting` of `saved_view` in place of the value set before; the saved value sets
    /// nothing.
    fn set(&mut self, saved_view: &SavedView, setting: project_kernel::SavedViewSetting) {
        let settings = self
            .by_saved_view
            .entry(saved_view.id().to_string())
            .or_default();
        settings.retain(|other| !other.sets_same(&setting));
        if is_new(saved_view, &setting) {
            settings.push(setting);
        }
        if settings.is_empty() {
            self.by_saved_view.remove(saved_view.id());
        }
    }
}

/// Whether `setting` is another value than `saved_view` has saved.
fn is_new(saved_view: &SavedView, setting: &project_kernel::SavedViewSetting) -> bool {
    let saved = saved_view.settings();
    saved.with(setting) != saved
}

impl Orchestrator {
    /// „Saved View anlegen“: a new Saved View of a View of the project, with a name and a
    /// scale. Accepted, it is the Undo Step „Saved View anlegen“. An error means there is no
    /// open project, the kernel refuses the change (an empty name, an ID that is no View, a
    /// scale that is not above 0) or the project folder could not be read or written.
    pub fn create_saved_view(
        &mut self,
        saved_view: &NewSavedView,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::CreateSavedView(saved_view.into()))
    }

    /// Shows the Saved View `id` with `settings` instead of the saved ones (#581), all or, with
    /// one it cannot have, none; the saved value again takes the one set back. It holds for the
    /// session through every other change of the project, until [`Self::save_saved_view`] or
    /// [`Self::reset_saved_view`], or until the project no longer has the Saved View; nothing is
    /// written, so there is neither a Working Change nor an Undo Step. An error means there is no
    /// open project, `id` is no Saved View or a value is one it cannot have.
    pub fn change_saved_view(
        &mut self,
        id: &str,
        settings: &[SavedViewSetting],
    ) -> Result<ProjectState, OrchestratorError> {
        let project = self
            .open_project
            .as_ref()
            .ok_or(OrchestratorError::NoOpenProject)?;
        let refused = |error| kernel_error(project.snapshot.root(), error);
        let saved_view = saved_view_of(&project.snapshot, id).map_err(refused)?;
        let settings = settings
            .iter()
            .map(project_kernel::SavedViewSetting::from)
            .collect::<Vec<_>>();
        for setting in &settings {
            setting.check().map_err(refused)?;
        }
        for setting in settings {
            self.unsaved_settings.set(saved_view, setting);
        }
        self.project_state()
    }

    /// „Saved View speichern“ (#581): writes what was set of the Saved View `id` into its record,
    /// all in one change; the other fields stay as the project has them. Accepted, it is the
    /// Undo Step „Saved View speichern“ and nothing is unsaved any more; blocked, what was set
    /// stays. An error means there is no open project, `id` is no Saved View, nothing of it is
    /// unsaved or the project folder could not be read or written.
    pub fn save_saved_view(&mut self, id: &str) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::ChangeSavedView(SavedViewEdit {
            id: id.to_string(),
            settings: self.unsaved_settings.of(id).to_vec(),
        }))
    }

    /// „Zurücksetzen“ (#581), also when the tab of the Saved View `id` is closed: it is shown as
    /// it is saved. An ID without anything unsaved, also one that is gone, changes nothing. An
    /// error means there is no open project.
    pub fn reset_saved_view(&mut self, id: &str) -> Result<ProjectState, OrchestratorError> {
        self.unsaved_settings.by_saved_view.remove(id);
        self.project_state()
    }
}
