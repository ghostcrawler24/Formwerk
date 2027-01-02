//! The chain of hosts of a 3D Object through `references.hostRef` (ADR 0022): up from a
//! Subblock over its host and the hosts of that to the topmost Block, and down from a
//! component to all that sits in it. Any 3D Object may be a host, at any depth. The one place
//! that walks these ways in a [`ProjectSnapshot`]; both end also where the hosts of an invalid
//! project run in a circle. The merge has no snapshot of its result while it decides and walks
//! the same ways in the records of it (`ancestors` and `descendants` in `merge/items.rs`).

use std::collections::BTreeSet;

use serde_json::Value;

use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::representation::{object_host_reference, object_json, string_field};
use crate::{Object3d, ProjectSnapshot};

/// The hosts above one 3D Object, up to its topmost Block.
#[derive(Debug, Clone)]
pub struct HostChain<'a> {
    snapshot: &'a ProjectSnapshot,
    object: &'a Object3d,
    hosts: Vec<&'a Object3d>,
    end: ChainEnd<'a>,
}

/// Where a chain of hosts ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ChainEnd<'a> {
    /// At a 3D Object without a host.
    Top,
    /// At a host the project does not have.
    MissingHost,
    /// Back at the 3D Object with this ID, which is in the chain already.
    Circle(&'a str),
}

impl<'a> HostChain<'a> {
    /// The hosts above `object` in `snapshot`.
    pub fn of(snapshot: &'a ProjectSnapshot, object: &'a Object3d) -> Self {
        let mut hosts = Vec::<&Object3d>::new();
        let mut current = object;
        let end = loop {
            let Some(host_id) = current.host_reference() else {
                break ChainEnd::Top;
            };
            if host_id == object.id() || hosts.iter().any(|host| host.id() == host_id) {
                break ChainEnd::Circle(host_id);
            }
            let Some(host) = snapshot.first_object(host_id) else {
                break ChainEnd::MissingHost;
            };
            hosts.push(host);
            current = host;
        };
        Self {
            snapshot,
            object,
            hosts,
            end,
        }
    }

    /// The hosts from the object's own up to the topmost, each once; none for a 3D Object
    /// without a host. Of a chain without a [`HostChain::top`] those there are.
    pub fn hosts(&self) -> &[&'a Object3d] {
        &self.hosts
    }

    /// How many hosts are above the object, one the project does not have among them: 0 for a
    /// 3D Object without a host, and each host has less than what sits in it. More than any
    /// other for one whose hosts run in a circle.
    pub(crate) fn depth(&self) -> usize {
        match self.end {
            ChainEnd::Top => self.hosts.len(),
            ChainEnd::MissingHost => self.hosts.len() + 1,
            ChainEnd::Circle(_) => usize::MAX,
        }
    }

    /// The topmost Block, whose folder holds the record of the object and which stands on a
    /// Storey for it; the object itself if it has no host. `None` if a host is missing or the
    /// hosts run in a circle, both Validation Errors.
    pub fn top(&self) -> Option<&'a Object3d> {
        match self.end {
            ChainEnd::Top => Some(self.hosts.last().copied().unwrap_or(self.object)),
            ChainEnd::MissingHost | ChainEnd::Circle(_) => None,
        }
    }

    /// The ID of the Base Storey the object stands on: that of its [`HostChain::top`], since a
    /// Subblock has none of its own. `None` without a top or where that names none.
    pub fn base_storey(&self) -> Option<&'a str> {
        let record = self.snapshot.record(self.top()?.record_path())?;
        string_field(record.json()?.get("references")?, "baseStorey")
    }

    /// Whether the object sits in itself, so that it is part of a circle of hosts. A 3D Object
    /// that only hangs on such a circle does not, though it has no [`HostChain::top`] either.
    pub fn sits_in_itself(&self) -> bool {
        self.end == ChainEnd::Circle(self.object.id())
    }
}

/// The record whose Layer, Renovation Status and AI lock hold for the 3D Object `json` of
/// `snapshot`: its own, but for a kind that has them from its host
/// ([`ComponentModule::inherits_from_host`]) that of the first host with its own. `None` if
/// there is none.
///
/// [`ComponentModule::inherits_from_host`]: crate::component::ComponentModule::inherits_from_host
pub(crate) fn attribute_holder<'s>(
    snapshot: &'s ProjectSnapshot,
    json: &'s Value,
) -> Option<&'s Value> {
    let inherits = |json: &Value| {
        component_module(&ComponentKind::of_record(json))
            .is_some_and(|module| module.inherits_from_host())
    };
    if !inherits(json) {
        return Some(json);
    }
    let host = snapshot.first_object(object_host_reference(json)?)?;
    std::iter::once(host)
        .chain(HostChain::of(snapshot, host).hosts().iter().copied())
        .filter_map(|host| object_json(snapshot, host.id()))
        .find(|host| !inherits(host))
}

/// `component` and every 3D Object that sits in it through `references.hostRef`, at any depth,
/// each once, level by level in the order of the snapshot.
pub(crate) fn with_hosted<'a>(
    snapshot: &'a ProjectSnapshot,
    component: &'a Object3d,
) -> Vec<&'a Object3d> {
    let mut all = vec![component];
    all.extend(hosted_in(snapshot, [component.id()]));
    all
}

/// Every 3D Object that sits in one of `components` through `references.hostRef`, at any depth,
/// each once and none of `components` itself, level by level in the order of the snapshot.
pub(crate) fn hosted_in<'a, 'id>(
    snapshot: &'a ProjectSnapshot,
    components: impl IntoIterator<Item = &'id str>,
) -> Vec<&'a Object3d>
where
    'a: 'id,
{
    hosted_where(snapshot, components, |_| true)
}

/// Those of [`hosted_in`] that `keep` holds for: one it does not hold for is left out with all
/// that sits in it.
pub(crate) fn hosted_where<'a, 'id>(
    snapshot: &'a ProjectSnapshot,
    components: impl IntoIterator<Item = &'id str>,
    keep: impl Fn(&Object3d) -> bool,
) -> Vec<&'a Object3d>
where
    'a: 'id,
{
    let mut level = components.into_iter().collect::<Vec<&str>>();
    let mut known = level.iter().copied().collect::<BTreeSet<_>>();
    let mut all = Vec::new();
    while !level.is_empty() {
        let hosted = snapshot
            .objects_hosted_by(level.iter().copied())
            .filter(|object| known.insert(object.id()) && keep(object))
            .collect::<Vec<_>>();
        level = hosted.iter().map(|object| object.id()).collect();
        all.extend(hosted);
    }
    all
}
