//! What the AI can do with each Component Kind (#511), the second half of the AI Command
//! Registry: each kind registers in a file here the commands of `propose_change` that are for
//! its components, each with its AI Examples and the fields it covers. What belongs to no kind
//! (Storeys, changes of components of any kind) is in `general.rs`, the Views and Saved Views in
//! `view.rs`, what windows and doors share in `opening.rs`.
//!
//! What stands elsewhere is taken from there and not repeated: the doc of a command is the doc
//! comment of its variant of [`super::ProposedChange`], as in the schema; the parameters, the
//! rules, the Kennwerte and the criteria of a kind stand in its module in the kernel
//! ([`project_kernel::ComponentModule`], ADR 0010).
//!
//! A new command is its variant of `ProposedChange` and an entry in the file of its kind, a
//! new kind a file here and a line in [`REGISTRATIONS`]. `tests/ai_commands.rs` names a
//! command without registration, example or doc, one registered twice, and a kind without
//! registration.

mod door;
mod general;
mod opening;
mod slab;
mod stair;
mod view;
mod wall;
mod window;

use std::path::Path;

use project_kernel::{
    CadAttributeKind, ComponentKind, cad_attribute_parameter_list, cad_attribute_record_path,
    criterion_fields, parameter_list, parameter_record_path,
};
use serde_json::Value;

use super::examples::Example;
use super::schema::json_schema;
use crate::StoreyEntry;

/// What the AI can do with the components of some Component Kinds.
pub struct AiRegistration {
    /// The kinds, usually one; none for what belongs to no kind.
    kinds: &'static [ComponentKind],
    /// Whether the Agent Guide lists its commands first, together by name (see [`examples`]).
    listed_first: bool,
    commands: &'static [AiCommand],
}

impl AiRegistration {
    /// The Component Kinds it is for; none for what belongs to no kind.
    pub fn kinds(&self) -> &'static [ComponentKind] {
        self.kinds
    }

    /// The commands of `propose_change` for them.
    pub fn commands(&self) -> &'static [AiCommand] {
        self.commands
    }

    /// Whether it is for components of `kind`; what belongs to no kind is for all.
    fn is_for(&self, kind: &ComponentKind) -> bool {
        self.kinds.is_empty() || self.kinds.contains(kind)
    }
}

/// A command of `propose_change` as its Component Kind registers it.
pub struct AiCommand {
    /// The `type` of its input, e.g. `createWall`.
    name: &'static str,
    /// The fields to change with it.
    covers: Covers,
    /// Its AI Examples, at least one.
    examples: &'static [Example],
}

impl AiCommand {
    /// The `type` of its input, e.g. `createWall`.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The number of its AI Examples; `describe_type` shows them.
    pub fn example_count(&self) -> usize {
        self.examples.len()
    }
}

/// The fields of a record that a command is the way to change; paths with dots, as in
/// [`parameter_record_path`], each with everything below it.
enum Covers {
    /// None: it creates or deletes, or changes only fields that another command covers.
    Nothing,
    /// The parameters of every component, by the parameter list of its kind.
    Parameters,
    /// These fields of the components it is registered for, which are no parameters.
    Fields(&'static [&'static str]),
    /// The fields of a Storey.
    Storeys,
    /// The fields of the entries of these kinds of CAD Attribute, by their parameter lists.
    CadAttributes(&'static [CadAttributeKind]),
}

impl Covers {
    /// The paths of the fields it covers in `record`.
    fn paths(&self, record: &RecordKind) -> Vec<String> {
        match (self, record) {
            (Self::Parameters, RecordKind::Component(kind)) => {
                let kind = kind.record_text();
                parameter_list(kind)
                    .unwrap_or_default()
                    .iter()
                    .filter_map(|parameter| parameter_record_path(kind, &parameter.key))
                    .collect()
            }
            (Self::Fields(paths), RecordKind::Component(_)) => {
                paths.iter().map(ToString::to_string).collect()
            }
            (Self::Storeys, RecordKind::Storeys) => json_schema::<StoreyEntry>()["properties"]
                .as_object()
                .into_iter()
                .flat_map(|fields| fields.keys())
                // The ID says which Storey it is; no command changes it.
                .filter(|field| *field != "id")
                .cloned()
                .collect(),
            (Self::CadAttributes(kinds), RecordKind::CadAttributes(kind))
                if kinds.contains(kind) =>
            {
                cad_attribute_parameter_list(*kind)
                    .iter()
                    .filter_map(|parameter| cad_attribute_record_path(*kind, &parameter.key))
                    .collect()
            }
            _ => Vec::new(),
        }
    }
}

/// The kind of a record of the project, for [`command_for_field`].
pub(super) enum RecordKind {
    /// `project.json`.
    Project,
    /// `storeys.json`, with all Storeys.
    Storeys,
    /// The file of the entries of a kind of CAD Attribute.
    CadAttributes(CadAttributeKind),
    /// A component of this Component Kind.
    Component(ComponentKind),
}

impl RecordKind {
    /// The kind of the record at `path` in the project folder with the content `json`.
    pub(super) fn of(path: &Path, json: &Value) -> Self {
        if path == Path::new("project.json") {
            return Self::Project;
        }
        if path == Path::new("storeys.json") {
            return Self::Storeys;
        }
        CadAttributeKind::ALL
            .into_iter()
            .find(|kind| path == Path::new(kind.record_path()))
            .map_or_else(
                || {
                    let kind = json["type"].as_str().unwrap_or_default();
                    Self::Component(ComponentKind::from_record_text(kind))
                },
                Self::CadAttributes,
            )
    }

    /// The field with the list of entries of a file that has more than one; `None` for the
    /// project and a component.
    pub(super) fn list(&self) -> Option<&'static str> {
        match self {
            Self::Project | Self::Component(_) => None,
            Self::Storeys => Some("storeys"),
            Self::CadAttributes(_) => Some("entries"),
        }
    }

    /// The parts of the JSON Pointer `pointer` below the component or, in a file of entries,
    /// below the entry, whichever it is; none for the whole of it. `None` for a field of such
    /// a file outside its entries.
    pub(super) fn field(&self, pointer: &str) -> Option<Vec<String>> {
        let parts: Vec<String> = pointer
            .split('/')
            .skip(1)
            .map(|part| part.replace("~1", "/").replace("~0", "~"))
            .collect();
        let Some(entries) = self.list() else {
            return Some(parts);
        };
        match parts.first() {
            Some(list) if list != entries => None,
            _ => Some(parts.into_iter().skip(2).collect()),
        }
    }
}

/// The registrations of all kinds. General stays first, as [`command_for_field`] looks at the
/// commands of a kind before the general ones; a new kind goes at the end, before the kinds
/// without commands of their own.
static REGISTRATIONS: &[&AiRegistration] = &[
    &general::GENERAL,
    &wall::WALL,
    &window::WINDOW,
    &slab::SLAB,
    &door::DOOR,
    &opening::OPENING,
    &stair::STAIR,
    &view::VIEW,
    &WITHOUT_COMMANDS,
];

/// The kinds with no command of their own yet: the AI changes their components with the
/// general ones. A kind that gets a command leaves this list for a file of its own.
static WITHOUT_COMMANDS: AiRegistration = AiRegistration {
    kinds: &[ComponentKind::Freeform, ComponentKind::GenericObject],
    listed_first: false,
    commands: &[],
};

/// What the AI can do with each Component Kind, and what belongs to none.
pub fn ai_registrations() -> &'static [&'static AiRegistration] {
    REGISTRATIONS
}

/// The AI Examples of the command `name`; none for a name that is no command.
pub(crate) fn examples_of(name: &str) -> impl Iterator<Item = &'static Example> {
    REGISTRATIONS
        .iter()
        .flat_map(|registration| registration.commands)
        .filter(move |command| command.name == name)
        .flat_map(|command| command.examples)
}

/// The AI Examples of all commands, each with the name of its command, as the Agent Guide
/// lists them: the first of each command, those of the registrations with
/// [`AiRegistration::listed_first`] together by name and then those of the others as
/// registered; at the end the further ones.
pub(crate) fn examples() -> Vec<(&'static str, &'static Example)> {
    let commands = |listed_first: bool| {
        REGISTRATIONS
            .iter()
            .filter(move |registration| registration.listed_first == listed_first)
            .flat_map(|registration| registration.commands)
    };
    let mut ordered: Vec<&'static AiCommand> = commands(true).collect();
    ordered.sort_by_key(|command| command.name);
    ordered.extend(commands(false));
    let mut examples: Vec<_> = ordered
        .iter()
        .filter_map(|command| Some((command.name, command.examples.first()?)))
        .collect();
    examples.extend(ordered.iter().flat_map(|command| {
        let further = command.examples.iter().skip(1);
        further.map(|example| (command.name, example))
    }));
    examples
}

/// The fields of a criterion of `select_by_criteria`: those of the registered kinds.
pub(super) fn criteria() -> Vec<&'static str> {
    criterion_fields(
        REGISTRATIONS
            .iter()
            .flat_map(|registration| registration.kinds),
    )
}

/// The command to change the field at the JSON Pointer `pointer` of a record of the kind
/// `record` with, e.g. `changeObjectParameters` for `/parameters/height` of a wall; `None` for
/// a field that no command covers, e.g. the name of a Layer. A field below a covered one
/// belongs to its command, and so does one that holds covered fields (`/parameters`), because
/// setting it sets them too.
pub(super) fn command_for_field(record: &RecordKind, pointer: &str) -> Option<&'static str> {
    let field = record.field(pointer)?;
    let covered: Vec<(&'static str, Vec<String>)> = REGISTRATIONS
        .iter()
        .filter(|registration| match record {
            RecordKind::Component(kind) => registration.is_for(kind),
            _ => true,
        })
        .flat_map(|registration| registration.commands)
        .flat_map(|command| {
            command
                .covers
                .paths(record)
                .into_iter()
                .map(|path| (command.name, path.split('.').map(str::to_string).collect()))
        })
        .collect();
    // The field itself or one above it: a command of the kind before a general one. Otherwise
    // the field holds covered ones: the general command before one of the kind.
    covered
        .iter()
        .rev()
        .find(|(_, path)| field.starts_with(path))
        .or_else(|| covered.iter().find(|(_, path)| path.starts_with(&field)))
        .map(|(command, _)| *command)
}
