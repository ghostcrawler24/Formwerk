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
//! For a combination or the Override-Regeln a Saved View may have own values (#594,
//! [`OwnSettings`]) instead of naming an entry: „Eigene Einstellungen“ gives it those it is shown
//! with, one Undo Step. Editing them is a setting like the others, shown at once and written with
//! „Speichern“. „Als Kombination speichern…“ makes an entry of the project of them, which the
//! Saved View names from then on, one Undo Step.
//!
//! The region (Ausschnitt, #584) is a setting like the others: the UI takes it from the plan
//! shown only when the user says so. Zooming and moving stay in the viewport and never come here.

use std::collections::HashMap;

use project_kernel::{
    IdAlias, ProjectChange, ProjectKernelError, ProjectSnapshot, SavedView, SavedViewCombination,
    SavedViewEdit, saved_view_of,
};
use serde::{Deserialize, Serialize};

use crate::plan_views::{OpenView, PlanDisplay, PlanViews};
use crate::projects::kernel_error;
use crate::{
    CadAttributeKind, ChangeResult, ChangeStatus, DisplayChange, Orchestrator, OrchestratorError,
    ParameterSetting, ProjectState,
};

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
    /// The Saved View whose own values (#594), as it is shown now, it gets too, e.g. the one of
    /// the plan shown; left out, none.
    #[serde(default)]
    #[specta(optional)]
    pub own_of: Option<String>,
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

/// Values of its own a Saved View has instead of naming an entry of the project (#594).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct OwnSettings {
    /// What they stand for: the kind of a combination, e.g. `penSet`, or `overrideRule`.
    pub kind: CadAttributeKind,
    /// The values of the one combination, by the keys of the parameters of such an entry without
    /// the name; of the Override-Regeln those of each in their order, with its name.
    pub entries: Vec<Vec<ParameterSetting>>,
}

/// The own values `settings` have, each kind with its entries.
fn own_settings(settings: &project_kernel::SavedViewSettings) -> Vec<OwnSettings> {
    settings
        .own
        .iter()
        .map(|(kind, _)| OwnSettings {
            kind: (*kind).into(),
            entries: settings
                .own_entries(*kind)
                .unwrap_or_default()
                .into_iter()
                .map(|entry| {
                    project_kernel::own_values(*kind, entry)
                        .into_iter()
                        .map(ParameterSetting::from)
                        .collect()
                })
                .collect(),
        })
        .collect()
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
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[specta(optional)]
    pub override_rules: Vec<String>,
    /// Its own values (#594), at most once per kind, which is neither in `combinations` nor in
    /// `overrideRules` then. Left out for none.
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    #[specta(optional)]
    pub own: Vec<OwnSettings>,
    /// The style it is drawn in (#593); left out for the standard, `hiddenLine`.
    #[serde(skip_serializing_if = "DisplayStyle::is_standard", default)]
    #[specta(optional)]
    pub display_style: DisplayStyle,
}

impl From<project_kernel::SavedViewSettings> for SavedViewSettings {
    fn from(settings: project_kernel::SavedViewSettings) -> Self {
        Self {
            own: own_settings(&settings),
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
    /// Other own values of a kind the Saved View has some of (#594), see [`OwnSettings`]: for a
    /// combination the values that change, for the Override-Regeln all values of each, those
    /// that draw from then on.
    Own {
        kind: CadAttributeKind,
        entries: Vec<Vec<ParameterSetting>>,
    },
    /// The style it is drawn in (#593).
    Style { value: DisplayStyle },
}

impl SavedViewSetting {
    /// The setting of the kernel for a view shown with `shown`; an invalid change for own values
    /// it does not have or that are no values of the kind, and for a value no Saved View of
    /// `snapshot` can have.
    pub(crate) fn on(
        &self,
        shown: &project_kernel::SavedViewSettings,
        snapshot: &ProjectSnapshot,
    ) -> Result<project_kernel::SavedViewSetting, ProjectKernelError> {
        use project_kernel::SavedViewSetting as Setting;

        let setting = match self {
            Self::Scale { value } => Setting::Scale(*value),
            Self::Region { value } => Setting::Region(value.map(Into::into)),
            Self::Combination { kind, id } => Setting::Combination((*kind).into(), id.clone()),
            Self::OverrideRules { ids } => Setting::OverrideRules(ids.clone()),
            Self::Own { kind, entries } => {
                let entries: Vec<Vec<project_kernel::ParameterSetting>> = entries
                    .iter()
                    .map(|settings| settings.iter().cloned().map(Into::into).collect())
                    .collect();
                shown.edited_own((*kind).into(), &entries)?
            }
            Self::Style { value } => Setting::Style((*value).into()),
        };
        setting.check(snapshot)?;
        Ok(setting)
    }
}

/// Settings on a view, one after the other: each goes by what the view is shown with after those
/// before it, so that two on own values of the same kind both count.
pub(crate) struct AppliedSettings<E> {
    /// Those that change something, as the kernel takes them, up to the first refused.
    pub(crate) settings: Vec<project_kernel::SavedViewSetting>,
    /// What the view is shown with after them.
    pub(crate) shown: project_kernel::SavedViewSettings,
    /// Why the next one is refused.
    pub(crate) refused: Option<E>,
}

impl<E> AppliedSettings<E> {
    /// `settings` on a view shown with `shown`; `for_kernel` gives each as the kernel takes it for
    /// a view shown with the settings given, or why it is refused.
    pub(crate) fn of(
        settings: &[SavedViewSetting],
        shown: project_kernel::SavedViewSettings,
        for_kernel: impl Fn(
            &SavedViewSetting,
            &project_kernel::SavedViewSettings,
        ) -> Result<project_kernel::SavedViewSetting, E>,
    ) -> Self {
        let mut applied = Self {
            settings: Vec::new(),
            shown,
            refused: None,
        };
        for setting in settings {
            match for_kernel(setting, &applied.shown) {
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

    /// Whether an Override-Regel draws a view of `snapshot` for which something is set or that is
    /// open; any other is a floor plan with the standards, which no rule draws.
    pub(crate) fn uses_rules(&self, snapshot: &ProjectSnapshot) -> bool {
        self.unsaved.keys().chain(&self.open).any(|id| {
            saved_settings(snapshot, id).is_ok_and(|saved| {
                let shown = self.shown(id, saved);
                !shown.applied_rules(snapshot).is_empty()
            })
        })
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
    /// more, e.g. a Pen Set that is gone or own values after „Eigene Einstellungen“ was undone
    /// (#594); of the Override-Regeln the others stay. A Saved View
    /// whose floor plan is gone is closed. A view that has another ID in `snapshot`, by `aliases`
    /// or because its Storey got its View, keeps all of it ([`view_id_in`], #579).
    pub(crate) fn settle(&mut self, snapshot: &ProjectSnapshot, aliases: &[IdAlias]) {
        self.rename(|id| view_id_in(snapshot, aliases, id));
        self.unsaved.retain(|id, settings| {
            let Ok(saved) = saved_settings(snapshot, id) else {
                return false;
            };
            *settings = settings
                .iter()
                .filter_map(|setting| setting.left_in(snapshot))
                .filter(|setting| saved.can_have(setting) && saved.with(setting) != saved)
                .collect();
            !settings.is_empty()
        });
        self.open.retain(|id| {
            saved_view_of(snapshot, id)
                .is_ok_and(|saved_view| storey_of(snapshot, saved_view).is_some())
        });
    }

    /// Gives every view the ID `id_now` names for its ID, with what is unsaved of it, and a
    /// Saved View that is open stays so. What is set under the new ID already counts.
    pub(crate) fn rename(&mut self, id_now: impl Fn(&str) -> String) {
        let (mut unsaved, renamed): (HashMap<_, _>, HashMap<_, _>) =
            std::mem::take(&mut self.unsaved)
                .into_iter()
                .partition(|(id, _)| id_now(id) == *id);
        for (id, settings) in renamed {
            unsaved.entry(id_now(&id)).or_insert(settings);
        }
        self.unsaved = unsaved;
        for id in std::mem::take(&mut self.open) {
            let id = id_now(&id);
            if !self.open.contains(&id) {
                self.open.push(id);
            }
        }
    }

    /// Closes every view and forgets everything set, e.g. when a project is opened.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Forgets what was set of `kind` for the view `id`, a named entry or own values.
    fn forget(&mut self, id: &str, kind: project_kernel::CadAttributeKind) {
        let of_kind = project_kernel::SavedViewSetting::Own(kind, Default::default());
        if let Some(settings) = self.unsaved.get_mut(id) {
            settings.retain(|setting| !setting.sets_same(&of_kind));
            if settings.is_empty() {
                self.unsaved.remove(id);
            }
        }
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

/// The ID the view `id`, a View or a Saved View, has in `snapshot`, whose entities are also known by
/// `aliases`: the Main ID it got in a merge, or the Branch ID it still has in a branch that is not
/// updated since; for a Storey that has its View meanwhile (#579), that View. An ID `snapshot` has,
/// and one it has under no other, stays.
pub(crate) fn view_id_in(snapshot: &ProjectSnapshot, aliases: &[IdAlias], id: &str) -> String {
    let is_view = |id: &str| {
        snapshot.views().iter().any(|view| view.id() == id) || saved_view_of(snapshot, id).is_ok()
    };
    if is_view(id) {
        return id.to_string();
    }
    aliases
        .iter()
        .filter(|alias| [alias.earlier(), alias.current()].contains(&id))
        .flat_map(|alias| [alias.current(), alias.earlier()])
        .find(|other| is_view(other))
        .or_else(|| snapshot.floor_plan_view(id).map(|view| view.id()))
        .unwrap_or(id)
        .to_string()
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
    /// above 0, an unknown combination or rule), `own_of` is no Saved View or the project folder
    /// could not be read or written.
    pub fn create_saved_view(
        &mut self,
        saved_view: &NewSavedView,
    ) -> Result<ChangeResult, OrchestratorError> {
        let mut new = project_kernel::NewSavedView::from(saved_view);
        if let Some(own_of) = &saved_view.own_of {
            let own = self.shown_saved_view(own_of)?.own;
            let own = own
                .into_iter()
                .map(|(kind, values)| project_kernel::SavedViewSetting::Own(kind, values));
            new.settings.extend(own);
        }
        self.apply(&ProjectChange::CreateSavedView(new))
    }

    /// What the Saved View `id` is shown with now. An error means there is no open project or `id`
    /// is no Saved View.
    fn shown_saved_view(
        &self,
        id: &str,
    ) -> Result<project_kernel::SavedViewSettings, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let saved =
            saved_view_of(snapshot, id).map_err(|error| kernel_error(snapshot.root(), error))?;
        Ok(self.view_sessions.shown(id, saved.settings()))
    }

    /// „Eigene Einstellungen“ (#594): gives the Saved View `id` values of its own of `kind`, those
    /// it is shown with now: of the entry it names, also one not saved yet, or of the standard, or
    /// of the Override-Regeln that draw it. Accepted, it is the Undo Step „Eigene Einstellungen“;
    /// what else is unsaved of it stays unsaved. From then on it no longer follows that entry. An
    /// error means there is no open project, `id` is no Saved View, `kind` is none it can have or
    /// has own values of already, or the project folder could not be read or written.
    pub fn use_own_settings(
        &mut self,
        id: &str,
        kind: CadAttributeKind,
    ) -> Result<ChangeResult, OrchestratorError> {
        let shown = self.shown_saved_view(id)?;
        let snapshot = &self.current_project()?.snapshot;
        let own = shown
            .made_own(snapshot, kind.into())
            .map_err(|error| kernel_error(snapshot.root(), error))?;
        let change = ProjectChange::ChangeSavedView(SavedViewEdit {
            id: id.to_string(),
            settings: vec![own],
        });
        self.apply_to_kind(id, kind, |orchestrator| {
            orchestrator.apply_as(
                &change,
                "Eigene Einstellungen",
                "Die Saved View bekam keine eigenen Einstellungen",
            )
        })
    }

    /// „Als Kombination speichern…“ (#594): makes an entry of the project of the own values of
    /// `kind` the Saved View `id` is shown with now, also of those not saved yet, with the name in
    /// `names`; of the Override-Regeln one each, `names` in their order. The Saved View names it
    /// from then on. Accepted, it is the Undo Step „Als Kombination speichern“, and `created` in
    /// the Change Entries names the new entries; what else is unsaved stays unsaved. An error means
    /// there is no open project, `id` is no Saved View, it has no own values of `kind`, `names` are
    /// not one per entry or one is empty, or the project folder could not be read or written.
    pub fn save_as_combination(
        &mut self,
        id: &str,
        kind: CadAttributeKind,
        names: &[String],
    ) -> Result<ChangeResult, OrchestratorError> {
        let shown = self.shown_saved_view(id)?;
        let change = ProjectChange::SaveAsCombination(SavedViewCombination {
            id: id.to_string(),
            kind: kind.into(),
            values: shown.own_values(kind.into()).cloned().unwrap_or_default(),
            names: names.to_vec(),
        });
        self.apply_to_kind(id, kind, |orchestrator| orchestrator.apply(&change))
    }

    /// Runs `apply`, which writes what the Saved View `id` is shown with of `kind`: accepted,
    /// nothing of `kind` is unsaved any more; otherwise what was set stays.
    fn apply_to_kind(
        &mut self,
        id: &str,
        kind: CadAttributeKind,
        apply: impl FnOnce(&mut Self) -> Result<ChangeResult, OrchestratorError>,
    ) -> Result<ChangeResult, OrchestratorError> {
        let unsaved = self.view_sessions.unsaved.get(id).cloned();
        // Before the change, so that the state it gives is drawn as it is saved.
        self.view_sessions.forget(id, kind.into());
        let mut result = apply(self);
        let accepted = matches!(&result, Ok(result) if result.status == ChangeStatus::Accepted);
        if !accepted && let Some(unsaved) = unsaved {
            self.view_sessions.unsaved.insert(id.to_string(), unsaved);
            if let Ok(blocked) = &mut result {
                blocked.state = self.redraw()?;
            }
        }
        result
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
        self.later_drawing.show_view(id);
        self.redraw()
    }

    /// The Saved Views with something unsaved that the state of the commit `commit_id` does not
    /// have, under whatever ID, by ID (#579): a switch to a branch at that commit loses it, so the
    /// UI asks first. An error means there is no open project or its state could not be read.
    pub fn unsaved_lost_at_commit(
        &mut self,
        commit_id: &str,
    ) -> Result<Vec<String>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let mut unsaved: Vec<String> = self
            .view_sessions
            .unsaved
            .keys()
            .filter(|id| saved_view_of(snapshot, id).is_ok())
            .cloned()
            .collect();
        // Without any, the state of the commit is not even read.
        if unsaved.is_empty() {
            return Ok(unsaved);
        }
        let there = self.commit_snapshot(commit_id)?;
        let aliases = self.aliases_in_branch(&there);
        unsaved.retain(|id| saved_view_of(&there, &view_id_in(&there, &aliases, id)).is_err());
        unsaved.sort();
        Ok(unsaved)
    }

    /// Closes the Saved View `id`: its scene goes, and what is unsaved of it is forgotten, so
    /// that opened again it is as saved (#581). An ID that is not open, also one that is gone,
    /// is no error. An error means there is no open project.
    pub fn close_saved_view(&mut self, id: &str) -> Result<ProjectState, OrchestratorError> {
        self.view_sessions.unsaved.remove(id);
        self.view_sessions.open.retain(|open| open != id);
        if let Some(project) = &mut self.open_project {
            let scenes = &mut project.scenes;
            scenes.per_view.retain(|scene| scene.view_id != id);
            let pending = scenes.pending.take();
            scenes.pending = pending.and_then(|pending| pending.without_view(id));
        }
        self.redraw_ai_preview();
        self.project_state()
    }

    /// Shows the Saved View `id` with `settings` instead of the saved ones (#581), one after the
    /// other, all or, with one it cannot have, none; the saved value again takes the one set back. It holds for the
    /// session through every other change of the project, until [`Self::save_saved_view`],
    /// [`Self::reset_saved_view`] or [`Self::close_saved_view`], or until the project no longer
    /// has the Saved View; nothing is written, so there is neither a Working Change nor an Undo
    /// Step, and no component is built that no view showed. `id` may also be a floor plan View
    /// (#583), or a Storey that has none yet (#579), which takes every setting but the scale and
    /// the region, e.g. the Pen Set or the Umbau-Filter (#593), in place of the standards until
    /// the project is closed; those two are up to its tab. Own values (#594) are edited only
    /// where a Saved View has some. The answer has only what is drawn otherwise (#666). An error
    /// means there is no open project, `id` is none of them or a value is one it cannot have.
    pub fn change_saved_view(
        &mut self,
        id: &str,
        settings: &[SavedViewSetting],
    ) -> Result<DisplayChange, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let refused = |error| kernel_error(snapshot.root(), error);
        let saved = saved_settings(snapshot, id).map_err(refused)?;
        let of_saved_view_only = settings.iter().any(|setting| {
            matches!(
                setting,
                SavedViewSetting::Scale { .. } | SavedViewSetting::Region { .. }
            )
        });
        if of_saved_view_only {
            // Only a Saved View has a scale and a region.
            saved_view_of(snapshot, id).map_err(refused)?;
        }
        let shown = self.view_sessions.shown(id, saved.clone());
        let applied = AppliedSettings::of(settings, shown, |setting, shown| {
            setting.on(shown, snapshot)
        });
        if let Some(error) = applied.refused {
            return Err(refused(error));
        }
        for setting in applied.settings {
            self.view_sessions.set(id, &saved, setting);
        }
        self.redraw_display()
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
    /// nothing. The answer is as with [`Self::change_saved_view`]. An error means there is no open
    /// project.
    pub fn reset_saved_view(&mut self, id: &str) -> Result<DisplayChange, OrchestratorError> {
        match self.view_sessions.unsaved.remove(id) {
            Some(_) => self.redraw_display(),
            None => self.unchanged_display(),
        }
    }
}
