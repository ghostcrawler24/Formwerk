//! The Saved Views (#578): a View with a fixed scale, region and look, a Project Record
//! without host each (`record_folder.rs`), `saved-views/saved-view-001.json`:
//!
//! ```json
//! {"id":"saved-view-001","recordSchemaVersion":1,"type":"savedView",
//!  "name":"Umbau 1:50","viewRef":"view-001","scale":50,
//!  "region":{"center":[4.0,3.0],"width":12.0},
//!  "penSetRef":"pen-set-004","layerCombinationRef":"layer-combination-001",
//!  "renovationFilterRef":"renovation-filter-002",
//!  "modelViewOptionsRef":"model-view-options-001",
//!  "overrideRuleRefs":["override-rule-002","override-rule-001"],
//!  "display":{"style":"hiddenLine"}}
//! ```
//!
//! Instead of naming a combination it may have values of its own (#594), in the field without
//! `Ref`: `penSet`, `layerCombination`, `renovationFilter` and `modelViewOptions` each an object
//! with the fields of such an entry but its `id` and `name`, `overrideRules` a list of rules, each
//! without `id`. They count for this Saved View only. Having both the reference and the own values
//! of the same is a Validation Error, and so is what would be one in an entry
//! (`cad_validation.rs`); the merge takes the two as one value (`merge/three_way.rs`).
//!
//! A View may have any number of them. `name`, `viewRef` and `scale` are always there;
//! without `region` it shows the whole View, without a reference or `display.style` the
//! standard counts; without `overrideRuleRefs` no Override-Regel draws, and of two in it the later
//! one wins (`override_rules.rs`). A reference to a combination or a rule the project lacks is only
//! a warning, and it is drawn without it ([`SavedView::combination`]). The merge takes a Saved View
//! per field like a Note. What a user sets of it, one [`SavedViewSetting`] each, stays in the
//! session until „Saved View speichern“ writes it (#581). Renamed, duplicated and deleted it is by
//! its ID (#582). It goes with its View when the Storey is deleted (`floor_plan_view.rs`).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::cad_attribute_change::{
    add_cad_attributes, check_settings, new_cad_attribute_values, write_settings,
};
use crate::cad_attributes::CadAttributeKind;
use crate::cad_validation::validate_own_values;
use crate::id_counters::IdAssignment;
use crate::model_view_options::{model_view_option, model_view_options};
use crate::object_parameters::ParameterSetting;
use crate::override_rules::{OverrideRule, chosen_override_rules, override_rule_of};
use crate::record_folder::SAVED_VIEWS;
use crate::renovation_filters::{renovation_filter, renovation_filters};
use crate::representation::{CadAttribute, EntityKind, string_field};
use crate::validation::ValidationDiagnostic;
use crate::writing::format_project_record;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// `display.style` of a View without a Saved View, and of a Saved View without one.
pub(crate) const HIDDEN_LINE: &str = DisplayStyle::HiddenLine.value();
/// What the name of a copy has behind that of its original.
const COPY: &str = " Kopie";
/// The scale of a View without a Saved View, 1:100.
pub(crate) const STANDARD_SCALE: f64 = 100.0;

/// Where a Saved View has its choice of a kind of entry under `cad/`: either in `reference`, by
/// ID, or in `own`, with values of its own (#594).
#[derive(Debug, Clone, Copy)]
struct Choice {
    reference: &'static str,
    own: &'static str,
    kind: CadAttributeKind,
}

/// The fields that name one combination each. A kind here can be read, checked, set, saved
/// ([`SavedViewSetting::Combination`]) and given own values ([`SavedViewSetting::Own`]).
const COMBINATIONS: [Choice; 4] = [
    Choice {
        reference: "penSetRef",
        own: "penSet",
        kind: CadAttributeKind::PenSet,
    },
    Choice {
        reference: "layerCombinationRef",
        own: "layerCombination",
        kind: CadAttributeKind::LayerCombination,
    },
    Choice {
        reference: "renovationFilterRef",
        own: "renovationFilter",
        kind: CadAttributeKind::RenovationFilter,
    },
    Choice {
        reference: "modelViewOptionsRef",
        own: "modelViewOptions",
        kind: CadAttributeKind::ModelViewOptions,
    },
];
/// The Override-Regeln that draw, in their order: a list of IDs, or of own rules.
const OVERRIDE_RULES: Choice = Choice {
    reference: "overrideRuleRefs",
    own: "overrideRules",
    kind: CadAttributeKind::OverrideRule,
};
/// The fields of an entry that own values do not have; own rules keep their name.
const OF_ENTRY_ONLY: [&str; 2] = ["id", "branchId"];
const NAME: &str = "name";
/// The object with the [`STYLE`].
const DISPLAY: &str = "display";
/// The field of [`DISPLAY`] with the [`DisplayStyle`].
pub(crate) const STYLE: &str = "style";

/// The style a View is drawn in (#593).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayStyle {
    /// With its areas and hatches, the standard.
    #[default]
    HiddenLine,
    /// With its lines only.
    Wireframe,
}

impl DisplayStyle {
    /// Every style, the standard first.
    pub const ALL: [Self; 2] = [Self::HiddenLine, Self::Wireframe];

    /// The value of `display.style`, e.g. `wireframe`.
    pub const fn value(self) -> &'static str {
        match self {
            Self::HiddenLine => "hiddenLine",
            Self::Wireframe => "wireframe",
        }
    }

    /// The style `value` names; `None` for one that is none.
    pub(crate) fn of(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|style| style.value() == value)
    }
}

/// Input of „Saved View anlegen“ (#580): what a Saved View always has.
#[derive(Debug, Clone, PartialEq)]
pub struct NewSavedView {
    /// ID of the View it shows, e.g. `view-001`.
    pub view_id: String,
    /// Its name, e.g. „Umbau 1:50“.
    pub name: String,
    /// The denominator of its scale, 50 for 1:50; above 0.
    pub scale: f64,
    /// What else it is shown with, e.g. the region (#584) and the Pen Set (#583) of the plan
    /// shown; the standard counts for the others.
    pub settings: Vec<SavedViewSetting>,
}

/// What a Saved View shows its View with, as far as it can be set (#581): each field has its
/// [`SavedViewSetting`].
#[derive(Debug, Clone, PartialEq)]
pub struct SavedViewSettings {
    /// The denominator of the scale, 50 for 1:50.
    pub scale: f64,
    /// The part of the View shown when it is opened (#584); `None` for the whole View.
    pub region: Option<ViewRegion>,
    /// The combination of each kind it names, e.g. its Pen Set (#583), by its ID, whether the
    /// project has it or not; for a kind left out the standard counts.
    pub combinations: Vec<(CadAttributeKind, String)>,
    /// The Override-Regeln that draw (#593), by their IDs, each once and whether the project has
    /// it or not; where two say something different, the later one wins.
    pub override_rules: Vec<String>,
    /// The values of its own it has instead of a named entry (#594), by the kind: the object of
    /// a combination, the list of the Override-Regeln. A kind here is not in the two above.
    pub own: Vec<(CadAttributeKind, Value)>,
    /// The style it is drawn in (#593).
    pub style: DisplayStyle,
}

impl Default for SavedViewSettings {
    /// The standard, as a View without a Saved View has it.
    fn default() -> Self {
        Self {
            scale: STANDARD_SCALE,
            region: None,
            combinations: Vec::new(),
            override_rules: Vec::new(),
            own: Vec::new(),
            style: DisplayStyle::default(),
        }
    }
}

impl SavedViewSettings {
    /// The ID of the combination of `kind` named, e.g. of the Pen Set; `None` for the standard.
    pub fn combination(&self, kind: CadAttributeKind) -> Option<&str> {
        reference(&self.combinations, kind)
    }

    /// Its own values of `kind` (#594); `None` if it names an entry or has the standard.
    pub fn own_values(&self, kind: CadAttributeKind) -> Option<&Value> {
        self.own
            .iter()
            .find(|(own, _)| *own == kind)
            .map(|(_, values)| values)
    }

    /// The entries its own values of `kind` stand for: one of a combination, of the
    /// Override-Regeln each; `None` without own values.
    pub fn own_entries(&self, kind: CadAttributeKind) -> Option<Vec<&Value>> {
        self.own_values(kind).map(entries_of)
    }

    /// The values of the combination of `kind` it is shown with in `snapshot`: its own, those of
    /// the entry it names, or those of the standard, the first entry. `None` for no Layer
    /// Combination, whose standard is the Layers as the project has them, and without an entry.
    pub fn applied(&self, snapshot: &ProjectSnapshot, kind: CadAttributeKind) -> Option<Value> {
        if let Some(own) = self.own_values(kind) {
            return Some(own.clone());
        }
        let named = self.combination(kind);
        let json = |entry: &CadAttribute| entry.json().clone();
        match kind {
            CadAttributeKind::RenovationFilter => {
                renovation_filter(snapshot, named).as_ref().map(json)
            }
            CadAttributeKind::ModelViewOptions => {
                model_view_option(snapshot, named).as_ref().map(json)
            }
            CadAttributeKind::LayerCombination => snapshot.cad_attribute_of(kind, named?).map(json),
            _ => named
                .and_then(|id| snapshot.cad_attribute_of(kind, id))
                .or_else(|| {
                    snapshot
                        .cad_attributes()
                        .iter()
                        .find(|entry| entry.kind() == kind)
                })
                .map(json),
        }
    }

    /// The Override-Regeln that draw it in `snapshot`, its own or those it names, ready to draw
    /// with, in their order; without those that hit nothing.
    pub fn applied_rules(&self, snapshot: &ProjectSnapshot) -> Vec<OverrideRule> {
        let rules = self
            .own_entries(CadAttributeKind::OverrideRule)
            .unwrap_or_else(|| {
                chosen_override_rules(snapshot, &self.override_rules)
                    .into_iter()
                    .map(CadAttribute::json)
                    .collect()
            });
        rules
            .into_iter()
            .filter_map(|rule| override_rule_of(snapshot, rule))
            .collect()
    }

    /// „Eigene Einstellungen“ (#594): the setting that gives it own values of `kind`, those it is
    /// shown with in `snapshot`: of the entry it names or the standard, for the Layers those of
    /// the project, and of each Override-Regel that draws. An invalid change for a kind it has
    /// own values of already and for one it cannot have.
    pub fn made_own(
        &self,
        snapshot: &ProjectSnapshot,
        kind: CadAttributeKind,
    ) -> Result<SavedViewSetting, ProjectKernelError> {
        let choice = choice_of(kind)?;
        if self.own_values(kind).is_some() {
            return Err(ProjectKernelError::invalid_change(format!(
                "the Saved View has own values of the {} already",
                kind.label()
            )));
        }
        let values = if choice.kind == OVERRIDE_RULES.kind {
            chosen_override_rules(snapshot, &self.override_rules)
                .into_iter()
                .map(|rule| without(rule.json(), &OF_ENTRY_ONLY))
                .collect()
        } else {
            let entry = self.applied(snapshot, kind).unwrap_or_else(|| {
                let mut entry = json!({});
                write_settings(&mut entry, kind, &new_cad_attribute_values(snapshot, kind));
                entry
            });
            without(&without(&entry, &OF_ENTRY_ONLY), &[NAME])
        };
        Ok(SavedViewSetting::Own(kind, values))
    }

    /// The setting that edits its own values of `kind` (#594): `entries` are the settings of the
    /// one combination, which keeps every other value, or all settings of each Override-Regel in
    /// their order. An invalid change without own values of `kind`, for another number of
    /// combinations than one and for a setting that is no field of such an entry; a combination
    /// has no name.
    pub fn edited_own(
        &self,
        kind: CadAttributeKind,
        entries: &[Vec<ParameterSetting>],
    ) -> Result<SavedViewSetting, ProjectKernelError> {
        let own = self.own_values(kind).ok_or_else(|| no_own_values(kind))?;
        let is_combination = place_of_kind(kind).is_some();
        if is_combination && entries.len() != 1 {
            return Err(ProjectKernelError::invalid_change(format!(
                "a Saved View has one {}, not {}",
                kind.label(),
                entries.len()
            )));
        }
        let edited = entries
            .iter()
            .map(|settings| {
                check_settings(&kind.table().schema(), settings)?;
                if is_combination && settings.iter().any(|setting| setting.key == NAME) {
                    return Err(ProjectKernelError::invalid_change(format!(
                        "own values of the {} have no name",
                        kind.label()
                    )));
                }
                let mut entry = if is_combination {
                    own.clone()
                } else {
                    json!({})
                };
                write_settings(&mut entry, kind, settings);
                Ok(entry)
            })
            .collect::<Result<Vec<Value>, _>>()?;
        let values = if is_combination {
            edited.into_iter().next().unwrap_or_default()
        } else {
            Value::Array(edited)
        };
        Ok(SavedViewSetting::Own(kind, values))
    }

    /// Whether what `setting` sets still makes sense on these settings as the saved ones: own
    /// values only while they have some of the kind, which „Eigene Einstellungen“ gives them, so
    /// that Rückgängig of that takes back what was edited since.
    pub fn can_have(&self, setting: &SavedViewSetting) -> bool {
        match setting {
            SavedViewSetting::Own(kind, _) => self.own_values(*kind).is_some(),
            _ => true,
        }
    }

    /// These settings with `setting` in its place; own values take the place of the reference
    /// of their kind, and the other way round.
    pub fn with(&self, setting: &SavedViewSetting) -> Self {
        let mut settings = self.clone();
        match setting {
            SavedViewSetting::Combination(kind, _) | SavedViewSetting::Own(kind, _) => {
                settings.own.retain(|(own, _)| own != kind);
            }
            SavedViewSetting::OverrideRules(_) => {
                settings.own.retain(|(own, _)| *own != OVERRIDE_RULES.kind);
            }
            _ => {}
        }
        match setting {
            SavedViewSetting::Scale(scale) => settings.scale = *scale,
            SavedViewSetting::Region(region) => settings.region = *region,
            SavedViewSetting::Combination(kind, id) => {
                let named = settings
                    .combinations
                    .iter()
                    .position(|(named, _)| named == kind);
                match (named, id) {
                    (Some(index), Some(id)) => settings.combinations[index].1.clone_from(id),
                    (Some(index), None) => {
                        settings.combinations.remove(index);
                    }
                    (None, Some(id)) => {
                        settings.combinations.push((*kind, id.clone()));
                        settings
                            .combinations
                            .sort_by_key(|(kind, _)| place_of_kind(*kind));
                    }
                    (None, None) => {}
                }
            }
            SavedViewSetting::OverrideRules(ids) => settings.override_rules = each_once(ids),
            SavedViewSetting::Own(kind, values) => {
                settings.combinations.retain(|(named, _)| named != kind);
                if *kind == OVERRIDE_RULES.kind {
                    settings.override_rules.clear();
                }
                settings.own.push((*kind, values.clone()));
                settings.own.sort_by_key(|(kind, _)| place_of_choice(*kind));
            }
            SavedViewSetting::Style(style) => settings.style = *style,
        }
        settings
    }
}

/// One setting of a Saved View with a new value (#581). A further combination is only a row of
/// [`COMBINATIONS`]; any other setting is a field of [`SavedViewSettings`] and a variant here
/// with its value, its check and its field of the record. Choosing, „ungespeichert“, saving and
/// resetting come with it.
#[derive(Debug, Clone, PartialEq)]
pub enum SavedViewSetting {
    /// The denominator of the scale, 50 for 1:50; above 0.
    Scale(f64),
    /// The part of the View it shows (#584), with a width above 0; `None` for the whole View.
    Region(Option<ViewRegion>),
    /// The combination of a kind by its ID, e.g. the Pen Set (#583); `None` for the standard.
    Combination(CadAttributeKind, Option<String>),
    /// The Override-Regeln that draw, by their IDs in their order (#593); empty for none.
    OverrideRules(Vec<String>),
    /// Values of its own for a combination or the Override-Regeln (#594) instead of an entry, as
    /// they stand in its record; see [`SavedViewSettings::made_own`] and
    /// [`SavedViewSettings::edited_own`].
    Own(CadAttributeKind, Value),
    /// The style it is drawn in (#593).
    Style(DisplayStyle),
}

impl SavedViewSetting {
    /// Whether `other` sets the same as this one, with whatever value.
    pub fn sets_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Scale(_), Self::Scale(_))
            | (Self::Region(_), Self::Region(_))
            | (Self::OverrideRules(_), Self::OverrideRules(_))
            | (Self::Style(_), Self::Style(_)) => true,
            // Naming an entry and own values are two ways of the same.
            (
                Self::Combination(kind, _) | Self::Own(kind, _),
                Self::Combination(other, _) | Self::Own(other, _),
            ) => kind == other,
            (Self::OverrideRules(_), Self::Own(kind, _))
            | (Self::Own(kind, _), Self::OverrideRules(_)) => *kind == OVERRIDE_RULES.kind,
            _ => false,
        }
    }

    /// Whether a Saved View of `snapshot` can have this value; otherwise an invalid change with
    /// the reason.
    pub fn check(&self, snapshot: &ProjectSnapshot) -> Result<(), ProjectKernelError> {
        match self {
            Self::Scale(scale) if !(scale.is_finite() && *scale > 0.0) => {
                Err(ProjectKernelError::invalid_change(
                    "the scale of a Saved View must be a number above 0",
                ))
            }
            Self::Scale(_) => Ok(()),
            Self::Region(Some(region)) if !region.can_be_shown() => {
                Err(ProjectKernelError::invalid_change(
                    "the region of a Saved View must have a center and a width above 0",
                ))
            }
            Self::Region(_) => Ok(()),
            Self::Combination(kind, _) if place_of_kind(*kind).is_none() => Err(names_no(*kind)),
            Self::Combination(kind, Some(id)) => known(snapshot, *kind, id),
            Self::Combination(_, None) => Ok(()),
            Self::OverrideRules(ids) => ids
                .iter()
                .try_for_each(|id| known(snapshot, CadAttributeKind::OverrideRule, id)),
            Self::Own(kind, values) => {
                let choice = choice_of(*kind)?;
                if is_own_value(choice, values) {
                    Ok(())
                } else {
                    Err(ProjectKernelError::invalid_change(format!(
                        "own values of the {} must be {}",
                        kind.label(),
                        own_format(choice)
                    )))
                }
            }
            Self::Style(_) => Ok(()),
        }
    }

    /// This value as far as `snapshot` still has what it names: of the Override-Regeln those
    /// that are left, any other value only as a whole; `None` if it cannot have it any more.
    pub fn left_in(&self, snapshot: &ProjectSnapshot) -> Option<Self> {
        match self {
            Self::OverrideRules(ids) => Some(Self::OverrideRules(
                ids.iter()
                    .filter(|id| has_entry(snapshot, CadAttributeKind::OverrideRule, id))
                    .cloned()
                    .collect(),
            )),
            _ => self.check(snapshot).ok().map(|()| self.clone()),
        }
    }

    /// Writes the value into the `fields` of the record; of a reference and the own values of the
    /// same kind only the one set stays.
    fn write(&self, fields: &mut Map<String, Value>) {
        let (field, value) = match self {
            Self::Scale(scale) => ("scale", Some(scale_number(*scale))),
            Self::Region(region) => (
                "region",
                region.map(
                    |ViewRegion { center, width }| json!({ "center": center, "width": width }),
                ),
            ),
            Self::Combination(kind, id) => match choice_of(*kind) {
                Ok(choice) => {
                    fields.shift_remove(choice.own);
                    (choice.reference, id.clone().map(Value::from))
                }
                Err(_) => return,
            },
            Self::OverrideRules(ids) => {
                fields.shift_remove(OVERRIDE_RULES.own);
                (
                    OVERRIDE_RULES.reference,
                    (!ids.is_empty()).then(|| json!(each_once(ids))),
                )
            }
            Self::Own(kind, values) => match choice_of(*kind) {
                Ok(choice) => {
                    fields.shift_remove(choice.reference);
                    (choice.own, Some(values.clone()))
                }
                Err(_) => return,
            },
            Self::Style(style) => {
                let mut display = fields
                    .get(DISPLAY)
                    .and_then(Value::as_object)
                    .cloned()
                    .unwrap_or_default();
                display.insert(STYLE.to_string(), json!(style.value()));
                (DISPLAY, Some(Value::Object(display)))
            }
        };
        match value {
            Some(value) => fields.insert(field.to_string(), value),
            None => fields.shift_remove(field),
        };
    }
}

/// Nothing if `snapshot` has the entry `id` of `kind`; otherwise an invalid change.
fn known(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
    id: &str,
) -> Result<(), ProjectKernelError> {
    if has_entry(snapshot, kind, id) {
        return Ok(());
    }
    Err(ProjectKernelError::invalid_change(format!(
        "{id} is no {}",
        kind.label()
    )))
}

/// Whether `snapshot` has the entry `id` of `kind`, also a supplied Umbau-Filter or supplied
/// Modellansichtsoptionen of a project without their file.
fn has_entry(snapshot: &ProjectSnapshot, kind: CadAttributeKind, id: &str) -> bool {
    let has = |entries: Vec<CadAttribute>| entries.iter().any(|entry| entry.id() == id);
    match kind {
        CadAttributeKind::RenovationFilter => has(renovation_filters(snapshot)),
        CadAttributeKind::ModelViewOptions => has(model_view_options(snapshot)),
        _ => snapshot.cad_attribute_of(kind, id).is_some(),
    }
}

/// `ids` in their order, each only where it comes first.
fn each_once(ids: &[String]) -> Vec<String> {
    let mut once: Vec<String> = Vec::with_capacity(ids.len());
    for id in ids {
        if !once.contains(id) {
            once.push(id.clone());
        }
    }
    once
}

/// The place of `kind` in [`COMBINATIONS`], the order in which a Saved View has them; `None` for
/// a kind it has no combination of.
fn place_of_kind(kind: CadAttributeKind) -> Option<usize> {
    COMBINATIONS.iter().position(|choice| choice.kind == kind)
}

/// Everything a Saved View either names or has own values of: the combinations, then the
/// Override-Regeln.
fn choices() -> impl Iterator<Item = Choice> {
    COMBINATIONS.into_iter().chain([OVERRIDE_RULES])
}

/// The place of `kind` in [`choices`].
fn place_of_choice(kind: CadAttributeKind) -> Option<usize> {
    choices().position(|choice| choice.kind == kind)
}

/// Where a Saved View has its choice of `kind`; an invalid change for a kind it has none of.
fn choice_of(kind: CadAttributeKind) -> Result<Choice, ProjectKernelError> {
    choices()
        .find(|choice| choice.kind == kind)
        .ok_or_else(|| names_no(kind))
}

fn names_no(kind: CadAttributeKind) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("a Saved View names no {}", kind.label()))
}

fn no_own_values(kind: CadAttributeKind) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!(
        "the Saved View has no own values of the {}",
        kind.label()
    ))
}

/// The fields of the record of a Saved View of which it has only one: the reference and the own
/// values of the same kind.
pub(crate) fn exclusive_fields() -> impl Iterator<Item = [&'static str; 2]> {
    choices().map(|choice| [choice.reference, choice.own])
}

/// Whether `values` have the form of the own values of `choice`, see [`own_format`].
fn is_own_value(choice: Choice, values: &Value) -> bool {
    if choice.kind == OVERRIDE_RULES.kind {
        values
            .as_array()
            .is_some_and(|rules| rules.iter().all(Value::is_object))
    } else {
        values.is_object()
    }
}

/// The form of the own values of `choice` in the words of a message.
fn own_format(choice: Choice) -> &'static str {
    if choice.kind == OVERRIDE_RULES.kind {
        "a list of rules, each an object"
    } else {
        "an object"
    }
}

/// The entries the own values `values` stand for: the elements of a list, else the one object.
fn entries_of(values: &Value) -> Vec<&Value> {
    match values {
        Value::Array(entries) => entries.iter().collect(),
        entry => vec![entry],
    }
}

/// `entry` without the `fields`.
fn without(entry: &Value, fields: &[&str]) -> Value {
    let mut entry = entry.clone();
    if let Some(entry) = entry.as_object_mut() {
        entry.retain(|field, _| !fields.contains(&field.as_str()));
    }
    entry
}

/// The ID of the combination of `kind` among `combinations`.
fn reference(combinations: &[(CadAttributeKind, String)], kind: CadAttributeKind) -> Option<&str> {
    combinations
        .iter()
        .find(|(named, _)| *named == kind)
        .map(|(_, id)| id.as_str())
}

/// Input of „Saved View speichern“ (#581).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedViewEdit {
    /// ID of the Saved View, e.g. `saved-view-001`.
    pub id: String,
    /// What it gets; every other field of its record stays.
    pub settings: Vec<SavedViewSetting>,
}

/// Input of „Als Kombination speichern…“ (#594).
#[derive(Debug, Clone, PartialEq)]
pub struct SavedViewCombination {
    /// ID of the Saved View, e.g. `saved-view-001`.
    pub id: String,
    /// The kind of its own values, e.g. a Pen Set.
    pub kind: CadAttributeKind,
    /// The own values to save, as in [`SavedViewSetting::Own`].
    pub values: Value,
    /// The name of the new entry, of the Override-Regeln one of each in their order.
    pub names: Vec<String>,
}

/// A Saved View as the project has it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedView {
    id: String,
    record_path: PathBuf,
    name: String,
    view_reference: Option<String>,
    scale: f64,
    region: Option<ViewRegion>,
    combinations: Vec<(CadAttributeKind, String)>,
    override_rules: Vec<String>,
    own: Vec<(CadAttributeKind, Value)>,
    display_style: Option<String>,
}

/// The part of its View a Saved View shows (Ausschnitt), in metres of the project. Its height
/// follows from the window it is shown in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewRegion {
    /// The point in its middle, `[x, y]`.
    pub center: [f64; 2],
    /// Its width, above 0.
    pub width: f64,
}

impl ViewRegion {
    /// Whether it is a part of a plan: numbers, and a width above 0.
    fn can_be_shown(&self) -> bool {
        self.center.iter().all(|coordinate| coordinate.is_finite())
            && self.width.is_finite()
            && self.width > 0.0
    }
}

impl SavedView {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// Its name, e.g. „Umbau 1:50“; empty if the record has none.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// ID of the View it shows.
    pub fn view_reference(&self) -> Option<&str> {
        self.view_reference.as_deref()
    }

    /// The denominator of its scale, 50 for 1:50; 100 if the record has none that counts.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// What it shows its View with, as it is saved.
    pub fn settings(&self) -> SavedViewSettings {
        SavedViewSettings {
            scale: self.scale,
            region: self.region,
            combinations: self.combinations.clone(),
            override_rules: self.override_rules.clone(),
            own: self.own.clone(),
            style: self
                .display_style()
                .and_then(DisplayStyle::of)
                .unwrap_or_default(),
        }
    }

    /// The part of the View it shows; `None` for the whole View.
    pub fn region(&self) -> Option<ViewRegion> {
        self.region
    }

    /// The ID of the combination of `kind` it names, e.g. its Pen Set, whether the project
    /// has it or not.
    pub fn combination_reference(&self, kind: CadAttributeKind) -> Option<&str> {
        reference(&self.combinations, kind)
    }

    /// The combination of `kind` it is shown with; `None` for the standard, if it names none
    /// or one the files of `snapshot` lack.
    pub fn combination<'s>(
        &self,
        snapshot: &'s ProjectSnapshot,
        kind: CadAttributeKind,
    ) -> Option<&'s CadAttribute> {
        snapshot.cad_attribute_of(kind, self.combination_reference(kind)?)
    }

    /// `display.style`, e.g. `wireframe`; `None` for the standard.
    pub fn display_style(&self) -> Option<&str> {
        self.display_style.as_deref()
    }
}

/// The Saved Views of `records`, by path; a record without `id` is left out.
pub(crate) fn parse_saved_views(records: &[ProjectRecord]) -> Vec<SavedView> {
    SAVED_VIEWS
        .records(records)
        .filter_map(|(record, json)| {
            let own: Vec<(CadAttributeKind, Value)> = choices()
                .filter_map(|choice| {
                    let values = json.get(choice.own)?;
                    is_own_value(choice, values).then(|| (choice.kind, values.clone()))
                })
                .collect();
            // With both, a Validation Error, the own values count.
            let has_own = |kind| own.iter().any(|(own, _)| *own == kind);
            Some(SavedView {
                id: string_field(json, "id")?.to_string(),
                record_path: record.relative_path().to_path_buf(),
                name: string_field(json, "name").unwrap_or("").to_string(),
                view_reference: string_field(json, "viewRef").map(str::to_string),
                scale: json
                    .get("scale")
                    .and_then(positive)
                    .unwrap_or(STANDARD_SCALE),
                region: json.get("region").and_then(region),
                combinations: COMBINATIONS
                    .into_iter()
                    .filter(|choice| !has_own(choice.kind))
                    .filter_map(|choice| {
                        let id = string_field(json, choice.reference)?;
                        Some((choice.kind, id.to_string()))
                    })
                    .collect(),
                override_rules: json
                    .get(OVERRIDE_RULES.reference)
                    .filter(|_| !has_own(OVERRIDE_RULES.kind))
                    .and_then(ids)
                    .map(|ids| each_once(&ids))
                    .unwrap_or_default(),
                own,
                display_style: json
                    .get(DISPLAY)
                    .and_then(|display| string_field(display, STYLE))
                    .map(str::to_string),
            })
        })
        .collect()
}

/// „Saved View anlegen“ on a project state: the new ID and the new record. An error without a
/// name, for a View the project lacks and for a setting it cannot have, e.g. a scale of 0.
pub(crate) fn create_saved_view(
    snapshot: &ProjectSnapshot,
    saved_view: &NewSavedView,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    require_name(&saved_view.name)?;
    if !is_view(snapshot, &saved_view.view_id) {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} is no View",
            saved_view.view_id
        )));
    }
    let mut fields = Map::new();
    fields.insert("name".to_string(), json!(saved_view.name));
    fields.insert("viewRef".to_string(), json!(saved_view.view_id));
    let scale = SavedViewSetting::Scale(saved_view.scale);
    for setting in std::iter::once(&scale).chain(&saved_view.settings) {
        setting.check(snapshot)?;
        setting.write(&mut fields);
    }
    let (id, records) = SAVED_VIEWS.create(snapshot, Value::Object(fields));
    Ok((vec![id], records))
}

/// „Saved View speichern“: the record of the Saved View with the settings of `edit`, its other
/// fields as they are. An ID that is no Saved View, a value it cannot have and settings it has
/// already are an invalid change.
pub(crate) fn change_saved_view(
    snapshot: &ProjectSnapshot,
    edit: &SavedViewEdit,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let saved = saved_view_of(snapshot, &edit.id)?.settings();
    for setting in &edit.settings {
        setting.check(snapshot)?;
    }
    let settings = edit
        .settings
        .iter()
        .fold(saved.clone(), |settings, setting| settings.with(setting));
    if settings == saved {
        return Err(ProjectKernelError::invalid_change(format!(
            "nothing of {} is unsaved",
            edit.id
        )));
    }
    let (path, mut json) = SAVED_VIEWS
        .existing(snapshot, &edit.id)
        .ok_or_else(|| no_saved_view(&edit.id))?;
    let fields = json
        .as_object_mut()
        .ok_or_else(|| no_saved_view(&edit.id))?;
    for setting in &edit.settings {
        setting.write(fields);
    }
    Ok(vec![ChangedRecord::new(
        snapshot,
        path,
        Some(format_project_record(&json)),
    )])
}

/// „Als Kombination speichern…“ (#594): the IDs of the new entries, one of a combination, one per
/// Override-Regel, with the own values of the edit under its names, and the changed records: the
/// file of the kind and the Saved View, which names the new entries instead. An ID that is no
/// Saved View, one without own values of the kind, no rule to save, another number of names than
/// entries and a name of only spaces are an invalid change.
pub(crate) fn save_as_combination(
    snapshot: &ProjectSnapshot,
    combination: &SavedViewCombination,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let SavedViewCombination {
        id,
        kind,
        values,
        names,
    } = combination;
    let saved = saved_view_of(snapshot, id)?.settings();
    if saved.own_values(*kind).is_none() {
        return Err(no_own_values(*kind));
    }
    SavedViewSetting::Own(*kind, values.clone()).check(snapshot)?;
    let entries = entries_of(values);
    if entries.is_empty() || entries.len() != names.len() {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} names for {} new {}",
            names.len(),
            entries.len(),
            kind.label()
        )));
    }
    if names.iter().any(|name| name.trim().is_empty()) {
        return Err(ProjectKernelError::invalid_change(format!(
            "a new {} needs a name",
            kind.label()
        )));
    }
    let named = entries
        .into_iter()
        .zip(names)
        .map(|(entry, name)| {
            let mut fields = Map::new();
            fields.insert(NAME.to_string(), Value::from(name.as_str()));
            for (field, value) in entry.as_object().into_iter().flatten() {
                if field != NAME {
                    fields.insert(field.clone(), value.clone());
                }
            }
            fields
        })
        .collect();
    let (ids, mut records) = add_cad_attributes(snapshot, *kind, named)?;
    let setting = if *kind == OVERRIDE_RULES.kind {
        SavedViewSetting::OverrideRules(ids.clone())
    } else {
        SavedViewSetting::Combination(*kind, ids.first().cloned())
    };
    let (path, mut json) = SAVED_VIEWS
        .existing(snapshot, id)
        .ok_or_else(|| no_saved_view(id))?;
    setting.write(json.as_object_mut().ok_or_else(|| no_saved_view(id))?);
    records.push(ChangedRecord::new(
        snapshot,
        path,
        Some(format_project_record(&json)),
    ));
    Ok((ids, records))
}

/// „Saved View umbenennen“ (#582): the record of the Saved View `id` with `name`, its other fields
/// as they are. An ID that is no Saved View, a name of only spaces and the name it has already
/// are an invalid change.
pub(crate) fn rename_saved_view(
    snapshot: &ProjectSnapshot,
    id: &str,
    name: &str,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let saved_view = saved_view_of(snapshot, id)?;
    require_name(name)?;
    if saved_view.name() == name {
        return Err(ProjectKernelError::invalid_change(format!(
            "{id} has this name already"
        )));
    }
    let (path, mut json) = SAVED_VIEWS
        .existing(snapshot, id)
        .ok_or_else(|| no_saved_view(id))?;
    let fields = json.as_object_mut().ok_or_else(|| no_saved_view(id))?;
    fields.insert("name".to_string(), Value::from(name));
    Ok(vec![ChangedRecord::new(
        snapshot,
        path,
        Some(format_project_record(&json)),
    )])
}

/// „Saved View duplizieren“ (#582): the new ID and a new record with every field of the Saved
/// View `id` as it is saved, but its name (see [`copy_name`]) and the Branch ID it had before it
/// came to `main`. An ID that is no Saved View and one whose View is missing, which a copy would
/// miss too, are an invalid change.
pub(crate) fn duplicate_saved_view(
    snapshot: &ProjectSnapshot,
    id: &str,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    let saved_view = saved_view_of(snapshot, id)?;
    if !saved_view
        .view_reference()
        .is_some_and(|view| is_view(snapshot, view))
    {
        return Err(ProjectKernelError::invalid_change(format!(
            "the View of {id} is missing"
        )));
    }
    let (_, mut json) = SAVED_VIEWS
        .existing(snapshot, id)
        .ok_or_else(|| no_saved_view(id))?;
    let fields = json.as_object_mut().ok_or_else(|| no_saved_view(id))?;
    // What the new record gets of its own.
    fields.retain(|field, _| {
        !["id", "branchId", "recordSchemaVersion", "type"].contains(&field.as_str())
    });
    fields.insert(
        "name".to_string(),
        Value::from(copy_name(snapshot, saved_view)),
    );
    let (id, records) = SAVED_VIEWS.create(snapshot, json);
    Ok((vec![id], records))
}

/// „Saved View löschen“ (#582): removes the record of the Saved View `id`; its ID is not given
/// out again. An ID that is no Saved View is an invalid change.
pub(crate) fn delete_saved_view(
    snapshot: &ProjectSnapshot,
    id: &str,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let path = saved_view_of(snapshot, id)?.record_path();
    let mut ids = IdAssignment::new(snapshot);
    ids.retire(id);
    let mut records = vec![ChangedRecord::new(snapshot, path, None)];
    records.extend(ids.changed_record());
    Ok(records)
}

/// The name of a copy of `saved_view`: „Umbau Kopie“, or with the first number from 2 no Saved
/// View of the project has, „Umbau Kopie 2“; a copy of a copy counts on instead of „Umbau Kopie
/// Kopie“. Without a name its ID stands for it.
fn copy_name(snapshot: &ProjectSnapshot, saved_view: &SavedView) -> String {
    let name = match saved_view.name().trim() {
        "" => saved_view.id(),
        name => name,
    };
    let original = match name.rsplit_once(COPY) {
        Some((original, number))
            if !original.is_empty()
                && (number.is_empty()
                    || number.strip_prefix(' ').is_some_and(|digits| {
                        !digits.is_empty() && digits.bytes().all(|digit| digit.is_ascii_digit())
                    })) =>
        {
            original
        }
        _ => name,
    };
    let first = format!("{original}{COPY}");
    let is_free = |name: &String| {
        !snapshot
            .saved_views()
            .iter()
            .any(|other| other.name() == name)
    };
    std::iter::once(first.clone())
        .chain((2..).map(|number: u32| format!("{first} {number}")))
        .find(is_free)
        .unwrap_or(first)
}

/// The Saved View `id` of `snapshot`; an ID that is none is an invalid change.
pub fn saved_view_of<'s>(
    snapshot: &'s ProjectSnapshot,
    id: &str,
) -> Result<&'s SavedView, ProjectKernelError> {
    snapshot
        .saved_views()
        .iter()
        .find(|saved_view| saved_view.id() == id)
        .ok_or_else(|| no_saved_view(id))
}

fn require_name(name: &str) -> Result<(), ProjectKernelError> {
    if name.trim().is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "a Saved View needs a name",
        ));
    }
    Ok(())
}

fn no_saved_view(id: &str) -> ProjectKernelError {
    ProjectKernelError::invalid_change(format!("{id} is no Saved View"))
}

/// `scale` as the record writes it: a whole number without a decimal point, `50` for 1:50.
fn scale_number(scale: f64) -> Value {
    if scale.fract() == 0.0 && scale <= f64::from(u32::MAX) {
        json!(scale as u32)
    } else {
        json!(scale)
    }
}

/// Whether the project has the View `id`.
fn is_view(snapshot: &ProjectSnapshot, id: &str) -> bool {
    snapshot
        .index()
        .entity(id)
        .is_some_and(|entry| entry.kind() == EntityKind::View)
}

/// `value` as a number above 0.
fn positive(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| *number > 0.0)
}

/// `value` as a region `{center: [x, y], width}` with a width above 0.
fn region(value: &Value) -> Option<ViewRegion> {
    let [x, y] = value.get("center")?.as_array()?.as_slice() else {
        return None;
    };
    Some(ViewRegion {
        center: [x.as_f64()?, y.as_f64()?],
        width: positive(value.get("width")?)?,
    })
}

/// `value` as a list of IDs.
fn ids(value: &Value) -> Option<Vec<String>> {
    value
        .as_array()?
        .iter()
        .map(|id| id.as_str().map(str::to_string))
        .collect()
}

/// The checks of the Saved Views beyond those of every record without host: a name, a View of
/// the project and a scale above 0; a region, combinations, Override-Regeln and a style that can
/// be read. A combination or a rule the project lacks is a warning.
pub(crate) fn validate_saved_views(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for (record, json) in SAVED_VIEWS.validate(snapshot, diagnostics) {
        let path = || Some(record.relative_path().to_path_buf());
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let mut error = |message: &str| {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!("Saved View {id} {message}"),
            ));
        };
        if string_field(json, "name").is_none_or(|name| name.trim().is_empty()) {
            error("must have a name");
        }
        if json.get("scale").and_then(positive).is_none() {
            error("scale must be a number above 0, e.g. 50 for 1:50");
        }
        if json
            .get("region")
            .is_some_and(|value| region(value).is_none())
        {
            error("region must have a center [x, y] and a width above 0");
        }
        if let Some(display) = json.get(DISPLAY) {
            let known = display
                .get(STYLE)
                .is_none_or(|style| style.as_str().and_then(DisplayStyle::of).is_some());
            if !display.is_object() || !known {
                error(&format!(
                    "display.style must be {}",
                    DisplayStyle::ALL.map(DisplayStyle::value).join(" or ")
                ));
            }
        }

        let view = string_field(json, "viewRef");
        let has_view = view.is_some_and(|view| is_view(snapshot, view));
        if !has_view {
            let message = match view {
                Some(view) => format!("Saved View {id} references missing View {view}"),
                None => format!("Saved View {id} must name its View in viewRef"),
            };
            diagnostics.push(ValidationDiagnostic::error(path(), message).with_code("viewMissing"));
        }

        for choice in choices() {
            let Choice {
                reference,
                own,
                kind,
            } = choice;
            let Some(values) = json.get(own) else {
                continue;
            };
            let mut error = |message: String| {
                diagnostics.push(ValidationDiagnostic::error(
                    path(),
                    format!("Saved View {id} {message}"),
                ));
            };
            if json.get(reference).is_some() {
                error(format!("must have either {reference} or {own}, not both"));
            }
            if !is_own_value(choice, values) {
                error(format!("{own} must be {}", own_format(choice)));
                continue;
            }
            let entries = entries_of(values);
            validate_own_values(snapshot, record, id, kind, own, &entries, diagnostics);
        }

        for Choice {
            reference: field,
            kind,
            ..
        } in COMBINATIONS
        {
            let Some(value) = json.get(field) else {
                continue;
            };
            let Some(target) = value.as_str() else {
                diagnostics.push(ValidationDiagnostic::error(
                    path(),
                    format!(
                        "Saved View {id} {field} must be the ID of a {}",
                        kind.label()
                    ),
                ));
                continue;
            };
            if !has_entry(snapshot, kind, target) {
                diagnostics.push(
                    ValidationDiagnostic::warning(
                        path(),
                        format!(
                            "Saved View {id} references missing {} {target}; the standard counts",
                            kind.label()
                        ),
                    )
                    .with_code("combinationMissing"),
                );
            }
        }

        let Choice {
            reference: field,
            kind,
            ..
        } = OVERRIDE_RULES;
        let Some(value) = json.get(field) else {
            continue;
        };
        let Some(rules) = ids(value) else {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!(
                    "Saved View {id} {field} must be a list of the IDs of {}",
                    kind.label()
                ),
            ));
            continue;
        };
        for rule in each_once(&rules) {
            if !has_entry(snapshot, kind, &rule) {
                diagnostics.push(
                    ValidationDiagnostic::warning(
                        path(),
                        format!(
                            "Saved View {id} references missing {} {rule}; it is drawn without it",
                            kind.label()
                        ),
                    )
                    .with_code("combinationMissing"),
                );
            }
        }
    }
}
