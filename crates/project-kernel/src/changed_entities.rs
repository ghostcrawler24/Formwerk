//! What changed from one state of the project to another, for whoever makes something of the
//! new state from what it made of the state before (#631, [`crate::DerivedModel::after`]).
//!
//! What a component depends on, the modules of the Component Kinds tell, by naming the
//! entities in its cache key ([`crate::component::cache_inputs::CacheInput::entity_id`]);
//! [`Dependencies`] keeps these names. A component is as before if none of the entities it names
//! changed ([`ChangedEntities`]) and the search for those no record names finds the same ones
//! ([`crate::component::ComponentModule::searched_components`]). A reference to an entity that
//! does not exist names nothing, so whatever refers to an entity that is new counts as changed
//! with it.
//!
//! So a chain of components, e.g. hosts, is followed as far as the cache keys hold it, in
//! either direction and without a depth here: a key names every entity in it, not only the
//! nearest one.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::Path;

use serde_json::Value;

use crate::ProjectSnapshot;
use crate::cad_attributes::is_cad_record;
use crate::component::cache_inputs::CacheInput;
use crate::component::component_module;
use crate::hashing::hash_of;
use crate::representation::{Object3d, PROJECT_RECORD, STOREYS_RECORD};

/// The ID of a Project Entity, hashed: two IDs with the same hash only make something count as
/// changed that is not.
type HashedId = u64;

/// The IDs of the 3D Objects, Storeys and CAD Attributes that are not the same in two states,
/// with that of the project if its record is not.
#[derive(Debug)]
pub(crate) struct ChangedEntities {
    /// Ascending.
    ids: Vec<HashedId>,
}

impl ChangedEntities {
    /// Those changed from `before` to `after`; `None` where the states do not tell for sure what
    /// depends on them, so that everything counts as changed: an ID several 3D Objects have, of
    /// which some lookups take the first and some the last, and Project Settings changed in a
    /// project without an ID, which no cache key names.
    pub(crate) fn between(before: &ProjectSnapshot, after: &ProjectSnapshot) -> Option<Self> {
        if !before.object_ids_are_unique() || !after.object_ids_are_unique() {
            return None;
        }
        let mut changed = HashSet::new();
        // The IDs a reference may have led nowhere to before.
        let mut new = HashSet::new();
        let (mut storeys, mut cad_attributes) = (false, false);
        for (was, is) in before.records_changed_to(after) {
            let records = [(before, was), (after, is)]
                .map(|(state, position)| position.map(|position| &state.records()[position]));
            let Some(path) = records.iter().flatten().next().map(|it| it.relative_path()) else {
                continue;
            };
            if path == Path::new(PROJECT_RECORD) {
                changed.insert(before.project_metadata()?.id());
                changed.insert(after.project_metadata()?.id());
            } else if path == Path::new(STOREYS_RECORD) {
                storeys = true;
            } else if is_cad_record(path) {
                cad_attributes = true;
            } else {
                for state in [before, after] {
                    let object = state.object_position_at(path);
                    changed.extend(object.map(|position| state.objects()[position].id()));
                }
                // One of an unknown kind is named by nothing either.
                let kind = |state: &ProjectSnapshot, id| {
                    state.first_object(id).map(Object3d::kind).cloned()
                };
                new.extend(
                    after
                        .object_position_at(path)
                        .map(|position| after.objects()[position].id())
                        .filter(|id| kind(before, id) != kind(after, id)),
                );
            }
        }
        let lists = [
            storeys.then(|| changed_storeys(before, after)),
            cad_attributes.then(|| changed_cad_attributes(before, after)),
        ];
        for ids in lists.into_iter().flatten() {
            changed.extend(ids.changed);
            new.extend(ids.new);
        }
        if !new.is_empty() {
            let objects = after
                .objects()
                .iter()
                .filter_map(|object| Some((object.id(), after.object_record(object)?.1)));
            let entries = after
                .cad_attributes()
                .iter()
                .map(|entry| (entry.id(), entry.json()));
            changed.extend(
                objects
                    .chain(entries)
                    .filter(|(_, json)| names_one_of(json, &new))
                    .map(|(id, _)| id),
            );
        }
        let mut ids: Vec<HashedId> = changed.into_iter().map(hash_of).collect();
        ids.sort_unstable();
        Some(Self { ids })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Counts the entities `ids` as changed too.
    pub(crate) fn extend<'i>(&mut self, ids: impl IntoIterator<Item = &'i str>) {
        self.ids.extend(ids.into_iter().map(hash_of));
        self.ids.sort_unstable();
    }

    fn contains(&self, id: HashedId) -> bool {
        self.ids.binary_search(&id).is_ok()
    }
}

/// The IDs of the entities of one list that are not the same in two states.
#[derive(Default)]
pub(crate) struct ChangedIds<'s> {
    /// Of those that are another one, new or gone.
    pub(crate) changed: HashSet<&'s str>,
    /// Of those among them that were not there.
    new: HashSet<&'s str>,
}

/// The Storeys that are not the same in `before` and `after`.
pub(crate) fn changed_storeys<'s>(
    before: &'s ProjectSnapshot,
    after: &'s ProjectSnapshot,
) -> ChangedIds<'s> {
    let [before, after] =
        [before, after].map(|state| state.storeys().iter().map(|storey| (storey.id(), storey)));
    changed_ids(before, after, |id| id)
}

/// The CAD Attributes that are not the same in `before` and `after`; a reference names one by its
/// kind and ID.
pub(crate) fn changed_cad_attributes<'s>(
    before: &'s ProjectSnapshot,
    after: &'s ProjectSnapshot,
) -> ChangedIds<'s> {
    let [before, after] = [before, after].map(|state| {
        let entries = state.cad_attributes().iter();
        entries.map(|entry| ((entry.kind(), entry.id()), entry))
    });
    changed_ids(before, after, |(_, id)| id)
}

/// The entities that are not the same among `before` and `after`, of several with one key the
/// first; `id_of` a key is the ID in it.
fn changed_ids<'s, K: Copy + Eq + Hash, T: PartialEq + 's>(
    before: impl Iterator<Item = (K, &'s T)>,
    after: impl Iterator<Item = (K, &'s T)>,
    id_of: impl Fn(K) -> &'s str,
) -> ChangedIds<'s> {
    let mut ids = ChangedIds::default();
    let mut was = first_by_key(before);
    for (key, entity) in first_by_key(after) {
        match was.remove(&key) {
            Some(before) if before == entity => {}
            Some(_) => {
                ids.changed.insert(id_of(key));
            }
            None => {
                ids.changed.insert(id_of(key));
                ids.new.insert(id_of(key));
            }
        }
    }
    ids.changed.extend(was.into_keys().map(id_of));
    ids
}

fn first_by_key<'s, K: Eq + Hash, T>(
    entities: impl Iterator<Item = (K, &'s T)>,
) -> HashMap<K, &'s T> {
    let mut first = HashMap::new();
    for (key, entity) in entities {
        first.entry(key).or_insert(entity);
    }
    first
}

/// Whether a string in `json` is one of `ids`.
fn names_one_of(json: &Value, ids: &HashSet<&str>) -> bool {
    match json {
        Value::String(text) => ids.contains(text.as_str()),
        Value::Array(items) => items.iter().any(|item| names_one_of(item, ids)),
        Value::Object(fields) => fields.values().any(|field| names_one_of(field, ids)),
        Value::Null | Value::Bool(_) | Value::Number(_) => false,
    }
}

/// What the typed parameters of a component depend on, readable or not (see the module); of a
/// component without typed parameters nothing.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Dependencies {
    /// Itself and the entities its inputs name, each once, ascending.
    names: Vec<HashedId>,
    /// The components a search finds for it, `None` if nothing is searched for.
    searched: Option<Vec<String>>,
}

impl Dependencies {
    /// Of the component `object` of `snapshot`, whose cache key has the inputs `inputs`.
    pub(crate) fn of(snapshot: &ProjectSnapshot, object: &Object3d, inputs: &[CacheInput]) -> Self {
        let mut names: Vec<HashedId> = inputs
            .iter()
            .filter_map(CacheInput::entity_id)
            .chain([object.id()])
            .map(hash_of)
            .collect();
        names.sort_unstable();
        names.dedup();
        Self {
            names,
            searched: searched(snapshot, object),
        }
    }

    /// Whether they are those of a component with typed parameters.
    pub(crate) fn is_known(&self) -> bool {
        !self.names.is_empty()
    }

    /// Whether none of the entities is among `changed`; false for a component without typed
    /// parameters, which may be of another kind now.
    pub(crate) fn are_without(&self, changed: &ChangedEntities) -> bool {
        self.is_known() && !self.names.iter().any(|name| changed.contains(*name))
    }

    /// Whether the search for the component, now `object` of `snapshot`, finds others.
    pub(crate) fn finds_others(&self, snapshot: &ProjectSnapshot, object: &Object3d) -> bool {
        self.searched.is_some() && self.searched != searched(snapshot, object)
    }
}

fn searched(snapshot: &ProjectSnapshot, object: &Object3d) -> Option<Vec<String>> {
    let (_, json) = snapshot.object_record(object)?;
    component_module(object.kind())?.searched_components(snapshot, json)
}
