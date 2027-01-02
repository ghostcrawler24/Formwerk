//! „In Block aufnehmen“ and „Aus Block lösen“ (#642, ADR 0022): a Freiform or an Objekt, the
//! kinds that may be a Block as well as a Subblock, goes into another component of any kind, or
//! out of it to stand alone again. Its record changes its role, `references.hostRef` and the
//! Storey: a Subblock has none of its own, and one that comes out stands on that of its
//! topmost Block. Its file goes into the folder of its new topmost Block (`<ID>.json`) or into
//! its own (`object.json`), with the files of all that sits in it at any depth. It keeps its ID
//! and everything else, also its Layer, which every 3D Object names.

use serde_json::{Map, Value};

use crate::component::component_module;
use crate::component_kind::ComponentRole;
use crate::connection::RecordEdits;
use crate::host_chain::HostChain;
use crate::representation::string_field;
use crate::{ChangedRecord, Object3d, ProjectKernelError, ProjectSnapshot};

/// The components to take into a host or out of theirs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoveIntoBlock {
    /// IDs of the Freiformen and Objekte. One that sits in another of them, at any depth, goes
    /// with it and stays in its host.
    pub entity_ids: Vec<String>,
    /// ID of the component they sit in from now on, a Block or a Subblock of any kind; `None`
    /// takes each out of its host, so that it stands alone.
    pub host_ref: Option<String>,
}

/// The records of `change`: each component with its new role, and all that sits in it, in the
/// folder of their Block, their old records deleted; none for a component already in that host.
///
/// No ID, one that is no Freiform or Objekt, a host the project does not have and a component
/// to take out that sits in none are a [`ProjectKernelError::InvalidChange`]. A host that is the
/// component itself or sits in it, and a chain of hosts without a topmost Block, where no folder
/// or Storey is known, are [`ProjectKernelError::Refused`] with a message for the user.
pub(crate) fn move_into_block(
    snapshot: &ProjectSnapshot,
    change: &MoveIntoBlock,
) -> Result<Vec<ChangedRecord>, ProjectKernelError> {
    let components = components(snapshot, &change.entity_ids)?;
    let mut edits = RecordEdits::new(snapshot);
    match &change.host_ref {
        Some(host_ref) => take_in(snapshot, &components, host_ref, &mut edits)?,
        None => take_out(snapshot, &components, &mut edits)?,
    }
    Ok(edits
        .into_changed_records()
        .into_iter()
        .filter(|record| !is_unchanged(snapshot, record))
        .collect())
}

/// The Freiformen and Objekte `entity_ids`, each once.
fn components<'a>(
    snapshot: &'a ProjectSnapshot,
    entity_ids: &[String],
) -> Result<Vec<&'a Object3d>, ProjectKernelError> {
    if entity_ids.is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "no component given to take into a Block or out of it",
        ));
    }
    let mut components = Vec::<&Object3d>::new();
    for id in entity_ids {
        let object = snapshot
            .first_object(id)
            .filter(|object| may_change_role(object))
            .ok_or_else(|| {
                ProjectKernelError::invalid_change(format!(
                    "{id} is no freeform or genericObject of the project"
                ))
            })?;
        if !components.iter().any(|known| known.id() == object.id()) {
            components.push(object);
        }
    }
    Ok(components)
}

/// Whether the kind of `object` may be a Block and a Subblock.
fn may_change_role(object: &Object3d) -> bool {
    component_module(object.kind()).is_some_and(|module| {
        [ComponentRole::Block, ComponentRole::Subblock]
            .iter()
            .all(|role| module.roles().contains(role))
    })
}

/// Those of `components` that sit in no other of them; the others go along with these.
fn outermost<'a>(snapshot: &ProjectSnapshot, components: &[&'a Object3d]) -> Vec<&'a Object3d> {
    components
        .iter()
        .copied()
        .filter(|object| {
            let chain = HostChain::of(snapshot, object);
            // In a circle of hosts each would drop out for the other.
            chain.sits_in_itself()
                || !chain
                    .hosts()
                    .iter()
                    .any(|host| components.iter().any(|other| other.id() == host.id()))
        })
        .collect()
}

/// Puts `components` into the host `host_ref`.
fn take_in(
    snapshot: &ProjectSnapshot,
    components: &[&Object3d],
    host_ref: &str,
    edits: &mut RecordEdits<'_>,
) -> Result<(), ProjectKernelError> {
    let host = snapshot.first_object(host_ref).ok_or_else(|| {
        ProjectKernelError::invalid_change(format!(
            "host {host_ref} is no 3D Object of the project"
        ))
    })?;
    let above = HostChain::of(snapshot, host);
    for object in components {
        let id = object.id();
        let place = if id == host_ref {
            "in sich selbst aufnehmen.".to_string()
        } else if above.hosts().iter().any(|above| above.id() == id) {
            format!("in {host_ref} aufnehmen: {host_ref} sitzt selbst in {id}.")
        } else {
            continue;
        };
        return Err(refused(object, &place));
    }
    let block = above.top().ok_or_else(|| {
        refused(
            components[0],
            &format!("in {host_ref} aufnehmen: Der oberste Block von {host_ref} fehlt."),
        )
    })?;
    for object in outermost(snapshot, components) {
        change_role(object, edits, ComponentRole::Subblock, |references| {
            // A Subblock stands on the Storey of its topmost Block.
            references.shift_remove("baseStorey");
            references.shift_remove("topStorey");
            references.insert("hostRef".to_string(), host_ref.into());
        })?;
        edits.move_into_folder_of(object, block.id());
    }
    Ok(())
}

/// Takes `components` out of their hosts, each a Block on the Storey of its topmost Block.
fn take_out(
    snapshot: &ProjectSnapshot,
    components: &[&Object3d],
    edits: &mut RecordEdits<'_>,
) -> Result<(), ProjectKernelError> {
    for object in components {
        if object.host_reference().is_none() {
            return Err(ProjectKernelError::invalid_change(format!(
                "{} sits in no component",
                object.id()
            )));
        }
    }
    for object in outermost(snapshot, components) {
        // A Block that names a host by mistake has a Storey of its own already.
        let storey = base_storey(snapshot, object)
            .or_else(|| HostChain::of(snapshot, object).base_storey())
            .ok_or_else(|| {
                refused(
                    object,
                    "herauslösen: Der oberste Block fehlt, und mit ihm das Geschoss. In ein \
                     anderes Bauteil aufnehmen geht trotzdem.",
                )
            })?;
        change_role(object, edits, ComponentRole::Block, |references| {
            references.shift_remove("hostRef");
            references.shift_remove("baseStorey");
            references.shift_insert(0, "baseStorey".to_string(), storey.into());
        })?;
        edits.move_into_own_folder(object);
    }
    Ok(())
}

/// Gives the record of `object` the role `role`, its references as `edit` changes them, and the
/// coordinate frame that goes with the role, if it names one.
fn change_role(
    object: &Object3d,
    edits: &mut RecordEdits<'_>,
    role: ComponentRole,
    edit: impl FnOnce(&mut Map<String, Value>),
) -> Result<(), ProjectKernelError> {
    let unreadable =
        || ProjectKernelError::invalid_change(format!("{} has no readable record", object.id()));
    let json = edits.object_mut(object.id()).ok_or_else(unreadable)?;
    json["role"] = role.record_text().into();
    if let Some(frame) = json.pointer_mut("/placement/coordinateFrame") {
        *frame = match role {
            ComponentRole::Block => "project",
            ComponentRole::Subblock => "host",
        }
        .into();
    }
    let references = json
        .as_object_mut()
        .ok_or_else(unreadable)?
        .entry("references")
        .or_insert_with(|| Value::Object(Map::new()));
    edit(references.as_object_mut().ok_or_else(unreadable)?);
    Ok(())
}

/// `references.baseStorey` of `object`.
fn base_storey<'a>(snapshot: &'a ProjectSnapshot, object: &Object3d) -> Option<&'a str> {
    let json = snapshot.record(object.record_path())?.json()?;
    string_field(json.get("references")?, "baseStorey")
}

/// „Die Freiform freeform-001 lässt sich nicht `what`“.
fn refused(object: &Object3d, what: &str) -> ProjectKernelError {
    ProjectKernelError::Refused {
        message: format!(
            "{} {} lässt sich nicht {what}",
            object.kind().display_name_with_article(),
            object.id()
        ),
    }
}

/// Whether `record` stays where it is with the same JSON.
fn is_unchanged(snapshot: &ProjectSnapshot, record: &ChangedRecord) -> bool {
    let before = snapshot.record(record.path()).and_then(|old| old.json());
    let after = record
        .after()
        .and_then(|text| serde_json::from_str::<Value>(text).ok());
    before.is_some() && before == after.as_ref()
}
