//! What the UI calls a changed parameter of the Working Changes and the merge (#354, user
//! stories 2 and 8: „Höhe 2.80 → 3.00“, „Layer Wand: gesperrt aus → an“): the label and kind
//! of its field in the kernel's parameter list (ADR 0011), as the Einstellungen show it. The
//! fields of a 3D Object's record outside its list have a label and kind of their own (#375,
//! „Achse“, „Anschluss Ende“); any other path has none and is shown by its path.

use project_kernel::{
    CadAttributeKind, ComponentKind, ParameterDefinition, cad_attribute_parameter_list,
    cad_attribute_record_path, parameter_list, parameter_record_path,
    project_settings_parameter_list, view_override_parameter_list, view_override_record_path,
};

use crate::ParameterKind;

/// Whose parameter a path is, for the list it is looked up in.
#[derive(Debug, Clone, Copy)]
pub(crate) enum ParameterOwner<'a> {
    /// A 3D Object of this kind: its parameter list, by the path of each field.
    Component(&'a ComponentKind),
    /// An entry of a CAD Attribute file by its fields; with `pen` a pen of a Pen Set, by the
    /// columns of its pens.
    CadAttribute { kind: CadAttributeKind, pen: bool },
    /// The Project Settings in `project.json`.
    ProjectSettings,
    /// A View Override (#591).
    ViewOverride,
    /// Anything without a parameter list, e.g. a Storey or a file.
    None,
}

/// The label and kind of the field at `path` of `owner`; `None` for a path that is no field.
pub(crate) fn parameter_name(
    owner: ParameterOwner<'_>,
    path: &str,
) -> Option<(String, ParameterKind)> {
    match (field_definition(owner, path), owner) {
        (Some(definition), _) => {
            let kind = kind_of(&definition.kind);
            Some((definition.label, kind))
        }
        (None, ParameterOwner::Component(_)) => record_field(path),
        (None, _) => None,
    }
}

/// The field at `path` of `owner` in its parameter list; `None` for a path that is in none.
pub(crate) fn field_definition(
    owner: ParameterOwner<'_>,
    path: &str,
) -> Option<ParameterDefinition> {
    match owner {
        ParameterOwner::Component(kind) => {
            let tool = kind.record_text();
            parameter_list(tool)?.into_iter().find(|definition| {
                parameter_record_path(tool, &definition.key).as_deref() == Some(path)
            })
        }
        ParameterOwner::CadAttribute { kind, pen: false } => cad_attribute_parameter_list(kind)
            .into_iter()
            .find(|definition| {
                cad_attribute_record_path(kind, &definition.key).as_deref() == Some(path)
            }),
        ParameterOwner::CadAttribute { kind, pen: true } => cad_attribute_parameter_list(kind)
            .into_iter()
            .find_map(|definition| match definition.kind {
                project_kernel::ParameterKind::Table(columns) => by_key(columns, path),
                _ => None,
            }),
        ParameterOwner::ProjectSettings => by_key(project_settings_parameter_list(), path),
        ParameterOwner::ViewOverride => view_override_parameter_list()
            .into_iter()
            .find(|definition| view_override_record_path(&definition.key).as_deref() == Some(path)),
        ParameterOwner::None => None,
    }
}

/// The label and kind of the field at `path` of a 3D Object's record that is in no parameter
/// list (#375): its name, where it lies (`placement`) and what it is connected to (`references`).
fn record_field(path: &str) -> Option<(String, ParameterKind)> {
    let (label, kind) = match path {
        "name" => ("Name", ParameterKind::Text),
        "role" => ("Rolle", ParameterKind::Text),
        "placement.coordinateFrame" => ("Koordinatensystem", ParameterKind::Text),
        "placement.axis" => ("Achse", ParameterKind::Axis),
        "placement.outline" => ("Umriss", ParameterKind::Outline),
        "placement.walkingLine" => ("Lauflinie", ParameterKind::Axis),
        "references.baseStorey" => ("Geschoss", ParameterKind::Storey),
        "references.hostRef" => ("Host", ParameterKind::Text),
        "parameters.hostPosition" => ("Stelle im Host", ParameterKind::Integer),
        "references.connections" => ("Anschlüsse", ParameterKind::Connections),
        "references.connections.start" => ("Anschluss Anfang", ParameterKind::Connection),
        "references.connections.end" => ("Anschluss Ende", ParameterKind::Connection),
        "references.connections.body" => ("Anschluss Körper", ParameterKind::Connection),
        _ => return None,
    };
    Some((label.to_string(), kind))
}

fn by_key(list: Vec<ParameterDefinition>, key: &str) -> Option<ParameterDefinition> {
    list.into_iter().find(|definition| definition.key == key)
}

/// The kind of a field as the bindings name it.
pub(crate) fn kind_of(kind: &project_kernel::ParameterKind) -> ParameterKind {
    match kind {
        project_kernel::ParameterKind::Length => ParameterKind::Length,
        project_kernel::ParameterKind::Angle => ParameterKind::Angle,
        project_kernel::ParameterKind::Number => ParameterKind::Number,
        project_kernel::ParameterKind::Integer => ParameterKind::Integer,
        project_kernel::ParameterKind::Choice(_) => ParameterKind::Choice,
        project_kernel::ParameterKind::CadAttribute(_) => ParameterKind::CadAttribute,
        project_kernel::ParameterKind::Storey => ParameterKind::Storey,
        project_kernel::ParameterKind::Switch => ParameterKind::Switch,
        project_kernel::ParameterKind::Text => ParameterKind::Text,
        project_kernel::ParameterKind::Color => ParameterKind::Color,
        project_kernel::ParameterKind::Table(_) => ParameterKind::Table,
        project_kernel::ParameterKind::CriterionValue => ParameterKind::CriterionValue,
        project_kernel::ParameterKind::Pen => ParameterKind::Pen,
    }
}
