//! The Umbau-Filter (#586): named entries in `cad/renovation-filters.json`, each with one
//! object per Renovation Status (`existing`, `demolish`, `new`) that says how a component of
//! that status is shown, today whether at all (`visible`). Formwerk supplies „Alle“, „Neu und
//! Bestand“ and „Abbruch und Bestand“, as data in `data/renovation-filters.json`: a new
//! project gets them in its file. A project from before has no file; it has the supplied
//! entries all the same, with the IDs a new project gives them, and nothing is written until
//! an Umbau-Filter is changed (see `change_cad_attributes`, which then writes them too).

use std::path::PathBuf;

use serde_json::{Map, Value};

use crate::component::renovation::STATUSES;
use crate::{CadAttribute, CadAttributeKind, ProjectSnapshot};

/// The supplied Umbau-Filters, each `{ name, existing, demolish, new }`.
const SUPPLIED_RENOVATION_FILTERS: &str = include_str!("../data/renovation-filters.json");

/// The field of the object of a status that says whether its components are shown; missing,
/// they are.
pub(crate) const VISIBLE: &str = "visible";

/// The entries of the supplied Umbau-Filters for `cad/renovation-filters.json`, each with the
/// ID `next_id` gives before its other fields.
pub(crate) fn supplied_renovation_filter_entries(
    mut next_id: impl FnMut() -> String,
) -> Vec<Value> {
    let supplied: Vec<Map<String, Value>> = serde_json::from_str(SUPPLIED_RENOVATION_FILTERS)
        .expect("the supplied Umbau-Filters are a JSON array of objects");
    supplied
        .into_iter()
        .map(|filter| {
            let mut entry = Map::new();
            entry.insert("id".to_string(), Value::from(next_id()));
            entry.extend(filter);
            Value::Object(entry)
        })
        .collect()
}

/// The supplied entries as a project without the file has them: with the IDs
/// `renovation-filter-001` and following, those of a new project.
pub(crate) fn entries_without_file() -> Vec<Value> {
    let prefix = CadAttributeKind::RenovationFilter.id_prefix();
    let mut number = 0;
    supplied_renovation_filter_entries(|| {
        number += 1;
        format!("{prefix}-{number:03}")
    })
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
    let Some(filter) = renovation_filter(snapshot, chosen) else {
        return Vec::new();
    };
    STATUSES
        .iter()
        .map(|(status, _)| *status)
        .filter(|status| {
            filter
                .json()
                .get(status)
                .and_then(|shown| shown.get(VISIBLE))
                .and_then(Value::as_bool)
                == Some(false)
        })
        .collect()
}
