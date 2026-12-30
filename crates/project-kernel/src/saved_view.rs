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

use crate::cad_attributes::CadAttributeKind;
use crate::id_counters::IdAssignment;
use crate::model_view_options::model_view_options;
use crate::record_folder::SAVED_VIEWS;
use crate::renovation_filters::renovation_filters;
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

/// The fields that name one combination each, with the kind of entry under `cad/`. A kind here
/// can be read, checked, set and saved ([`SavedViewSetting::Combination`]).
const COMBINATIONS: [(&str, CadAttributeKind); 4] = [
    ("penSetRef", CadAttributeKind::PenSet),
    ("layerCombinationRef", CadAttributeKind::LayerCombination),
    ("renovationFilterRef", CadAttributeKind::RenovationFilter),
    ("modelViewOptionsRef", CadAttributeKind::ModelViewOptions),
];
/// The field with the IDs of the Override-Regeln that draw, in their order.
const OVERRIDE_RULES: &str = "overrideRuleRefs";
/// The object with the [`STYLE`].
const DISPLAY: &str = "display";
/// The field of [`DISPLAY`] with the [`DisplayStyle`].
const STYLE: &str = "style";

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
    fn of(value: &str) -> Option<Self> {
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
            style: DisplayStyle::default(),
        }
    }
}

impl SavedViewSettings {
    /// The ID of the combination of `kind` named, e.g. of the Pen Set; `None` for the standard.
    pub fn combination(&self, kind: CadAttributeKind) -> Option<&str> {
        reference(&self.combinations, kind)
    }

    /// These settings with `setting` in its place.
    pub fn with(&self, setting: &SavedViewSetting) -> Self {
        let mut settings = self.clone();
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
            (Self::Combination(kind, _), Self::Combination(other, _)) => kind == other,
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
            Self::Combination(kind, _) if combination_field(*kind).is_none() => {
                Err(ProjectKernelError::invalid_change(format!(
                    "a Saved View names no {}",
                    kind.label()
                )))
            }
            Self::Combination(kind, Some(id)) => known(snapshot, *kind, id),
            Self::Combination(_, None) => Ok(()),
            Self::OverrideRules(ids) => ids
                .iter()
                .try_for_each(|id| known(snapshot, CadAttributeKind::OverrideRule, id)),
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

    /// Writes the value into the `fields` of the record.
    fn write(&self, fields: &mut Map<String, Value>) {
        let (field, value) = match self {
            Self::Scale(scale) => ("scale", Some(scale_number(*scale))),
            Self::Region(region) => (
                "region",
                region.map(
                    |ViewRegion { center, width }| json!({ "center": center, "width": width }),
                ),
            ),
            Self::Combination(kind, id) => match combination_field(*kind) {
                Some(field) => (field, id.clone().map(Value::from)),
                None => return,
            },
            Self::OverrideRules(ids) => (
                OVERRIDE_RULES,
                (!ids.is_empty()).then(|| json!(each_once(ids))),
            ),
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
            None => fields.remove(field),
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

/// The place of `kind` in [`COMBINATIONS`], the order in which a Saved View has them.
fn place_of_kind(kind: CadAttributeKind) -> Option<usize> {
    COMBINATIONS.iter().position(|(_, named)| *named == kind)
}

/// The field of the record that names the combination of `kind`; `None` for a kind that is none.
fn combination_field(kind: CadAttributeKind) -> Option<&'static str> {
    place_of_kind(kind).map(|place| COMBINATIONS[place].0)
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
                    .filter_map(|(field, kind)| {
                        Some((kind, string_field(json, field)?.to_string()))
                    })
                    .collect(),
                override_rules: json
                    .get(OVERRIDE_RULES)
                    .and_then(ids)
                    .map(|ids| each_once(&ids))
                    .unwrap_or_default(),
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

        for (field, kind) in COMBINATIONS {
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

        let Some(value) = json.get(OVERRIDE_RULES) else {
            continue;
        };
        let kind = CadAttributeKind::OverrideRule;
        let Some(rules) = ids(value) else {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!(
                    "Saved View {id} {OVERRIDE_RULES} must be a list of the IDs of {}",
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
