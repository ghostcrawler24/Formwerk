//! The migration of the projects from before the Views (#579): every Storey gets its floor plan
//! View (#577), a View in the old format becomes one, how it was shown (`display`) goes into a
//! Saved View (#578), and the supplied Umbau-Filters (#586, #587) and Modellansichtsoptionen
//! (#588) go into their files. The Application Orchestrator decides which branches it migrates
//! and commits the records.
//!
//! The IDs are made over the states of all branches together ([`ViewIds`]), so that one Storey
//! has the same View in each: `main` gives out the numbers in the order of its Storeys, so two
//! computers come to the same ones; only a Storey `main` does not have gets a View with a Branch
//! ID, whose random part follows from the ID of the Storey. A Storey `storey~DV-7f3k9q` has the
//! View `view~DV-7f3k9q`.
//!
//! Nothing gets lost: a View in the old format keeps its name, its Annotation Objects and its
//! View Overrides; one that is no Storey's floor plan (a second one, or without a Storey the
//! project has) stays in the old format but for its `display`. Umbau-Filters the user changed or
//! deleted stay so. Two values from before are none any more: a `style` no View is drawn in, whose
//! View has the standard then, and `lineWeight` of a View Override, which drew nothing and becomes
//! the pen of that weight (#591), if the project has one.
//!
//! A merge reads states from before in the same way (`merge/views.rs`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::appearance::PEN;
use crate::cad_attributes::{CadAttributeKind, cad_file_text, cad_record_text};
use crate::floor_plan_view::{
    FLOOR_PLAN, OLD_PLAN, VIEW_PREFIX, floor_plan_view_record, view_record_path,
};
use crate::id_counters::{IdAssignment, numbered_id};
use crate::id_rewrite::{OldId, main_ids_by_branch_id, rename_ids};
use crate::id_scheme::{
    BRANCH_ID_ALPHABET, BRANCH_ID_RANDOM_LENGTH, IdForm, has_id_prefix, marks_branch_id,
};
use crate::merge::records_between;
use crate::plan_attributes::derive_pens;
use crate::record_folder::SAVED_VIEWS;
use crate::renovation_filters::{self, supplied_renovation_filter_entries};
use crate::representation::{View, string_field};
use crate::saved_view::{DisplayStyle, STANDARD_SCALE, STYLE};
use crate::validation::RECORD_SCHEMA_VERSION;
use crate::writing::{format_project_record, write_changed_records};
use crate::{ChangedRecord, ProjectKernelError, ProjectSnapshot, ViewOverride, model_view_options};

/// Whether `snapshot` is from before the Views: a Storey has no floor plan View, a View says
/// itself how it is shown, a View Override has a `lineWeight`, or the supplied Umbau-Filters or
/// Modellansichtsoptionen are missing from their files.
pub fn needs_view_migration(snapshot: &ProjectSnapshot) -> bool {
    snapshot
        .storeys()
        .iter()
        .any(|storey| snapshot.floor_plan_view(storey.id()).is_none())
        || snapshot
            .views()
            .iter()
            .any(|view| display(snapshot, view).is_some())
        || snapshot
            .view_overrides()
            .iter()
            .any(|view_override| line_weight(snapshot, view_override).is_some())
        || lacks_file(snapshot, CadAttributeKind::ModelViewOptions)
        || lacks_file(snapshot, CadAttributeKind::RenovationFilter)
        || incomplete_filters(snapshot).is_some()
}

/// The IDs the migration gives out, the same in every branch.
#[derive(Debug, Clone, Default)]
pub struct ViewIds {
    /// The floor plan View of each Storey, by the ID of the Storey, also by the Branch ID it had.
    pub(crate) views: BTreeMap<String, String>,
    /// The Saved View each View gets for its `display`, by the ID of the View.
    saved_views: BTreeMap<String, String>,
    /// The supplied Umbau-Filters in their order; empty if they stay out of the files.
    filters: Vec<String>,
    /// Whether the supplied Modellansichtsoptionen go into a missing file.
    options: bool,
    /// The highest number given out, by prefix.
    highest: BTreeMap<String, u64>,
}

impl ViewIds {
    /// The IDs for the states `main` (the last commit of `main`, then the one of its Upstream) and
    /// `branches`, each with the Branch Code of its branch, in the order in which they give out
    /// an ID several of them need. What a state has already counts first.
    pub fn of(main: &[&ProjectSnapshot], branches: &[(&str, &ProjectSnapshot)]) -> Self {
        let mut ids = Self {
            options: true,
            ..Self::default()
        };
        for state in main {
            ids.count(state);
        }
        for state in main {
            ids.keep_views(state);
        }
        if let Some(main) = main.first() {
            for (storey_id, own) in storeys_without_view(main) {
                let own = own.filter(|id| is_main_form(id) && !ids.gives_view(id));
                if ids.views.contains_key(storey_id) {
                    continue;
                }
                let id = own.map_or_else(|| ids.next(VIEW_PREFIX, main), str::to_string);
                ids.views.insert(storey_id.to_string(), id);
            }
        }
        ids.know_branch_ids(main);

        for (_, state) in branches {
            ids.keep_views(state);
        }
        for (code, state) in branches {
            for (storey_id, _) in storeys_without_view(state) {
                if !ids.views.contains_key(storey_id) {
                    let id = match IdForm::of(storey_id) {
                        Some(IdForm::Branch { code, random, .. }) => {
                            format!("{VIEW_PREFIX}~{code}-{random}")
                        }
                        _ => branch_id(VIEW_PREFIX, code, storey_id, |id| ids.gives_view(id)),
                    };
                    ids.views.insert(storey_id.to_string(), id);
                }
            }
        }

        let states = main.iter().chain(branches.iter().map(|(_, state)| state));
        for state in states {
            ids.keep_saved_views(state);
        }
        if let Some(main) = main.first() {
            for view_id in shown_views(main, &ids, None) {
                if ids.saved_views.contains_key(&view_id) {
                    continue;
                }
                let id = derived_saved_view(&view_id)
                    .filter(|id| !is_taken(main, id) && !ids.gives_saved_view(id))
                    .unwrap_or_else(|| ids.next(SAVED_VIEWS.prefix, main));
                if let Some((prefix, number)) = numbered_id(&id) {
                    let highest = ids.highest.entry(prefix.to_string()).or_insert(0);
                    *highest = (*highest).max(number);
                }
                ids.saved_views.insert(view_id, id);
            }
        }
        for (code, state) in branches {
            for view_id in shown_views(state, &ids, Some(code)) {
                if ids.saved_views.contains_key(&view_id) {
                    continue;
                }
                let id = match IdForm::of(&view_id) {
                    Some(IdForm::Branch { .. }) => derived_saved_view(&view_id),
                    _ => None,
                }
                .unwrap_or_else(|| {
                    branch_id(SAVED_VIEWS.prefix, code, &view_id, |id| {
                        ids.gives_saved_view(id)
                    })
                });
                ids.saved_views.insert(view_id, id);
            }
        }
        ids.name_filters(main);
        ids
    }

    /// The IDs for a merge of two sides, the first of which counts where both have one, and their
    /// common state `base`: only those one of the sides has already. What both lack still, the
    /// migration of the merged branch adds afterwards.
    pub(crate) fn of_merge(sides: [&ProjectSnapshot; 2], base: &ProjectSnapshot) -> Self {
        let has_file = |kind| sides.iter().any(|side| !lacks_file(side, kind));
        let mut ids = Self {
            options: has_file(CadAttributeKind::ModelViewOptions),
            ..Self::default()
        };
        for state in sides.into_iter().chain([base]) {
            ids.count(state);
        }
        for side in sides {
            ids.keep_views(side);
        }
        ids.know_branch_ids(&sides);
        for side in sides {
            ids.keep_saved_views(side);
        }
        if has_file(CadAttributeKind::RenovationFilter) {
            ids.name_filters(&sides);
        }
        ids
    }

    /// Counts the numbers `state` gave out.
    fn count(&mut self, state: &ProjectSnapshot) {
        for prefix in [
            VIEW_PREFIX,
            SAVED_VIEWS.prefix,
            CadAttributeKind::RenovationFilter.id_prefix(),
        ] {
            let number = highest_number(state, prefix);
            let highest = self.highest.entry(prefix.to_string()).or_insert(0);
            *highest = (*highest).max(number);
        }
    }

    /// The next Main ID with `prefix` that `main` has no file of, also none that cannot be read.
    fn next(&mut self, prefix: &str, main: &ProjectSnapshot) -> String {
        let highest = self.highest.entry(prefix.to_string()).or_insert(0);
        loop {
            *highest += 1;
            let id = format!("{prefix}-{highest:03}");
            if !is_taken(main, &id) {
                return id;
            }
        }
    }

    /// The floor plan Views `state` has; a View belongs to one Storey only.
    fn keep_views(&mut self, state: &ProjectSnapshot) {
        for storey in state.storeys() {
            if let Some(view) = state.floor_plan_view(storey.id())
                && !self.views.contains_key(storey.id())
                && !self.gives_view(view.id())
            {
                self.views
                    .insert(storey.id().to_string(), view.id().to_string());
            }
        }
    }

    /// The Views of the Storeys that arrived in `main`, also under the Branch IDs they still have
    /// in their branch.
    fn know_branch_ids(&mut self, states: &[&ProjectSnapshot]) {
        for (branch_id, id) in states.iter().copied().flat_map(main_ids_by_branch_id) {
            if let Some(view_id) = self.views.get(&id).cloned() {
                self.views.entry(branch_id).or_insert(view_id);
            }
        }
    }

    /// The Saved Views an earlier migration made in `state`.
    fn keep_saved_views(&mut self, state: &ProjectSnapshot) {
        for saved_view in state.saved_views() {
            let Some(view_id) = saved_view.view_reference() else {
                continue;
            };
            let id = saved_view.id();
            let migrated = derived_saved_view(view_id).as_deref() == Some(id)
                || matches!(IdForm::of(id), Some(IdForm::Branch { code, .. })
                    if branch_id(SAVED_VIEWS.prefix, code, view_id, |_| false) == id);
            if migrated {
                self.saved_views
                    .entry(view_id.to_string())
                    .or_insert_with(|| id.to_string());
            }
        }
    }

    /// The IDs of the supplied Umbau-Filters: the first three have those a project without the
    /// file showed them with; the others those `states` has them with, else the next numbers.
    fn name_filters(&mut self, states: &[&ProjectSnapshot]) {
        let kind = CadAttributeKind::RenovationFilter;
        let complete = states
            .iter()
            .any(|state| !lacks_file(state, kind) && incomplete_filters(state).is_none());
        let shown = renovation_filters::WITHOUT_FILE as u64;
        let highest = self
            .highest
            .entry(kind.id_prefix().to_string())
            .or_insert(0);
        *highest = (*highest).max(shown);
        let supplied = supplied_renovation_filter_entries(&[], String::new);
        self.filters = (1..)
            .zip(&supplied)
            .map(|(number, filter)| {
                let standard = format!("{}-{number:03}", kind.id_prefix());
                if number <= shown {
                    return standard;
                }
                let listed = states
                    .iter()
                    .flat_map(|state| entries(state, kind).unwrap_or_default())
                    .find(|entry| entry.get("name") == filter.get("name"))
                    .and_then(|entry| string_field(entry, "id"));
                match listed {
                    Some(id) => id.to_string(),
                    // Renamed or deleted since; the branch gets it as `main` had it.
                    None if complete => standard,
                    None => {
                        let highest = self.highest.entry(kind.id_prefix().to_string());
                        let next = highest
                            .and_modify(|highest| *highest += 1)
                            .or_insert(number);
                        format!("{}-{next:03}", kind.id_prefix())
                    }
                }
            })
            .collect();
    }

    fn gives_view(&self, id: &str) -> bool {
        self.views.values().any(|given| given == id)
    }

    fn gives_saved_view(&self, id: &str) -> bool {
        self.saved_views.values().any(|given| given == id)
    }
}

/// The records that migrate `snapshot` with the IDs `ids`, on the branch with the Branch Code
/// `code` (`None` on `main`): its Views and Saved Views, the two files under `cad/` and the
/// counters up to every Main ID it uses. Returns old ID → new ID of the Views that got another
/// one, for the commit message, and the records; none if `snapshot` has it all.
pub fn migrate_views(
    snapshot: &ProjectSnapshot,
    ids: &ViewIds,
    code: Option<&str>,
) -> (BTreeMap<String, String>, Vec<ChangedRecord>) {
    let plan = ViewPlan::of(snapshot, ids, code);
    let renamed = rename_ids(snapshot, &plan.renamed, OldId::Forget);
    let state = snapshot.after_changes(&renamed);
    let mut counters = IdAssignment::new(snapshot);
    let mut changes = Vec::new();

    let mut given = BTreeSet::new();
    for view in state.views() {
        let Some(json) = state
            .record(view.record_path())
            .and_then(|record| record.json()?.as_object())
        else {
            continue;
        };
        let storey_id = plan
            .converted
            .get(view.id())
            .filter(|_| is_at_its_path(view));
        let shown = display(&state, view).and_then(|display| {
            let wanted = ids.saved_views.get(view.id())?;
            let free = |id: &str| !is_taken(&state, id) && !given.contains(id);
            let id = if free(wanted) {
                wanted.clone()
            } else {
                free_id(&state, ids, SAVED_VIEWS.prefix, code, view.id(), &given)
            };
            Some((id, display))
        });
        if storey_id.is_none() && shown.is_none() {
            continue;
        }
        let storey_name = storey_id
            .and_then(|id| state.first_storey(id))
            .map(|storey| storey.name());
        let after = new_format(json, storey_id, storey_name, shown.is_some());
        changes.push(ChangedRecord::new(
            &state,
            view.record_path(),
            Some(format_project_record(&after)),
        ));
        if storey_id.is_some() {
            counters.retire(view.id());
        }
        if let Some((id, display)) = shown {
            let display = with_known_style(display);
            // An empty `display` showed the View like any other.
            if !display.is_empty() {
                let name = string_field(&after, "name").unwrap_or(view.id());
                changes.push(saved_view_record(&state, &id, name, view.id(), &display));
                counters.retire(&id);
            }
            given.insert(id);
        }
    }
    for (storey_id, id) in &plan.created {
        let name = state
            .first_storey(storey_id)
            .map_or(storey_id.as_str(), |storey| storey.name());
        changes.push(floor_plan_view_record(&state, id, storey_id, name));
        counters.retire(id);
    }
    changes.extend(overrides_with_pens(&state));
    changes.extend(supplied_entries(&state, ids, &mut counters));
    changes.extend(counters.changed_record());

    let after = state.with_changes(&changes);
    let records = records_between(snapshot, &after, &[&renamed, &changes]);
    (plan.renamed, records)
}

/// Migrates the project folder of `snapshot`, a project without a commit, in place, and gives the
/// state it has then; `None` if it has it all, and nothing is written.
pub fn migrate_views_in_folder(
    snapshot: &ProjectSnapshot,
) -> Result<Option<ProjectSnapshot>, ProjectKernelError> {
    if !needs_view_migration(snapshot) {
        return Ok(None);
    }
    let (_, records) = migrate_views(snapshot, &ViewIds::of(&[snapshot], &[]), None);
    if records.is_empty() {
        return Ok(None);
    }
    write_changed_records(snapshot.root(), &records)?;
    Ok(Some(snapshot.with_changes(&records)))
}

/// `before`, an earlier state compared with `after`, as the migration of `after` would have left
/// it, so that what every project got with it is no difference. `None` if there is nothing to
/// translate: `before` has it all, or `after` is from before itself.
pub fn with_views_as_in(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
) -> Option<ProjectSnapshot> {
    if !needs_view_migration(before) || needs_view_migration(after) {
        return None;
    }
    let ids = ViewIds::of_merge([after, after], before);
    let (_, records) = migrate_views(before, &ids, None);
    (!records.is_empty()).then(|| before.with_changes(&records))
}

/// What the migration does with the Views of one state.
#[derive(Default)]
struct ViewPlan {
    /// The Views in the old format that get another ID.
    renamed: BTreeMap<String, String>,
    /// Those that become the floor plan View of a Storey, by their new ID.
    converted: BTreeMap<String, String>,
    /// The Storeys that get a new View, with its ID.
    created: Vec<(String, String)>,
}

impl ViewPlan {
    /// The plan for `snapshot`; a Storey `ids` has no View for stays without.
    fn of(snapshot: &ProjectSnapshot, ids: &ViewIds, code: Option<&str>) -> Self {
        let mut plan = Self::default();
        let old: BTreeSet<&str> = old_views(snapshot).map(|view| view.id()).collect();
        let mut converting = BTreeSet::new();
        let mut given = BTreeSet::new();
        for (storey_id, own) in storeys_without_view(snapshot) {
            let Some(wanted) = ids.views.get(storey_id) else {
                continue;
            };
            let is_free = !given.contains(wanted)
                && (old.contains(wanted.as_str()) || !is_taken(snapshot, wanted));
            let id = if is_free {
                wanted.clone()
            } else {
                free_id(snapshot, ids, VIEW_PREFIX, code, storey_id, &given)
            };
            given.insert(id.clone());
            match own {
                Some(own) => {
                    converting.insert(own);
                    plan.converted.insert(id.clone(), storey_id.to_string());
                    if own != id {
                        plan.renamed.insert(own.to_string(), id);
                    }
                }
                None => plan.created.push((storey_id.to_string(), id)),
            }
        }
        // One that stays in the old format makes room.
        for id in old {
            if !converting.contains(id) && given.contains(id) {
                let free = free_id(snapshot, ids, VIEW_PREFIX, code, id, &given);
                given.insert(free.clone());
                plan.renamed.insert(id.to_string(), free);
            }
        }
        plan
    }
}

/// The Views of `snapshot` in the old format that can become a floor plan View.
fn old_views(snapshot: &ProjectSnapshot) -> impl Iterator<Item = &View> {
    snapshot
        .views()
        .iter()
        .filter(|view| view.view_type() == OLD_PLAN && is_at_its_path(view))
}

fn is_at_its_path(view: &View) -> bool {
    view.record_path() == view_record_path(view.id())
}

/// Each Storey of `snapshot` without a floor plan View, in their order, with the ID of the first
/// View in the old format that names it and no Storey before it took.
fn storeys_without_view(snapshot: &ProjectSnapshot) -> Vec<(&str, Option<&str>)> {
    let mut seen = BTreeSet::new();
    let mut taken = BTreeSet::new();
    let mut storeys = Vec::new();
    for storey in snapshot.storeys() {
        if snapshot.floor_plan_view(storey.id()).is_some() || !seen.insert(storey.id()) {
            continue;
        }
        let own = old_views(snapshot)
            .filter(|view| !taken.contains(view.id()))
            .find(|view| names_storey(snapshot, view, storey.id()))
            .map(|view| view.id());
        taken.extend(own);
        storeys.push((storey.id(), own));
    }
    storeys
}

fn names_storey(snapshot: &ProjectSnapshot, view: &View, storey_id: &str) -> bool {
    snapshot
        .record(view.record_path())
        .and_then(|record| {
            record
                .json()?
                .get(DEPENDENCIES)?
                .get(STOREY_REFS)?
                .as_array()
        })
        .is_some_and(|ids| ids.iter().any(|id| id.as_str() == Some(storey_id)))
}

/// `display` of `view`, which says how it is shown; it belongs into a Saved View.
fn display<'s>(snapshot: &'s ProjectSnapshot, view: &View) -> Option<&'s Map<String, Value>> {
    snapshot
        .record(view.record_path())?
        .json()?
        .get(DISPLAY)?
        .as_object()
}

/// The Views of `snapshot` with a `display`, by the IDs the migration gives them.
fn shown_views(snapshot: &ProjectSnapshot, ids: &ViewIds, code: Option<&str>) -> Vec<String> {
    let plan = ViewPlan::of(snapshot, ids, code);
    snapshot
        .views()
        .iter()
        .filter(|view| display(snapshot, view).is_some())
        .map(|view| {
            plan.renamed
                .get(view.id())
                .map_or(view.id(), String::as_str)
                .to_string()
        })
        .collect()
}

/// The View `json` in the new format: the floor plan View of `storey_id`, if it becomes one, and
/// without its `display`, if that goes into a Saved View. Every other field stays.
fn new_format(
    json: &Map<String, Value>,
    storey_id: Option<&String>,
    storey_name: Option<&str>,
    without_display: bool,
) -> Value {
    let mut after = Map::new();
    for (field, value) in json {
        match (field.as_str(), storey_id) {
            (DISPLAY, _) if without_display => {}
            ("viewType", Some(storey_id)) => {
                after.insert(field.clone(), Value::from(FLOOR_PLAN));
                after.insert("storeyRef".to_string(), Value::from(storey_id.as_str()));
            }
            (DEPENDENCIES, Some(_)) => {
                let mut dependencies = value.clone();
                if let Some(fields) = dependencies.as_object_mut() {
                    fields.shift_remove(STOREY_REFS);
                }
                if dependencies
                    .as_object()
                    .is_none_or(|fields| !fields.is_empty())
                {
                    after.insert(field.clone(), dependencies);
                }
            }
            _ => {
                after.insert(field.clone(), value.clone());
            }
        }
    }
    if let (Some(name), None) = (storey_name, after.get("name")) {
        after.insert("name".to_string(), Value::from(name));
    }
    Value::Object(after)
}

/// `display` of an old View without a `style` no View is drawn in: a Saved View without one has
/// the standard. An earlier Formwerk took any.
fn with_known_style(display: &Map<String, Value>) -> Map<String, Value> {
    let mut display = display.clone();
    let unknown = display
        .get(STYLE)
        .is_some_and(|style| style.as_str().and_then(DisplayStyle::of).is_none());
    if unknown {
        display.shift_remove(STYLE);
    }
    display
}

/// `parameters.lineWeight` of `view_override`, which an earlier Formwerk took and never drew.
fn line_weight<'s>(
    snapshot: &'s ProjectSnapshot,
    view_override: &ViewOverride,
) -> Option<&'s Value> {
    snapshot
        .record(view_override.record_path())?
        .json()?
        .get(PARAMETERS)?
        .get(LINE_WEIGHT)
}

/// The View Overrides of `snapshot` with a `lineWeight`, without it: `heavy` becomes the pen of
/// that weight, unless the override names a pen itself or the first Pen Set has none.
fn overrides_with_pens(snapshot: &ProjectSnapshot) -> Vec<ChangedRecord> {
    let heavy_pen = entries(snapshot, CadAttributeKind::PenSet)
        .and_then(<[Value]>::first)
        .and_then(|pen_set| {
            derive_pens(pen_set)
                .into_iter()
                .find(|pen| pen.width() == HEAVY_WIDTH)
        })
        .map(|pen| pen.number());
    snapshot
        .view_overrides()
        .iter()
        .filter_map(|view_override| {
            let weight = line_weight(snapshot, view_override)?;
            let path = view_override.record_path();
            let mut json = snapshot.record(path)?.json()?.clone();
            let parameters = json.get_mut(PARAMETERS)?.as_object_mut()?;
            parameters.shift_remove(LINE_WEIGHT);
            if let Some(pen) = heavy_pen.filter(|_| weight.as_str() == Some(HEAVY)) {
                parameters.entry(PEN).or_insert_with(|| Value::from(pen));
            }
            let text = format_project_record(&json);
            Some(ChangedRecord::new(snapshot, path, Some(text)))
        })
        .collect()
}

/// The Saved View `id` of the View `view_id` that shows it as its `display` did.
fn saved_view_record(
    snapshot: &ProjectSnapshot,
    id: &str,
    name: &str,
    view_id: &str,
    display: &Map<String, Value>,
) -> ChangedRecord {
    let json = json!({
        "id": id,
        "recordSchemaVersion": RECORD_SCHEMA_VERSION,
        "type": SAVED_VIEWS.record_type,
        "name": name,
        "viewRef": view_id,
        "scale": STANDARD_SCALE as u32,
        "display": display,
    });
    ChangedRecord::new(
        snapshot,
        SAVED_VIEWS.record_path(id),
        Some(format_project_record(&json)),
    )
}

/// The files under `cad/` with the supplied entries `snapshot` lacks. A file that cannot be read
/// stays as it is.
fn supplied_entries(
    snapshot: &ProjectSnapshot,
    ids: &ViewIds,
    counters: &mut IdAssignment<'_>,
) -> Vec<ChangedRecord> {
    let mut changes = Vec::new();
    let mut write = |kind: CadAttributeKind, text: String| {
        changes.push(ChangedRecord::new(snapshot, kind.record_path(), Some(text)));
    };
    let options = CadAttributeKind::ModelViewOptions;
    if ids.options && lacks_file(snapshot, options) {
        let entries = model_view_options::entries_without_file();
        for id in entries.iter().filter_map(|entry| string_field(entry, "id")) {
            counters.retire(id);
        }
        write(options, cad_file_text(options, &entries));
    }

    let filters = CadAttributeKind::RenovationFilter;
    if ids.filters.is_empty() {
        return changes;
    }
    let line_types = entries(snapshot, CadAttributeKind::LineType).unwrap_or_default();
    let mut filter_ids = ids.filters.iter().cloned();
    let supplied = supplied_renovation_filter_entries(line_types, || {
        filter_ids.next().expect("each supplied filter has an ID")
    });
    if lacks_file(snapshot, filters) {
        write(filters, cad_file_text(filters, &supplied));
    } else if let Some(mut json) = incomplete_filters(snapshot).cloned() {
        if let Some(entries) = json.get_mut(ENTRIES).and_then(Value::as_array_mut) {
            complete_filters(entries, supplied);
        }
        write(filters, cad_record_text(filters, &json));
    } else {
        return changes;
    }
    ids.filters.iter().for_each(|id| counters.retire(id));
    changes
}

/// Completes the Umbau-Filters `entries` of a file the first change of a project from before wrote
/// with the first three only and without a look (#586): the unchanged ones get theirs (#587), and
/// the others of `supplied` follow. What the user changed or deleted stays so.
fn complete_filters(entries: &mut Vec<Value>, supplied: Vec<Value>) {
    let without_look = renovation_filters::entries_without_file();
    for entry in entries.iter_mut() {
        let unchanged = without_look.iter().position(|shown| shown == entry);
        if let Some(index) = unchanged {
            *entry = supplied[index].clone();
        }
    }
    for filter in supplied.into_iter().skip(without_look.len()) {
        let is_there = |field: &str| {
            entries
                .iter()
                .any(|entry| entry.get(field) == filter.get(field))
        };
        if !is_there("id") && !is_there("name") {
            entries.push(filter);
        }
    }
}

/// `cad/renovation-filters.json` of `snapshot` if it does not have all supplied Umbau-Filters yet:
/// its counter does not reach their number. One the user deleted since does not come back.
fn incomplete_filters(snapshot: &ProjectSnapshot) -> Option<&Value> {
    let kind = CadAttributeKind::RenovationFilter;
    let json = snapshot.record(kind.record_path())?.json()?;
    json.get(ENTRIES)?.as_array()?;
    let supplied = supplied_renovation_filter_entries(&[], String::new).len() as u64;
    (IdAssignment::new(snapshot).counter(kind.id_prefix()) < supplied).then_some(json)
}

fn lacks_file(snapshot: &ProjectSnapshot, kind: CadAttributeKind) -> bool {
    snapshot.record(kind.record_path()).is_none()
}

/// The entries of the CAD Attribute file of `kind`.
fn entries(snapshot: &ProjectSnapshot, kind: CadAttributeKind) -> Option<&[Value]> {
    let json = snapshot.record(kind.record_path())?.json()?;
    json.get(ENTRIES)?.as_array().map(Vec::as_slice)
}

/// The Saved View named after the View `view_id`: `saved-view-001` for `view-001`,
/// `saved-view~DV-7f3k9q` for `view~DV-7f3k9q`.
fn derived_saved_view(view_id: &str) -> Option<String> {
    has_id_prefix(view_id, VIEW_PREFIX).then(|| {
        let rest = &view_id[VIEW_PREFIX.len()..];
        format!("{}{rest}", SAVED_VIEWS.prefix)
    })
}

/// Whether a View may have `id` on `main`.
fn is_main_form(id: &str) -> bool {
    !marks_branch_id(id)
        && id
            .strip_prefix(VIEW_PREFIX)
            .and_then(|rest| rest.strip_prefix('-'))
            .is_some_and(|rest| !rest.is_empty())
}

/// An ID with `prefix` that neither `snapshot` nor `given` nor `ids` has: a Branch ID after `seed`
/// in the branch with the Branch Code `code`, else the next number.
pub(crate) fn free_id(
    snapshot: &ProjectSnapshot,
    ids: &ViewIds,
    prefix: &str,
    code: Option<&str>,
    seed: &str,
    given: &BTreeSet<String>,
) -> String {
    let taken = |id: &str| {
        is_taken(snapshot, id)
            || given.contains(id)
            || ids.gives_view(id)
            || ids.gives_saved_view(id)
    };
    match code {
        Some(code) => branch_id(prefix, code, seed, taken),
        None => {
            let highest = ids.highest.get(prefix).copied().unwrap_or(0);
            (highest.max(highest_number(snapshot, prefix)) + 1..)
                .map(|number| format!("{prefix}-{number:03}"))
                .find(|id| !taken(id))
                .expect("there is always another number")
        }
    }
}

/// The highest number `snapshot` gave out for `prefix`, by its counter and its entities.
fn highest_number(snapshot: &ProjectSnapshot, prefix: &str) -> u64 {
    snapshot
        .index()
        .entities()
        .filter_map(|entry| numbered_id(entry.id()))
        .filter(|(id_prefix, _)| *id_prefix == prefix)
        .map(|(_, number)| number)
        .chain([IdAssignment::new(snapshot).counter(prefix)])
        .max()
        .unwrap_or(0)
}

/// Whether `snapshot` has an entity `id`, or a file where the View or Saved View `id` would lie,
/// also one that cannot be read.
fn is_taken(snapshot: &ProjectSnapshot, id: &str) -> bool {
    let folder = Path::new(VIEWS).join(id);
    let saved_view: PathBuf = SAVED_VIEWS.record_path(id);
    snapshot.index().entity(id).is_some()
        || snapshot.records().iter().any(|record| {
            record.relative_path().starts_with(&folder) || record.relative_path() == saved_view
        })
}

/// The Branch ID with `prefix` and `code` whose random part follows from `seed`, so that every
/// computer gives the same one; another one while it is `taken`.
fn branch_id(prefix: &str, code: &str, seed: &str, taken: impl Fn(&str) -> bool) -> String {
    (0_u32..)
        .map(|attempt| format!("{prefix}~{code}-{}", random_part(seed, attempt)))
        .find(|id| !taken(id))
        .expect("there is always another Branch ID")
}

/// Six characters of [`BRANCH_ID_ALPHABET`] from the FNV-1a hash of `seed` and `attempt`. The hash
/// must never change: branches of two computers meet by it.
fn random_part(seed: &str, attempt: u32) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in seed.bytes().chain(attempt.to_le_bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    let alphabet = BRANCH_ID_ALPHABET.as_bytes();
    (0..BRANCH_ID_RANDOM_LENGTH)
        .map(|position| char::from(alphabet[((hash >> (59 - 5 * position)) & 31) as usize]))
        .collect()
}

const VIEWS: &str = "views";
const ENTRIES: &str = "entries";
const DISPLAY: &str = "display";
const DEPENDENCIES: &str = "dependencies";
const STOREY_REFS: &str = "storeyRefs";
const PARAMETERS: &str = "parameters";
/// The field of a View Override that said how thick its lines are before it could name a pen.
const LINE_WEIGHT: &str = "lineWeight";
/// The only value of [`LINE_WEIGHT`] in a project Formwerk made.
const HEAVY: &str = "heavy";
/// The width of the pen „Linie kräftig“ of the supplied Pen Sets, in millimetres.
const HEAVY_WIDTH: f64 = 0.35;
