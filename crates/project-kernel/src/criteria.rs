//! „Nach Kriterien auswählen“: which 3D Objects a list of criteria hits. A criterion is
//! `{field, operator, value}` as in the entries of `cad/criteria.json`; all of a list hold
//! together, an empty list hits every 3D Object. *Suchen & Auswählen*, *Alle gleichen
//! auswählen* and the AI selection of M10 use this one evaluation; it changes nothing.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::cad_attributes::CadAttributeKind;
use crate::component::component_module;
use crate::component::renovation::{self, RENOVATION_STATUS, STATUSES};
use crate::component_kind::ComponentKind;
use crate::connection::wall_connections;
use crate::derivation::wall_layers;
use crate::numerical_interpretation::{resolved_wall_height, round_coordinate};
use crate::plan_area::{NoArea, PlanArea, PlanPart};
use crate::representation::{Object3d, ProjectKernelError, ProjectSnapshot, string_field};

/// One condition on the 3D Objects, as it stands in `cad/criteria.json`.
///
/// - `field`: `type` (the object type, e.g. `wall`), `layer` (`layerRef`), `assembly`
///   (`parameters.assemblyRef`), `buildingMaterial` (`parameters.materialRef` or the
///   Building Material of a layer of the Assembly), `storey` (the Base Storey), `height`
///   and `thickness` (the total thickness), both in metres, `name`, `renovationStatus`
///   (a component without the field is `new`, #319) and `function` (the function of a slab,
///   `parameters.function`: `floor` without one; none for any other object), `windowType`
///   and `doorType` (the Window or Door Type a window or door names in `references.typeRef`,
///   #346; none for any other object), `typeRef` (the Window or Door Type of either, the
///   same value) and `host` (the wall a window or door stands in, `references.hostRef`;
///   none for any other object). The `storey` of a window or door is the Base Storey of
///   its wall. `id` is the ID of the object, in either form (#461): its Main ID and, if
///   it has one, the Branch ID it had before in `branchId`.
/// - `operator`: `is` and `isNot` for every field; `lessThan` and `greaterThan` for
///   `height` and `thickness`; `contains` for `name` and `id`.
/// - `value`: a text for `type`, `storey`, `name`, `id` and `function`; one of `existing`,
///   `demolish` and `new` for `renovationStatus`; an ID for `layer`, `assembly`,
///   `buildingMaterial`, `windowType`, `doorType`, `typeRef` and `host`, or `null` for none (e.g. `assembly is
///   null`: direct thickness);
///   a number for `height` and `thickness`.
///
/// A reference to an entry that does not exist is valid and hits nothing.
///
/// Three more fields, with `is` and `isNot`, tell where a component is (#520). They are for
/// the AI: a Criteria Set of `cad/criteria.json` does not take them ([`PLACE_FIELDS`]).
///
/// - `connectedTo`: the ID of a wall, for the walls connected to it at a corner or a T joint,
///   from either side; or `null` for components without a connection. Here an ID that is no
///   wall of the project is invalid.
/// - `insideArea` and `touchesArea`: an area of the plan, for the components that lie wholly
///   in it or at least touch it, on every Storey; a list of points `[x, y]` in metres, two
///   opposite corners of a rectangle or the corners of a polygon. What counts of a component
///   is [`crate::ComponentModule::plan_parts`]; the edge of the area belongs to it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Criterion {
    pub field: String,
    pub operator: String,
    pub value: Value,
}

/// The fields of a criterion of a Criteria Set, in the order the reasons name them.
pub(crate) const FIELDS: [&str; 15] = [
    "type",
    "layer",
    "assembly",
    "buildingMaterial",
    "storey",
    "height",
    "thickness",
    "name",
    RENOVATION_STATUS,
    "function",
    "windowType",
    "doorType",
    "typeRef",
    "host",
    "id",
];

/// The fields for where a component is (#520), after [`FIELDS`]: only for selecting, not for a
/// Criteria Set.
const PLACE_FIELDS: [&str; 3] = ["connectedTo", "insideArea", "touchesArea"];

/// The fields that every 3D Object has something to compare for, whatever its kind.
const COMMON_FIELDS: [&str; 8] = [
    "type",
    "layer",
    "storey",
    "name",
    RENOVATION_STATUS,
    "id",
    "insideArea",
    "touchesArea",
];

/// The fields of a criterion that make sense for components of `kinds`, each once: those of
/// every component and those the module of a kind names
/// ([`crate::ComponentModule::criteria`]).
pub fn criterion_fields<'k>(
    kinds: impl IntoIterator<Item = &'k ComponentKind>,
) -> Vec<&'static str> {
    let of_kinds: Vec<&str> = kinds
        .into_iter()
        .filter_map(component_module)
        .flat_map(|module| module.criteria())
        .copied()
        .collect();
    FIELDS
        .into_iter()
        .chain(PLACE_FIELDS)
        .filter(|field| COMMON_FIELDS.contains(field) || of_kinds.contains(field))
        .collect()
}

/// The operators of a criterion, in the order the reasons name them.
pub(crate) const OPERATORS: [&str; 5] = ["is", "isNot", "lessThan", "greaterThan", "contains"];

/// Lengths that differ by no more than this are equal (as the kernel rounds coordinates).
/// A height or thickness of a criterion, not plan math, so not `plane::TOLERANCE`.
const LENGTH_TOLERANCE: f64 = 1e-9;

/// The IDs of the 3D Objects of `snapshot` that every one of `criteria` hits, in the order
/// of the snapshot; with `storey`, only those whose Base Storey it is. No criteria hit every
/// 3D Object. It reads the snapshot only: no change, no Undo Step, no Provenance Log entry.
///
/// An invalid criterion (an unknown field or operator, an operator the field does not
/// have, a value of the wrong kind, a `connectedTo` that names no wall) is
/// [`ProjectKernelError::InvalidCriteria`], whose reason names it by its position from 1,
/// never an empty result.
pub fn select_by_criteria(
    snapshot: &ProjectSnapshot,
    criteria: &[Criterion],
    storey: Option<&str>,
) -> Result<Vec<String>, ProjectKernelError> {
    let conditions = criteria
        .iter()
        .enumerate()
        .map(|(index, criterion)| {
            Condition::parse(criterion)
                .and_then(|condition| condition.checked_in(snapshot))
                .map_err(|reason| ProjectKernelError::InvalidCriteria {
                    reason: format!("criterion {}: {reason}", index + 1),
                })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(snapshot
        .objects()
        .iter()
        .filter_map(|object| {
            let properties = Properties::of(snapshot, object);
            let hit = storey.is_none_or(|storey| properties.storey == Some(storey))
                && conditions
                    .iter()
                    .all(|condition| condition.holds(&properties));
            hit.then(|| object.id().to_string())
        })
        .collect())
}

/// What a valid criterion names that has to stand in the project: an entry of a kind of CAD
/// Attribute (`layer`, `assembly`, `buildingMaterial`) or a Storey (`storey`).
pub(crate) enum CriterionReference<'c> {
    CadAttribute(CadAttributeKind, &'c str),
    Storey(&'c str),
    /// A Window or Door Type, whichever of them has the ID.
    OpeningType(&'c str),
}

/// Why `criterion` is invalid, in the words of [`select_by_criteria`] (without its
/// position); else what it names, if anything. Validation checks the criteria of
/// `cad/criteria.json` with it.
pub(crate) fn check_criterion(
    criterion: &Criterion,
) -> Result<Option<CriterionReference<'_>>, String> {
    if !FIELDS.contains(&criterion.field.as_str()) {
        return Err(unknown_field(&criterion.field, FIELDS));
    }
    Condition::parse(criterion)?;
    let Some(id) = criterion.value.as_str() else {
        return Ok(None);
    };
    let attribute = |kind| Some(CriterionReference::CadAttribute(kind, id));
    Ok(match criterion.field.as_str() {
        "layer" => attribute(CadAttributeKind::Layer),
        "assembly" => attribute(CadAttributeKind::Assembly),
        "buildingMaterial" => attribute(CadAttributeKind::BuildingMaterial),
        "windowType" => attribute(CadAttributeKind::WindowType),
        "doorType" => attribute(CadAttributeKind::DoorType),
        "typeRef" => Some(CriterionReference::OpeningType(id)),
        "storey" => Some(CriterionReference::Storey(id)),
        _ => None,
    })
}

/// What a criterion compares of a 3D Object.
struct Properties<'a> {
    snapshot: &'a ProjectSnapshot,
    kind: &'a ComponentKind,
    /// Its record, for what only few criteria ask: its connections and its place in plan.
    json: Option<&'a Value>,
    id: &'a str,
    /// The Branch ID the object had before it got its Main ID.
    branch_id: Option<&'a str>,
    object_type: &'a str,
    layer: Option<&'a str>,
    assembly: Option<&'a str>,
    /// Its own Building Material and those of the layers of its Assembly.
    materials: Vec<String>,
    storey: Option<&'a str>,
    height: Option<f64>,
    thickness: Option<f64>,
    name: Option<&'a str>,
    renovation_status: Option<&'a str>,
    function: Option<&'a str>,
    /// The type a window or door names (#346), by the kind of the object.
    window_type: Option<&'a str>,
    door_type: Option<&'a str>,
    /// The type a window or door names, whichever of them it is.
    type_ref: Option<&'a str>,
    /// The wall a window or door stands in.
    host: Option<&'a str>,
}

impl<'a> Properties<'a> {
    fn of(snapshot: &'a ProjectSnapshot, object: &'a Object3d) -> Self {
        let json = snapshot
            .record(object.record_path())
            .and_then(|record| record.json());
        let parameters = json.and_then(|json| json.get("parameters"));
        let layers = json.and_then(|json| wall_layers(snapshot, json));
        Self {
            snapshot,
            kind: object.kind(),
            json,
            id: object.id(),
            branch_id: json.and_then(|json| string_field(json, "branchId")),
            object_type: object.object_type(),
            layer: json.and_then(|json| string_field(json, "layerRef")),
            assembly: parameters.and_then(|parameters| string_field(parameters, "assemblyRef")),
            materials: layers
                .iter()
                .flatten()
                .filter_map(|layer| layer.material().map(str::to_string))
                .collect(),
            storey: base_storey(snapshot, json),
            height: json.and_then(|json| resolved_wall_height(snapshot, json)),
            thickness: layers
                .map(|layers| round_coordinate(layers.iter().map(|layer| layer.thickness()).sum())),
            name: object.name(),
            renovation_status: json.and_then(renovation::status),
            function: parameters
                .and_then(|parameters| string_field(parameters, "function"))
                .or((object.kind() == &ComponentKind::Slab).then_some("floor")),
            window_type: type_of(json, object, &ComponentKind::Window),
            door_type: type_of(json, object, &ComponentKind::Door),
            type_ref: type_of(json, object, &ComponentKind::Window)
                .or_else(|| type_of(json, object, &ComponentKind::Door)),
            host: host_of(json),
        }
    }

    /// Whether the component is connected to the wall `wall`, or to none with `None`.
    fn connected_to(&self, wall: Option<&str>) -> bool {
        let connections = self
            .json
            .and_then(|json| wall_connections(json).ok())
            .unwrap_or_default();
        match wall {
            Some(wall) => connections.partner_ids().any(|partner| partner == wall),
            None => connections.is_empty(),
        }
    }

    /// Where the component lies in plan; no part for one without a readable place.
    fn plan_parts(&self) -> Vec<PlanPart> {
        self.json
            .zip(component_module(self.kind))
            .map(|(json, module)| module.plan_parts(self.snapshot, json))
            .unwrap_or_default()
    }
}

/// The Base Storey of the record `json`; for a window or door, which has none, that of its
/// wall.
fn base_storey<'a>(snapshot: &'a ProjectSnapshot, json: Option<&'a Value>) -> Option<&'a str> {
    let references = json?.get("references")?;
    string_field(references, "baseStorey").or_else(|| {
        let host = snapshot.first_object(string_field(references, "hostRef")?)?;
        let wall = snapshot.record(host.record_path())?.json()?;
        string_field(wall.get("references")?, "baseStorey")
    })
}

/// The wall `json` names in `references.hostRef`, if it does.
fn host_of(json: Option<&Value>) -> Option<&str> {
    string_field(json?.get("references")?, "hostRef")
}

/// The type the window or door `object` names in `references.typeRef`, if it is of `kind`.
fn type_of<'a>(
    json: Option<&'a Value>,
    object: &Object3d,
    kind: &ComponentKind,
) -> Option<&'a str> {
    (object.kind() == kind)
        .then(|| {
            json?
                .get("references")
                .and_then(|references| string_field(references, "typeRef"))
        })
        .flatten()
}

/// A criterion checked against its field.
enum Condition {
    Text {
        field: TextField,
        operator: TextOperator,
        value: String,
    },
    Reference {
        field: ReferenceField,
        negated: bool,
        value: Option<String>,
    },
    Length {
        field: LengthField,
        operator: LengthOperator,
        value: f64,
    },
    Connected {
        negated: bool,
        /// The wall it is connected to; `None` for none.
        wall: Option<String>,
    },
    Area {
        /// Wholly in the area, not only touching it.
        whole: bool,
        negated: bool,
        area: PlanArea,
    },
}

#[derive(Clone, Copy)]
enum TextField {
    Id,
    Type,
    Storey,
    Name,
    RenovationStatus,
    Function,
}

#[derive(Clone, Copy)]
enum TextOperator {
    Is,
    IsNot,
    Contains,
}

#[derive(Clone, Copy)]
enum ReferenceField {
    Layer,
    Assembly,
    BuildingMaterial,
    WindowType,
    DoorType,
    TypeRef,
    Host,
}

#[derive(Clone, Copy)]
enum LengthField {
    Height,
    Thickness,
}

#[derive(Clone, Copy)]
enum LengthOperator {
    Is,
    IsNot,
    LessThan,
    GreaterThan,
}

impl Condition {
    /// `criterion` as a condition, or why it is invalid.
    fn parse(criterion: &Criterion) -> Result<Self, String> {
        let field = criterion.field.as_str();
        let operator = criterion.operator.as_str();
        if !FIELDS.contains(&field) && !PLACE_FIELDS.contains(&field) {
            return Err(unknown_field(field, FIELDS.into_iter().chain(PLACE_FIELDS)));
        }
        if !OPERATORS.contains(&operator) {
            return Err(format!(
                "unknown operator {}; the operators are {}",
                quoted(operator),
                OPERATORS.join(", ")
            ));
        }
        let operators: &[&str] = match field {
            "name" | "id" => &["is", "isNot", "contains"],
            "height" | "thickness" => &["is", "isNot", "lessThan", "greaterThan"],
            _ => &["is", "isNot"],
        };
        if !operators.contains(&operator) {
            return Err(format!(
                "the field {} has no operator {}; it has {}",
                quoted(field),
                quoted(operator),
                operators.join(", ")
            ));
        }
        let value = &criterion.value;
        let wrong_value = |kind: &str| {
            format!(
                "the value of {} needs to be {kind}, not {value}",
                quoted(field)
            )
        };
        let negated = operator == "isNot";
        let id_or_none = || match value {
            Value::Null => Ok(None),
            Value::String(id) => Ok(Some(id.clone())),
            _ => Err(wrong_value("an ID or null")),
        };
        let reference = |field| {
            Ok(Condition::Reference {
                field,
                negated,
                value: id_or_none()?,
            })
        };
        let area = |whole| match PlanArea::read(value) {
            Ok(area) => Ok(Condition::Area {
                whole,
                negated,
                area,
            }),
            Err(NoArea::NoPoints) => Err(wrong_value(
                "a list of points [x, y] in metres, two opposite corners of a rectangle or the \
                 corners of a polygon",
            )),
            Err(NoArea::Empty) => Err(format!(
                "the area of {} must enclose an area",
                quoted(field)
            )),
            Err(NoArea::CrossesItself) => {
                Err(format!("the area of {} crosses itself", quoted(field)))
            }
        };
        let text = |field| {
            let Value::String(text) = value else {
                return Err(wrong_value("a text"));
            };
            let operator = match operator {
                "is" => TextOperator::Is,
                "isNot" => TextOperator::IsNot,
                _ => TextOperator::Contains,
            };
            Ok(Condition::Text {
                field,
                operator,
                value: text.clone(),
            })
        };
        let length = |field| {
            let Some(number) = value.as_f64() else {
                return Err(wrong_value("a number in metres"));
            };
            let operator = match operator {
                "is" => LengthOperator::Is,
                "isNot" => LengthOperator::IsNot,
                "lessThan" => LengthOperator::LessThan,
                _ => LengthOperator::GreaterThan,
            };
            Ok(Condition::Length {
                field,
                operator,
                value: number,
            })
        };
        match field {
            "type" => text(TextField::Type),
            "storey" => text(TextField::Storey),
            "name" => text(TextField::Name),
            "id" => text(TextField::Id),
            RENOVATION_STATUS => match value.as_str() {
                Some(status) if STATUSES.iter().any(|(known, _)| *known == status) => {
                    text(TextField::RenovationStatus)
                }
                _ => {
                    let names = STATUSES.map(|(status, _)| status);
                    Err(wrong_value(&format!(
                        "{} or {}",
                        names[..names.len() - 1].join(", "),
                        names[names.len() - 1]
                    )))
                }
            },
            "function" => text(TextField::Function),
            "layer" => reference(ReferenceField::Layer),
            "assembly" => reference(ReferenceField::Assembly),
            "buildingMaterial" => reference(ReferenceField::BuildingMaterial),
            "windowType" => reference(ReferenceField::WindowType),
            "doorType" => reference(ReferenceField::DoorType),
            "typeRef" => reference(ReferenceField::TypeRef),
            "host" => reference(ReferenceField::Host),
            "connectedTo" => Ok(Condition::Connected {
                negated,
                wall: id_or_none()?,
            }),
            "insideArea" => area(true),
            "touchesArea" => area(false),
            "height" => length(LengthField::Height),
            _ => length(LengthField::Thickness),
        }
    }

    /// The condition if what it names is in `snapshot`, or why not: `connectedTo` names a wall.
    fn checked_in(self, snapshot: &ProjectSnapshot) -> Result<Self, String> {
        if let Self::Connected { wall: Some(id), .. } = &self {
            let Some(object) = snapshot.first_object(id) else {
                return Err(format!(
                    "there is no component {} to be connected to",
                    quoted(id)
                ));
            };
            if object.kind() != &ComponentKind::Wall {
                return Err(format!(
                    "{} is no wall; only walls are connected to each other",
                    quoted(id)
                ));
            }
        }
        Ok(self)
    }

    /// Whether the 3D Object with `properties` meets the condition. A text, a length or a
    /// place in plan it lacks meets only `isNot`.
    fn holds(&self, properties: &Properties) -> bool {
        match self {
            Condition::Text {
                field,
                operator,
                value,
            } => {
                // The ID is known in two forms; the other fields in one.
                let actual = match field {
                    TextField::Id => [Some(properties.id), properties.branch_id],
                    TextField::Type => [Some(properties.object_type), None],
                    TextField::Storey => [properties.storey, None],
                    TextField::Name => [properties.name, None],
                    TextField::RenovationStatus => [properties.renovation_status, None],
                    TextField::Function => [properties.function, None],
                };
                match operator {
                    TextOperator::Is => actual.contains(&Some(value.as_str())),
                    TextOperator::IsNot => !actual.contains(&Some(value.as_str())),
                    TextOperator::Contains => actual
                        .iter()
                        .flatten()
                        .any(|actual| actual.to_lowercase().contains(&value.to_lowercase())),
                }
            }
            Condition::Reference {
                field,
                negated,
                value,
            } => {
                let hit = match field {
                    ReferenceField::Layer => properties.layer == value.as_deref(),
                    ReferenceField::Assembly => properties.assembly == value.as_deref(),
                    ReferenceField::WindowType => properties.window_type == value.as_deref(),
                    ReferenceField::DoorType => properties.door_type == value.as_deref(),
                    ReferenceField::TypeRef => properties.type_ref == value.as_deref(),
                    ReferenceField::Host => properties.host == value.as_deref(),
                    ReferenceField::BuildingMaterial => match value {
                        None => properties.materials.is_empty(),
                        Some(material) => properties.materials.contains(material),
                    },
                };
                hit != *negated
            }
            Condition::Length {
                field,
                operator,
                value,
            } => {
                let actual = match field {
                    LengthField::Height => properties.height,
                    LengthField::Thickness => properties.thickness,
                };
                let Some(actual) = actual else {
                    return matches!(operator, LengthOperator::IsNot);
                };
                let equal = (actual - value).abs() <= LENGTH_TOLERANCE;
                match operator {
                    LengthOperator::Is => equal,
                    LengthOperator::IsNot => !equal,
                    LengthOperator::LessThan => actual < *value && !equal,
                    LengthOperator::GreaterThan => actual > *value && !equal,
                }
            }
            Condition::Connected { negated, wall } => {
                properties.connected_to(wall.as_deref()) != *negated
            }
            Condition::Area {
                whole,
                negated,
                area,
            } => {
                let parts = properties.plan_parts();
                let hit = if *whole {
                    area.contains(&parts)
                } else {
                    area.touches(&parts)
                };
                hit != *negated
            }
        }
    }
}

/// The reason for the field `field` that is none of `fields`.
fn unknown_field(field: &str, fields: impl IntoIterator<Item = &'static str>) -> String {
    let fields: Vec<&str> = fields.into_iter().collect();
    format!(
        "unknown field {}; the fields are {}",
        quoted(field),
        fields.join(", ")
    )
}

/// `text` in double quotes, as JSON writes it.
fn quoted(text: &str) -> String {
    Value::from(text).to_string()
}
