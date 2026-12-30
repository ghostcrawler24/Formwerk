//! The Saved Views of the open project: „Saved View anlegen“ (#580), renaming, duplicating and
//! deleting one (#582) and „Ändern heißt speichern“ (#581).
//! What the user sets of an open Saved View holds for the session only
//! ([`ViewSessions`]): no file, no Working Change, no Undo Step. „Speichern“ writes it on the
//! common path of every change ([`Orchestrator::apply`] in `changes.rs`) as one Undo Step,
//! „Zurücksetzen“ forgets it.
//!
//! This is the one place for every setting of a Saved View: each is a
//! [`project_kernel::SavedViewSetting`], and the state gives what is saved, what is shown and
//! whether they differ ([`ProjectSavedView`]). A floor plan View takes all of them but the scale
//! and the region too, e.g. the Pen Set (#583) or the Umbau-Filter (#593): it has the standards,
//! and what is chosen for it holds for the session and cannot be saved. Until a project from
//! before the Views is migrated (#579), the ID of a Storey stands for its View, and what was
//! chosen moves to the View then. An open Saved View has a scene of its own; what a view is drawn
//! with is in `plan_views.rs`.
//!
//! The region (Ausschnitt, #584) is a setting like the others: the UI takes it from the plan
//! shown only when the user says so. Zooming and moving stay in the viewport and never come here.

use std::collections::HashMap;

use project_kernel::{
    IdAlias, ProjectChange, ProjectKernelError, ProjectSnapshot, SavedView, SavedViewEdit,
    saved_view_of,
};
use serde::{Deserialize, Serialize};

use crate::plan_views::{OpenView, PlanDisplay, PlanViews};
use crate::projects::kernel_error;
use crate::{CadAttributeKind, ChangeResult, Orchestrator, OrchestratorError, ProjectState};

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
    /// The part of the View it shows, that of the plan shown (#584); left out, the whole View.
    #[serde(default)]
    #[specta(optional)]
    pub region: Option<ViewRegion>,
    /// The combinations it is shown with, e.g. the Pen Set of the plan shown (#583); left out,
    /// the standards.
    #[serde(default)]
    #[specta(optional)]
    pub combinations: Vec<ViewCombination>,
    /// The Override-Regeln that draw it, by their IDs in their order (#593); left out, none.
    #[serde(default)]
    #[specta(optional)]
    pub override_rules: Vec<String>,
    /// The style it is drawn in (#593); left out, `hiddenLine`.
    #[serde(default)]
    #[specta(optional)]
    pub display_style: DisplayStyle,
}

/// The style a view is drawn in (#593).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum DisplayStyle {
    /// With its areas and hatches, the standard.
    #[default]
    HiddenLine,
    /// With its lines only.
    Wireframe,
}

impl DisplayStyle {
    /// Whether it is the standard.
    fn is_standard(&self) -> bool {
        *self == Self::default()
    }
}

impl From<project_kernel::DisplayStyle> for DisplayStyle {
    fn from(style: project_kernel::DisplayStyle) -> Self {
        match style {
            project_kernel::DisplayStyle::HiddenLine => Self::HiddenLine,
            project_kernel::DisplayStyle::Wireframe => Self::Wireframe,
        }
    }
}

impl From<DisplayStyle> for project_kernel::DisplayStyle {
    fn from(style: DisplayStyle) -> Self {
        match style {
            DisplayStyle::HiddenLine => Self::HiddenLine,
            DisplayStyle::Wireframe => Self::Wireframe,
        }
    }
}

/// The part of its View a Saved View shows when it is opened (Ausschnitt, #584), in metres of the
/// project. Its height follows from the window.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ViewRegion {
    /// The point in its middle, `[x, y]`.
    pub center: [f64; 2],
    /// Its width, above 0.
    pub width: f64,
}

impl From<ViewRegion> for project_kernel::ViewRegion {
    fn from(ViewRegion { center, width }: ViewRegion) -> Self {
        Self { center, width }
    }
}

impl From<project_kernel::ViewRegion> for ViewRegion {
    fn from(project_kernel::ViewRegion { center, width }: project_kernel::ViewRegion) -> Self {
        Self { center, width }
    }
}

/// The combination of a kind a view is shown with, e.g. its Pen Set (#583).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ViewCombination {
    /// Its kind, e.g. `penSet`.
    pub kind: CadAttributeKind,
    /// The ID of the entry, e.g. `pen-set-002`.
    pub id: String,
}

impl From<&NewSavedView> for project_kernel::NewSavedView {
    fn from(saved_view: &NewSavedView) -> Self {
        use project_kernel::SavedViewSetting;

        let region = saved_view
            .region
            .map(|region| SavedViewSetting::Region(Some(region.into())));
        let combinations = saved_view
            .combinations
            .iter()
            .map(|ViewCombination { kind, id }| {
                SavedViewSetting::Combination((*kind).into(), Some(id.clone()))
            });
        let mut settings: Vec<SavedViewSetting> = region.into_iter().chain(combinations).collect();
        // Its record has only what differs from the standard.
        if !saved_view.override_rules.is_empty() {
            let rules = saved_view.override_rules.clone();
            settings.push(SavedViewSetting::OverrideRules(rules));
        }
        if !saved_view.display_style.is_standard() {
            settings.push(SavedViewSetting::Style(saved_view.display_style.into()));
        }
        Self {
            view_id: saved_view.view_id.clone(),
            name: saved_view.name.clone(),
            scale: saved_view.scale,
            settings,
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
    /// The part of the View it shows when it is opened (#584); left out, the whole View.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub region: Option<ViewRegion>,
    /// The combination of each kind it names, e.g. its Pen Set (#583); for a kind left out, and
    /// for an entry the project lacks, the standard counts.
    pub combinations: Vec<ViewCombination>,
    /// The Override-Regeln that draw it, by their IDs in their order (#593), whether the project
    /// has them or not; of two that say something different the later one wins. Left out for
    /// none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    #[specta(optional)]
    pub override_rules: Vec<String>,
    /// The style it is drawn in (#593); left out for the standard, `hiddenLine`.
    #[serde(skip_serializing_if = "DisplayStyle::is_standard")]
    #[specta(optional)]
    pub display_style: DisplayStyle,
}

impl From<project_kernel::SavedViewSettings> for SavedViewSettings {
    fn from(settings: project_kernel::SavedViewSettings) -> Self {
        Self {
            scale: settings.scale,
            region: settings.region.map(ViewRegion::from),
            combinations: settings
                .combinations
                .into_iter()
                .map(|(kind, id)| ViewCombination {
                    kind: kind.into(),
                    id,
                })
                .collect(),
            override_rules: settings.override_rules,
            display_style: settings.style.into(),
        }
    }
}

/// One setting of a Saved View with a new value, as the UI sends it (#581).
#[derive(Debug, Clone, PartialEq, Deserialize, specta::Type)]
#[serde(tag = "setting", rename_all = "camelCase")]
pub enum SavedViewSetting {
    /// The denominator of the scale, 50 for 1:50; above 0.
    Scale { value: f64 },
    /// The part of the View it shows (#584), with a width above 0; `null` for the whole View.
    Region { value: Option<ViewRegion> },
    /// The combination of a kind by its ID, e.g. the Pen Set (#583); `null` for the standard.
    Combination {
        kind: CadAttributeKind,
        id: Option<String>,
    },
    /// The Override-Regeln that draw, by their IDs in their order (#593); one named twice counts
    /// where it stands first.
    OverrideRules { ids: Vec<String> },
    /// The style it is drawn in (#593).
    Style { value: DisplayStyle },
}

impl From<&SavedViewSetting> for project_kernel::SavedViewSetting {
    fn from(setting: &SavedViewSetting) -> Self {
        match setting {
            SavedViewSetting::Scale { value } => Self::Scale(*value),
            SavedViewSetting::Region { value } => Self::Region(value.map(Into::into)),
            SavedViewSetting::Combination { kind, id } => {
                Self::Combination((*kind).into(), id.clone())
            }
            SavedViewSetting::OverrideRules { ids } => Self::OverrideRules(ids.clone()),
            SavedViewSetting::Style { value } => Self::Style((*value).into()),
        }
    }
}

/// The views of the open project in the session: which Saved Views are open, and what was set of
/// a view and is not saved, by the ID of the view. At most one value per setting, each another
/// than the saved one. Per setting, so that a change of the project from elsewhere, e.g.
/// Rückgängig, a Pull or a switch of the branch, still shows in the settings the user did not
/// touch, and „Speichern“ writes only those the user did.
#[derive(Debug, Default)]
pub(crate) struct ViewSessions {
    unsaved: HashMap<String, Vec<project_kernel::SavedViewSetting>>,
    /// The Saved Views open in a tab, in the order they were opened.
    open: Vec<String>,
}

impl ViewSessions {
    /// What the view `id` with the settings `saved` is shown with: those with what was set.
    fn shown(
        &self,
        id: &str,
        saved: project_kernel::SavedViewSettings,
    ) -> project_kernel::SavedViewSettings {
        self.unsaved_of(id)
            .iter()
            .fold(saved, |settings, setting| settings.with(setting))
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
                shown: self.shown(saved_view.id(), saved_view.settings()).into(),
                unsaved: !self.unsaved_of(saved_view.id()).is_empty(),
            })
            .collect()
    }

    /// What the floor plan View `id` is shown with; `None` with the standards.
    pub(crate) fn chosen(&self, id: &str) -> Option<SavedViewSettings> {
        (!self.unsaved_of(id).is_empty()).then(|| self.shown(id, Default::default()).into())
    }

    /// Whether an Override-Regel draws the floor plan of a Storey of `snapshot` or an open Saved
    /// View.
    pub(crate) fn uses_rules(&self, snapshot: &ProjectSnapshot) -> bool {
        let plans = self.plans(snapshot, &[]);
        plans
            .storeys
            .values()
            .chain(plans.open.iter().map(|view| &view.display))
            .any(|display| display.overrides.has_rules())
    }

    /// The floor plans of the open project `snapshot` to draw, whose objects are also known by
    /// `aliases`: of each Storey as its View is shown, and of each open Saved View.
    pub(crate) fn plans(&self, snapshot: &ProjectSnapshot, aliases: &[IdAlias]) -> PlanViews {
        let views = snapshot
            .views()
            .iter()
            .filter_map(|view| Some((view.storey_reference()?, view.id())));
        // The first View of a Storey counts, as for its tab; until it has one (#579), the Storey
        // itself.
        let without = snapshot
            .storeys()
            .iter()
            .map(|storey| (storey.id(), storey.id()));
        let mut storeys = HashMap::new();
        for (storey, view) in views.chain(without) {
            storeys.entry(storey.to_string()).or_insert_with(|| {
                let shown = self.shown(view, Default::default());
                PlanDisplay::of(snapshot, &shown, aliases)
            });
        }
        let open = self
            .open
            .iter()
            .filter_map(|id| {
                let saved_view = saved_view_of(snapshot, id).ok()?;
                let shown = self.shown(id, saved_view.settings());
                Some(OpenView {
                    id: id.clone(),
                    storey_id: storey_of(snapshot, saved_view)?.to_string(),
                    display: PlanDisplay::of(snapshot, &shown, aliases),
                })
            })
            .collect();
        PlanViews {
            standard: PlanDisplay::of(snapshot, &Default::default(), aliases),
            storeys,
            open,
            kept: Vec::new(),
        }
    }

    /// What the Saved View `id` of `snapshot` is drawn with, whether it is open or not. An ID
    /// that is no Saved View is an invalid change.
    pub(crate) fn display(
        &self,
        snapshot: &ProjectSnapshot,
        id: &str,
        aliases: &[IdAlias],
    ) -> Result<PlanDisplay, ProjectKernelError> {
        let saved_view = saved_view_of(snapshot, id)?;
        let shown = self.shown(id, saved_view.settings());
        Ok(PlanDisplay::of(snapshot, &shown, aliases))
    }

    /// Goes over to the state `snapshot` of the project: forgets a view it has no more, and
    /// every value that is the saved one now, e.g. after „Speichern“, or that it cannot have any
    /// more, e.g. a Pen Set that is gone; of the Override-Regeln the others stay. A Saved View
    /// whose floor plan is gone is closed. What was set under the ID of a Storey goes to the View
    /// it has since (#579).
    pub(crate) fn settle(&mut self, snapshot: &ProjectSnapshot) {
        for storey in snapshot.storeys() {
            if let Some(view) = snapshot.floor_plan_view(storey.id())
                && let Some(settings) = self.unsaved.remove(storey.id())
            {
                self.unsaved
                    .entry(view.id().to_string())
                    .or_insert(settings);
            }
        }
        self.unsaved.retain(|id, settings| {
            let Ok(saved) = saved_settings(snapshot, id) else {
                return false;
            };
            *settings = settings
                .iter()
                .filter_map(|setting| setting.left_in(snapshot))
                .filter(|setting| saved.with(setting) != saved)
                .collect();
            !settings.is_empty()
        });
        self.open.retain(|id| {
            saved_view_of(snapshot, id)
                .is_ok_and(|saved_view| storey_of(snapshot, saved_view).is_some())
        });
    }

    /// Closes every view and forgets everything set, e.g. when a project is opened.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    fn unsaved_of(&self, id: &str) -> &[project_kernel::SavedViewSetting] {
        self.unsaved.get(id).map_or(&[], Vec::as_slice)
    }

    /// Sets `setting` of the view `id` with the settings `saved` in place of the value set
    /// before; the saved value sets nothing.
    fn set(
        &mut self,
        id: &str,
        saved: &project_kernel::SavedViewSettings,
        setting: project_kernel::SavedViewSetting,
    ) {
        let settings = self.unsaved.entry(id.to_string()).or_default();
        settings.retain(|other| !other.sets_same(&setting));
        if saved.with(&setting) != *saved {
            settings.push(setting);
        }
        if settings.is_empty() {
            self.unsaved.remove(id);
        }
    }
}

/// What the view `id` of `snapshot` has saved: a Saved View its settings, a floor plan View the
/// standards, as does a Storey that has no View yet (#579). Any other ID is an invalid change.
fn saved_settings(
    snapshot: &ProjectSnapshot,
    id: &str,
) -> Result<project_kernel::SavedViewSettings, ProjectKernelError> {
    let is_floor_plan = snapshot
        .views()
        .iter()
        .any(|view| view.id() == id && view.storey_reference().is_some());
    let is_storey_without_view =
        snapshot.first_storey(id).is_some() && snapshot.floor_plan_view(id).is_none();
    if is_floor_plan || is_storey_without_view {
        return Ok(Default::default());
    }
    saved_view_of(snapshot, id).map(SavedView::settings)
}

/// The Storey of `snapshot` whose floor plan `saved_view` shows, through its View; `None` if the
/// project lacks one of them.
fn storey_of<'s>(snapshot: &'s ProjectSnapshot, saved_view: &SavedView) -> Option<&'s str> {
    let view = snapshot
        .views()
        .iter()
        .find(|view| Some(view.id()) == saved_view.view_reference())?;
    snapshot
        .storeys()
        .iter()
        .map(|storey| storey.id())
        .find(|id| Some(*id) == view.storey_reference())
}

impl Orchestrator {
    /// „Saved View anlegen“: a new Saved View of a View of the project, with a name, a scale
    /// and the other settings of the plan shown, also its region. Accepted, it is the Undo Step
    /// „Saved View anlegen“. An error means there is no open project, the kernel refuses the
    /// change (an empty name, an ID that is no View, a scale or a width of the region that is not
    /// above 0, an unknown combination or rule) or the project folder could not be read or
    /// written.
    pub fn create_saved_view(
        &mut self,
        saved_view: &NewSavedView,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::CreateSavedView(saved_view.into()))
    }

    /// „Saved View umbenennen“ (#582): gives the Saved View `id` the name `name`. Accepted, it is
    /// the Undo Step „Saved View umbenennen“; what is unsaved of it stays unsaved. An error means
    /// there is no open project, `id` is no Saved View, `name` is empty or the one it has, or the
    /// project folder could not be read or written.
    pub fn rename_saved_view(
        &mut self,
        id: &str,
        name: &str,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::RenameSavedView {
            id: id.to_string(),
            name: name.to_string(),
        })
    }

    /// „Saved View duplizieren“ (#582): a new Saved View like `id` as it is saved, without what is
    /// unsaved of it, with an ID of its own and a name no other has („Umbau Kopie“, „Umbau
    /// Kopie 2“). Accepted, it is the Undo Step „Saved View duplizieren“, and `created` in the
    /// Change Entries names it. Errors as with [`Self::delete_saved_view`],
    /// and one if its View is missing.
    pub fn duplicate_saved_view(&mut self, id: &str) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::DuplicateSavedView(id.to_string()))
    }

    /// „Saved View löschen“ (#582): removes the Saved View `id` from the project, and with it what
    /// is unsaved of it. Accepted, it is the Undo Step „Saved View löschen“; Rückgängig brings it
    /// back as it was saved. An error means there is no open project, `id` is no Saved View, e.g.
    /// a View, or the project folder could not be read or written.
    pub fn delete_saved_view(&mut self, id: &str) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::DeleteSavedView(id.to_string()))
    }

    /// Opens the Saved View `id` (#583): the state has a scene of its own for it
    /// ([`ProjectState::view_scenes`]), drawn as it is shown, until [`Self::close_saved_view`],
    /// or until the project no longer has it or its floor plan. No component is built for it.
    /// Nothing is written. An error means there is no open project, `id` is no Saved View or its
    /// floor plan is missing.
    pub fn open_saved_view(&mut self, id: &str) -> Result<ProjectState, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let refused = |error| kernel_error(snapshot.root(), error);
        let saved_view = saved_view_of(snapshot, id).map_err(refused)?;
        if storey_of(snapshot, saved_view).is_none() {
            return Err(OrchestratorError::ViewMissing { id: id.to_string() });
        }
        if self.view_sessions.open.iter().any(|open| open == id) {
            return self.project_state();
        }
        self.view_sessions.open.push(id.to_string());
        self.redraw()
    }

    /// Closes the Saved View `id`: its scene goes, and what is unsaved of it is forgotten, so
    /// that opened again it is as saved (#581). An ID that is not open, also one that is gone,
    /// is no error. An error means there is no open project.
    pub fn close_saved_view(&mut self, id: &str) -> Result<ProjectState, OrchestratorError> {
        self.view_sessions.unsaved.remove(id);
        self.view_sessions.open.retain(|open| open != id);
        if let Some(project) = &mut self.open_project {
            project.scenes.per_view.retain(|scene| scene.view_id != id);
        }
        self.redraw_ai_preview();
        self.project_state()
    }

    /// Shows the Saved View `id` with `settings` instead of the saved ones (#581), all or, with
    /// one it cannot have, none; the saved value again takes the one set back. It holds for the
    /// session through every other change of the project, until [`Self::save_saved_view`],
    /// [`Self::reset_saved_view`] or [`Self::close_saved_view`], or until the project no longer
    /// has the Saved View; nothing is written, so there is neither a Working Change nor an Undo
    /// Step, and no component is built that no view showed. `id` may also be a floor plan View
    /// (#583), or a Storey that has none yet (#579), which takes every setting but the scale and
    /// the region, e.g. the Pen Set or the Umbau-Filter (#593), in place of the standards until
    /// the project is closed; those two are up to its tab. An error means there is no open
    /// project, `id` is none of them or a value is one it cannot have.
    pub fn change_saved_view(
        &mut self,
        id: &str,
        settings: &[SavedViewSetting],
    ) -> Result<ProjectState, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let refused = |error| kernel_error(snapshot.root(), error);
        let saved = saved_settings(snapshot, id).map_err(refused)?;
        let settings = settings
            .iter()
            .map(project_kernel::SavedViewSetting::from)
            .collect::<Vec<_>>();
        let of_saved_view_only = settings.iter().any(|setting| {
            matches!(
                setting,
                project_kernel::SavedViewSetting::Scale(_)
                    | project_kernel::SavedViewSetting::Region(_)
            )
        });
        if of_saved_view_only {
            // Only a Saved View has a scale and a region.
            saved_view_of(snapshot, id).map_err(refused)?;
        }
        for setting in &settings {
            setting.check(snapshot).map_err(refused)?;
        }
        for setting in settings {
            self.view_sessions.set(id, &saved, setting);
        }
        self.redraw()
    }

    /// „Saved View speichern“ (#581): writes what was set of the Saved View `id` into its record,
    /// all in one change; the other fields stay as the project has them. Accepted, it is the
    /// Undo Step „Saved View speichern“ and nothing is unsaved any more; blocked, what was set
    /// stays. An error means there is no open project, `id` is no Saved View, nothing of it is
    /// unsaved or the project folder could not be read or written.
    pub fn save_saved_view(&mut self, id: &str) -> Result<ChangeResult, OrchestratorError> {
        self.apply(&ProjectChange::ChangeSavedView(SavedViewEdit {
            id: id.to_string(),
            settings: self.view_sessions.unsaved_of(id).to_vec(),
        }))
    }

    /// „Zurücksetzen“ (#581): the Saved View `id` is shown as it is saved, a floor plan View
    /// with the standards. An ID without anything unsaved, also one that is gone, changes
    /// nothing. An error means there is no open project.
    pub fn reset_saved_view(&mut self, id: &str) -> Result<ProjectState, OrchestratorError> {
        match self.view_sessions.unsaved.remove(id) {
            Some(_) => self.redraw(),
            None => self.project_state(),
        }
    }
}
