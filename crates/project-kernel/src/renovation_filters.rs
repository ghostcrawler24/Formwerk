//! The Umbau-Filter (#586): named entries in `cad/renovation-filters.json`, each with one
//! object per Renovation Status (`existing`, `demolish`, `new`) that says how a component of
//! that status is shown: whether at all (`visible`) and with which pen, colour and Line Type
//! (`pen`, `color`, `lineTypeRef`, #587; a missing one leaves the Pen Set as it is). Formwerk
//! supplies „Alle“, „Neu und Bestand“ and „Abbruch und Bestand“ in SIA colours, each also in
//! shades of grey and as a draft, as data in `data/renovation-filters.json`: a new project gets
//! them in its file. A project from before has no file; it has the first three all the same,
//! with the IDs a new project gives them but without a look of their own, so that it is drawn
//! as before, and nothing is written until an Umbau-Filter is changed (see
//! `change_cad_attributes`, which then writes them too) or opening migrates the project, which
//! gives it all of them with their look (`view_migration.rs`, #579).

use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::component::renovation::STATUSES;
use crate::{Appearance, CadAttribute, CadAttributeKind, ProjectSnapshot};

/// The supplied Umbau-Filters, each `{ name, existing, demolish, new }`, a Line Type by its
/// name in `lineType`.
const SUPPLIED_RENOVATION_FILTERS: &str = include_str!("../data/renovation-filters.json");

/// The field of the object of a status that says whether its components are shown; missing,
/// they are.
pub(crate) const VISIBLE: &str = "visible";

/// The field of the object of a status with the ID of the Line Type of its components (#587).
pub(crate) const LINE_TYPE: &str = "lineTypeRef";

/// The field of a supplied filter that names a Line Type.
const SUPPLIED_LINE_TYPE: &str = "lineType";

/// How many of the supplied filters a project without the file has: those of #586.
pub(crate) const WITHOUT_FILE: usize = 3;

/// The entries of the supplied Umbau-Filters for `cad/renovation-filters.json`, each with the
/// ID `next_id` gives before its other fields; a Line Type they name by the ID of the entry of
/// that name among `line_types`, left out without one.
pub(crate) fn supplied_renovation_filter_entries(
    line_types: &[Value],
    mut next_id: impl FnMut() -> String,
) -> Vec<Value> {
    supplied()
        .into_iter()
        .map(|mut filter| {
            for (status, _) in STATUSES {
                let Some(shown) = filter.get_mut(status).and_then(Value::as_object_mut) else {
                    continue;
                };
                let Some(name) = shown.shift_remove(SUPPLIED_LINE_TYPE) else {
                    continue;
                };
                if let Some(id) = line_types
                    .iter()
                    .find(|line_type| line_type.get("name") == Some(&name))
                    .and_then(|line_type| line_type.get("id"))
                {
                    shown.insert(LINE_TYPE.to_string(), id.clone());
                }
            }
            with_id(next_id(), filter)
        })
        .collect()
}

fn supplied() -> Vec<Map<String, Value>> {
    serde_json::from_str(SUPPLIED_RENOVATION_FILTERS)
        .expect("the supplied Umbau-Filters are a JSON array of objects")
}

fn with_id(id: String, filter: Map<String, Value>) -> Value {
    let mut entry = Map::new();
    entry.insert("id".to_string(), Value::from(id));
    entry.extend(filter);
    Value::Object(entry)
}

/// The supplied entries as a project without the file has them: the first three, only with what
/// they show, with the IDs `renovation-filter-001` and following, those of a new project.
pub(crate) fn entries_without_file() -> Vec<Value> {
    let prefix = CadAttributeKind::RenovationFilter.id_prefix();
    supplied()
        .into_iter()
        .take(WITHOUT_FILE)
        .enumerate()
        .map(|(index, mut filter)| {
            for (status, _) in STATUSES {
                if let Some(shown) = filter.get_mut(status).and_then(Value::as_object_mut) {
                    shown.retain(|field, _| field == VISIBLE);
                }
            }
            with_id(format!("{prefix}-{:03}", index + 1), filter)
        })
        .collect()
}

/// The Umbau-Filters of `snapshot` in the order of its file; the supplied ones for a project
/// without `cad/renovation-filters.json`.
pub fn renovation_filters(snapshot: &ProjectSnapshot) -> Vec<CadAttribute> {
    let path = CadAttributeKind::RenovationFilter.record_path();
    if snapshot.record(path).is_some() {
        return snapshot
            .cad_attributes()
            .iter()
            .filter(|entry| entry.kind() == CadAttributeKind::RenovationFilter)
            .cloned()
            .collect();
    }
    entries_without_file()
        .into_iter()
        .filter_map(|json| {
            CadAttribute::of(
                CadAttributeKind::RenovationFilter,
                PathBuf::from(path),
                json,
            )
        })
        .collect()
}

/// The Umbau-Filter of `snapshot` that applies with `chosen` chosen: that entry if the
/// project has it, else the first; `None` without an entry.
pub fn renovation_filter(snapshot: &ProjectSnapshot, chosen: Option<&str>) -> Option<CadAttribute> {
    let mut filters = renovation_filters(snapshot);
    let index = filters
        .iter()
        .position(|filter| Some(filter.id()) == chosen)
        .unwrap_or(0);
    (index < filters.len()).then(|| filters.swap_remove(index))
}

/// The Renovation Statuses whose components the Umbau-Filter [`renovation_filter`] gives
/// does not show.
pub fn hidden_renovation_statuses(
    snapshot: &ProjectSnapshot,
    chosen: Option<&str>,
) -> Vec<&'static str> {
    renovation_filter(snapshot, chosen)
        .map(|filter| statuses_hidden_by(filter.json()))
        .unwrap_or_default()
}

/// The Renovation Statuses whose components `filter`, the fields of an Umbau-Filter, does not
/// show.
pub fn statuses_hidden_by(filter: &Value) -> Vec<&'static str> {
    STATUSES
        .iter()
        .map(|(status, _)| *status)
        .filter(|status| {
            filter
                .get(status)
                .and_then(|shown| shown.get(VISIBLE))
                .and_then(Value::as_bool)
                == Some(false)
        })
        .collect()
}

/// How `filter`, the fields of an Umbau-Filter, draws the components of each Renovation Status
/// (#587); nothing for a status it gives no look.
pub fn renovation_filter_appearances(filter: &Value) -> Vec<(&'static str, Appearance)> {
    STATUSES
        .iter()
        .filter_map(|(status, _)| Some((*status, Appearance::of(filter.get(status)?))))
        .collect()
}
