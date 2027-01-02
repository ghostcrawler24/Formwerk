//! What a calculation looked up in a [`ProjectSnapshot`], noted while it runs, so that its result
//! can be taken over for the state after a change where none of it is another (#632,
//! `checked_objects.rs`).
//!
//! Every method by which code outside `representation.rs` reads a state says what it looks up
//! ([`note`]), also where it finds nothing. So nobody names what a calculation depends on, and
//! nothing can be forgotten: neither a search no record names (the openings of a wall, the slab
//! below a door) nor a reference that leads nowhere. A new method of [`ProjectSnapshot`] that
//! reads its lists has to note its [`LookUp`], and [`ChangedReads::between`] to know when it
//! answers otherwise; without a kind of its own, [`LookUp::Lists`] always does after a change.

use std::cell::{Cell, RefCell};
use std::path::Path;

use crate::ProjectSnapshot;
use crate::cad_attributes::is_cad_record;
use crate::changed_entities::{changed_cad_attributes, changed_storeys};
use crate::component_kind::ComponentKind;
use crate::hashing::hash_of;
use crate::representation::{STOREYS_RECORD, string_field};

/// Something a state is asked for; its answer includes that there is none.
#[derive(Debug, Clone, Copy, Hash)]
pub(crate) enum LookUp<'a> {
    /// The Project Record at a path.
    Record(&'a Path),
    /// The Storey with an ID.
    Storey(&'a str),
    /// The CAD Attributes with an ID.
    CadAttribute(&'a str),
    /// The 3D Objects with an ID.
    Objects(&'a str),
    /// The 3D Objects whose `references.hostRef` is an ID.
    HostedBy(&'a str),
    /// The slabs with a Base Storey, by where they lie.
    Slabs(&'a str),
    /// All Assets.
    Assets,
    /// Any other list: another one after every change of a record.
    Lists,
    /// The project folder.
    Root,
    /// Whether the state is explicitly *Main*.
    IsMain,
    /// The ID-Schema, which draws random parts: never the same.
    IdScheme,
}

/// A [`LookUp`], hashed: two with the same hash only make something count as changed that is
/// not.
type HashedLookUp = u64;

thread_local! {
    static IS_NOTING: Cell<bool> = const { Cell::new(false) };
    static NOTED: RefCell<Vec<HashedLookUp>> = const { RefCell::new(Vec::new()) };
}

/// Notes `look_up` for the calculation that runs on this thread inside [`Reads::of`]; outside one
/// nothing.
pub(crate) fn note(look_up: LookUp<'_>) {
    if IS_NOTING.get() {
        NOTED.with_borrow_mut(|noted| noted.push(hash_of(look_up)));
    }
}

/// What a calculation looked up, each once, ascending.
#[derive(Debug)]
pub(crate) struct Reads(Box<[HashedLookUp]>);

impl Reads {
    /// The result of `calculate` with everything it looked up on this thread. One calculation
    /// must not run inside another, whose look-ups would end with it.
    pub(crate) fn of<T>(calculate: impl FnOnce() -> T) -> (T, Self) {
        /// Ends the noting, also where the calculation panics.
        struct Noting;
        impl Drop for Noting {
            fn drop(&mut self) {
                IS_NOTING.set(false);
            }
        }
        debug_assert!(!IS_NOTING.get(), "one calculation inside another");
        NOTED.with_borrow_mut(Vec::clear);
        IS_NOTING.set(true);
        let noting = Noting;
        let result = calculate();
        drop(noting);
        let reads = NOTED.with_borrow_mut(|noted| {
            noted.sort_unstable();
            noted.dedup();
            noted.as_slice().into()
        });
        (result, Self(reads))
    }
}

/// What a state answers otherwise than another one.
#[derive(Debug)]
pub(crate) struct ChangedReads {
    /// Ascending.
    look_ups: Vec<HashedLookUp>,
}

impl ChangedReads {
    /// What `after` may answer otherwise than `before`. Only the records that differ are looked
    /// at, each as it was and as it is.
    pub(crate) fn between(before: &ProjectSnapshot, after: &ProjectSnapshot) -> Self {
        let mut changed = vec![hash_of(LookUp::IdScheme)];
        if before.root() != after.root() {
            changed.push(hash_of(LookUp::Root));
        }
        if before.is_explicitly_main() != after.is_explicitly_main() {
            changed.push(hash_of(LookUp::IsMain));
        }
        let records = before.records_changed_to(after);
        if !records.is_empty() {
            changed.push(hash_of(LookUp::Lists));
        }
        if before.assets() != after.assets() {
            changed.push(hash_of(LookUp::Assets));
        }
        let (mut storeys, mut cad_attributes) = (false, false);
        for (was, is) in records {
            for (state, position) in [(before, was), (after, is)] {
                let Some(position) = position else {
                    continue;
                };
                let record = &state.records()[position];
                let path = record.relative_path();
                changed.push(hash_of(LookUp::Record(path)));
                storeys |= path == Path::new(STOREYS_RECORD);
                cad_attributes |= is_cad_record(path);
                let Some(object) = state.object_position_at(path) else {
                    continue;
                };
                let object = &state.objects()[object];
                changed.push(hash_of(LookUp::Objects(object.id())));
                if let Some(host) = object.host_reference() {
                    changed.push(hash_of(LookUp::HostedBy(host)));
                }
                let base_storey = record
                    .json()
                    .and_then(|json| string_field(json.get("references")?, "baseStorey"));
                if let (ComponentKind::Slab, Some(storey)) = (object.kind(), base_storey) {
                    changed.push(hash_of(LookUp::Slabs(storey)));
                }
            }
        }
        if storeys {
            let ids = changed_storeys(before, after).changed;
            changed.extend(ids.into_iter().map(|id| hash_of(LookUp::Storey(id))));
        }
        if cad_attributes {
            let ids = changed_cad_attributes(before, after).changed;
            changed.extend(ids.into_iter().map(|id| hash_of(LookUp::CadAttribute(id))));
        }
        changed.sort_unstable();
        Self { look_ups: changed }
    }

    /// Whether one of `reads` may be answered otherwise.
    pub(crate) fn concern(&self, reads: &Reads) -> bool {
        reads
            .0
            .iter()
            .any(|look_up| self.look_ups.binary_search(look_up).is_ok())
    }
}
