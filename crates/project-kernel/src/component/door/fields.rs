//! Felder der Tür als Tabelle (#335, like the window's of #331/#333): one entry per field of
//! the door, in the order of its parameter list, with its definition, the path of its value
//! in the record and the value of a new door (a [`SchemaField`]), and how it is read where
//! that is more than at its path. The parameter list, reading, the check of a setting and the
//! standard values of a new door, which the Werkzeug-Voreinstellungen of the tool *Tür* start
//! with, go through it.
//!
//! The rough opening and the installation in the wall are shared with the window
//! (`opening/fields.rs`); the height above the floor of the wall stays
//! `parameters.thresholdHeight`. #335 builds the single-leaf hinged door with a plain leaf and a
//! block frame (Blockzarge): its hinge side and swing side, the leaf's thickness and Building
//! Material, the frame's width in the view, depth and Building Material. #336 adds the double
//! door with the share of its active leaf (Gangflügel), the kind of the leaf (plain, with a
//! glazed cutout, all glass) with the cutout, the undercut (Bodenluft), the handle, the kind of
//! the frame (block or wraparound, Umfassungszarge, as deep as the wall) and the swing symbol.
//! A field applies only where its condition holds and is written only then (the share only to
//! a double door, the cutout only to its leaf, the depth only to a block frame). The clear size
//! (lichtes Maß) and the direction of rotation after DIN are computed, never stored. A field
//! the record of an older door lacks, one with only `opening` and `thresholdHeight`, reads as
//! its standard value: such a door has no handle and no undercut, a new one has both. #444
//! adds the panelled leaf with its panels (rows, columns, stile width, depth).
//!
//! #442 adds the sliding door in front of the wall: `doorKind` `sliding` with its kind
//! (`slidingKind`), its direction (`slideTo`, a side that stays with the door) and the overlap
//! of its leaf. What applies only to it carries the condition `doorKind` is `sliding`; the hinge
//! side, the direction after DIN and the swing symbol the condition that it is not. `doorKind`
//! comes before the sides so that a field is written after the one its condition reads.

use std::sync::LazyLock;

use serde_json::Value;

use super::super::opening::fields::{
    installation_fields, installation_gap, reveal_fields, rough_opening_fields, type_field,
};
use super::super::opening::height::{head_height as head_height_of, height_fields};
use crate::ProjectSnapshot;
use crate::cad_attribute_table::pen;
use crate::cad_attributes::{CadAttributeKind, wall_layer};
use crate::component::opening::typed::{DoorKind, SlidingKind};
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterSetting, ParameterValue,
};
use crate::parameter_schema::{EmptyObjects, InitialValue, ParameterSchema, SchemaField};

/// Width and height of the rough opening of a new door without Werkzeug-Voreinstellungen
/// (metres).
const STANDARD_DOOR_SIZE: [f64; 2] = [1.0, 2.1];

/// Thickness of the leaf of a door without one (metres, 40 mm as decided on 13.10.2026).
const STANDARD_LEAF_THICKNESS: f64 = 0.04;

/// Width in the view (Ansichtsbreite) and depth of the block frame of a door without them
/// (metres).
const STANDARD_DOOR_FRAME: [f64; 2] = [0.05, 0.1];

/// Share of the active leaf (Gangflügel) of a double door without one: two leaves alike.
const STANDARD_ACTIVE_LEAF_SHARE: f64 = 0.5;

/// Where the glazed cutout of a new leaf lies, from the hinge edge of the leaf and from its
/// bottom, and how wide and high it is (metres).
const STANDARD_CUTOUT: [f64; 4] = [0.2, 1.0, 0.4, 0.8];

/// How many rows and columns of panels a panelled leaf has without them (#444).
const STANDARD_PANEL_GRID: [f64; 2] = [2.0, 1.0];

/// The width of the stiles (Friese) round and between the panels of a panelled leaf and the
/// depth of its panels on each face, without them (metres, #444).
const STANDARD_PANELS: [f64; 2] = [0.12, 0.01];

/// The undercut (Bodenluft) of a new door (metres); a door without one has none.
const NEW_UNDERCUT: f64 = 0.01;

/// The opening angle of the swing symbol without one (degrees).
const STANDARD_SWING_ANGLE: f64 = 90.0;

/// The overlap of the leaf of a sliding door without one (metres): how far it covers the
/// rough opening beyond either edge.
const STANDARD_OVERLAP: f64 = 0.05;

/// Key of the kind of the door, `parameters.doorKind`: `single`, `double` or `sliding`.
pub(crate) const DOOR_KIND: &str = "doorKind";

/// The value of `parameters.doorKind` of a sliding door (Schiebetür, #442).
pub(crate) const SLIDING: &str = "sliding";

/// Key of the kind of a sliding door, `parameters.slidingKind`: `surface`, running on the face
/// of the wall on its swing side, or `pocket`, running into its wall (#443).
pub(in crate::component) const SLIDING_KIND: &str = "slidingKind";

/// The value of `parameters.slidingKind` of a sliding door that runs into a pocket inside its
/// wall (Wandtasche, #443).
pub(in crate::component) const POCKET: &str = "pocket";

/// The value of `parameters.slidingKind` of a sliding door that runs on the face of its wall
/// (#442), the standard.
const SURFACE: &str = "surface";

/// Key of the direction of a sliding door, `parameters.slideTo` (Schieberichtung): `left` to
/// the start of the axis of the wall, `right` to its end. A side like the hinge side, so it
/// stays with the door and is no value of its type.
pub(crate) const SLIDE_TO: &str = "slideTo";

/// Key of the overlap of the leaf of a sliding door, `parameters.overlap` (Überdeckung).
pub(in crate::component) const OVERLAP: &str = "overlap";

/// Key of the kind of the leaf, `parameters.leaf.kind`: `plain`, `glazedCutout`, `allGlass` or
/// `panelled` (#444).
pub(in crate::component) const LEAF_KIND: &str = "leaf.kind";

/// The value of `parameters.leaf.kind` of a leaf with panels (Kassetten, #444).
pub(in crate::component) const PANELLED: &str = "panelled";

/// Key of the kind of the frame, `parameters.doorFrame.kind`: `block` or `wraparound`.
pub(in crate::component) const FRAME_KIND: &str = "doorFrame.kind";

/// Key of the hinge side of the door, `parameters.hingeSide` (Bandseite): `left` for the
/// hinge at the edge of the opening nearer the start of the axis of the wall (its left edge,
/// as of the anchor point), `right` for the one nearer its end.
pub(crate) const HINGE_SIDE: &str = "hingeSide";

/// Key of the swing side of the door, `parameters.swingSide` (Aufschlagseite): the side of the
/// wall, `left` or `right` seen from the start of its axis to its end, to which the leaf
/// opens; a sliding door in front of the wall runs on it, one into the wall has none.
pub(crate) const SWING_SIDE: &str = "swingSide";

/// How a field of the door is read from the record `json`.
type Read = fn(&SchemaField, &Value) -> Option<ParameterValue>;

/// One field of the door, an entry of the table.
struct DoorField {
    field: SchemaField,
    /// At its path, else its standard value, unless the field says otherwise.
    read: Read,
    /// Whether the value stands in the record at its path; not for the computed values.
    in_record: bool,
}

impl DoorField {
    fn new(field: SchemaField) -> Self {
        Self {
            field,
            read: |field, json| field.read(json),
            in_record: true,
        }
    }

    /// The same field read by `read`, though it stands in the record.
    fn read_by(mut self, read: Read) -> Self {
        self.read = read;
        self
    }

    /// A value computed by `read` from the others, shown and never written.
    fn computed(field: SchemaField, read: Read) -> Self {
        Self {
            field,
            read,
            in_record: false,
        }
    }
}

/// The fields of the door as a parameter schema, in the order of its parameter list.
pub(crate) fn door_fields() -> &'static ParameterSchema {
    static SCHEMA: LazyLock<ParameterSchema> = LazyLock::new(|| {
        ParameterSchema::new(
            "a door",
            fields().iter().map(|field| field.field.clone()).collect(),
        )
        .with_empty_objects(EmptyObjects::Keep)
    });
    &SCHEMA
}

fn field(key: &str) -> Option<&'static DoorField> {
    fields()
        .iter()
        .find(|field| field.field.definition.key == key)
}

/// Where the value of the door parameter `key` stands in the record, with dots; `None` for a
/// computed value and a key that is no field of the door.
pub(super) fn record_path(key: &str) -> Option<String> {
    field(key)
        .filter(|field| field.in_record)
        .map(|field| field.field.path.join("."))
}

/// The standard value of each parameter of the door in `snapshot`, in the order of its list:
/// on the Layer „Wand“ of the project, else its first.
pub(super) fn standard_values(snapshot: &ProjectSnapshot) -> Vec<ParameterSetting> {
    door_fields().preset_values(snapshot)
}

/// The value of the door parameter `key` in the record `json`, `None` for none and for a key
/// that is no field of the door.
pub(crate) fn value_of(key: &str, json: &Value) -> Option<ParameterValue> {
    let field = field(key)?;
    (field.read)(&field.field, json)
}

/// Writes `setting` into the record `json` of a door at the path of its field, in the objects
/// on the way, which it creates; a computed value, a field whose condition does not hold in
/// `json` (see [`in_field_order`]) and a key that is no field are passed over.
pub(crate) fn write(json: &mut Value, setting: &ParameterSetting) {
    let reads = json.clone();
    write_reading(json, setting, &reads);
}

/// Writes `setting` into the record `json` of a door like [`write`], its condition read from
/// `reads`: the door as its values resolve with its type (#344), so that a field the type
/// switches on can be written at the door.
pub(crate) fn write_reading(json: &mut Value, setting: &ParameterSetting, reads: &Value) {
    let Some(field) = field(&setting.key).filter(|field| field.in_record) else {
        return;
    };
    if let Some(condition) = &field.field.definition.condition
        && !condition.holds(value_of(&condition.key, reads).as_ref())
    {
        return;
    }
    field
        .field
        .write(json, setting.value.as_ref(), EmptyObjects::Keep);
}

/// `settings` in the order of the fields of the door, those of no field at the end: so a field
/// is written after the one its condition reads, e.g. the share of the active leaf after
/// `doorKind`.
pub(crate) fn in_field_order(settings: &[ParameterSetting]) -> Vec<&ParameterSetting> {
    door_fields().in_field_order(settings)
}

/// The fields of the door, in the order of the dialog. The table is built once: every
/// value read of a door goes through it (#496).
fn fields() -> &'static [DoorField] {
    static FIELDS: LazyLock<Vec<DoorField>> = LazyLock::new(field_table);
    &FIELDS
}

/// Builds the table of [`fields`].
fn field_table() -> Vec<DoorField> {
    let parameter = ParameterDefinition::new;
    let greater_than_zero = Some(ParameterBound {
        value: 0.0,
        inclusive: false,
    });
    let only_with = |key: &str, value: &str| {
        Some(ParameterCondition {
            key: key.to_string(),
            values: vec![Some(text(value))],
            negated: false,
        })
    };
    let left = ParameterValue::Text("left".to_string());
    // What applies only to a sliding door (#442), and what only to a door that is none.
    let sliding = only_with(DOOR_KIND, SLIDING);
    let hinged = Some(ParameterCondition {
        key: DOOR_KIND.to_string(),
        values: vec![Some(text(SLIDING))],
        negated: true,
    });
    // What a door that runs into its wall (#443) lacks: it opens to neither side of it.
    let not_into_wall = Some(ParameterCondition {
        key: SLIDING_KIND.to_string(),
        values: vec![Some(text(POCKET))],
        negated: true,
    });
    let [width, height] = STANDARD_DOOR_SIZE;
    let [frame_width, frame_depth] = STANDARD_DOOR_FRAME;
    // A length greater than zero at `parameters.<key>` with its standard value `standard`.
    let length = |key: &str, label: &str, group: ParameterGroup, standard: f64| {
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                min: greater_than_zero,
                ..parameter(key, label, group, ParameterKind::Length)
            })
            .at(&format!("parameters.{key}"))
            .standard(number(standard))
            .initial(InitialValue::Value(number(standard))),
        )
    };
    // The Building Material of a part at `parameters.<key>`, which it may lack.
    let material = |key: &str, label: &str, group: ParameterGroup| {
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                optional: true,
                ..parameter(
                    key,
                    label,
                    group,
                    ParameterKind::CadAttribute(CadAttributeKind::BuildingMaterial),
                )
            })
            .at(&format!("parameters.{key}")),
        )
    };
    // A choice at `parameters.<key>` of `options`, standard the first.
    let choice = |key: &str, label: &str, group: ParameterGroup, options: &[(&str, &str)]| {
        let first = text(options[0].0);
        DoorField::new(
            SchemaField::new(parameter(
                key,
                label,
                group,
                ParameterKind::Choice(
                    options
                        .iter()
                        .map(|(value, label)| ParameterOption::new(value, label))
                        .collect(),
                ),
            ))
            .at(&format!("parameters.{key}"))
            .standard(first.clone())
            .initial(InitialValue::Value(first)),
        )
    };
    // `field`, applying only while `condition` holds.
    let applying = |mut field: DoorField, condition: &Option<ParameterCondition>| {
        field.field.definition.condition = condition.clone();
        field
    };
    // A side, `left` or `right`, at `parameters.<key>`, standard `left`.
    let side = |key: &str, label: &str, options: [&str; 2]| {
        DoorField::new(
            SchemaField::new(parameter(
                key,
                label,
                ParameterGroup::Swing,
                ParameterKind::Choice(vec![
                    ParameterOption::new("left", options[0]),
                    ParameterOption::new("right", options[1]),
                ]),
            ))
            .at(&format!("parameters.{key}"))
            .standard(left.clone())
            .initial(InitialValue::Value(left.clone())),
        )
    };
    // A value computed from the others, read only.
    let computed = |key: &str, label: &str, group: ParameterGroup, kind: ParameterKind, read| {
        DoorField::computed(
            SchemaField::new(ParameterDefinition {
                read_only: true,
                ..parameter(key, label, group, kind)
            }),
            read,
        )
    };

    let mut fields: Vec<DoorField> = rough_opening_fields(width, height)
        .into_iter()
        .map(DoorField::new)
        .collect();
    let [reference, anchor, threshold_height, head_height] =
        height_fields("thresholdHeight", "Schwellenhöhe", 0.0);
    let [gap, inset_reference, inset_offset] = installation_fields();
    fields.push(DoorField::new(gap));
    fields.extend([
        computed(
            "clearWidth",
            "Lichte Breite",
            ParameterGroup::Dimensions,
            ParameterKind::Length,
            |_, json| clear_size(json).map(|[width, _]| number(width)),
        ),
        computed(
            "clearHeight",
            "Lichte Höhe",
            ParameterGroup::Dimensions,
            ParameterKind::Length,
            |_, json| clear_size(json).map(|[_, height]| number(height)),
        ),
        // The height: reference and anchor, the threshold height (anchor at the bottom) and
        // the head height (anchor at the top), see `opening/height.rs`. A new door measures
        // from the top of the slab below it (#348); an older one without a reference from the
        // foot of the wall.
        DoorField::new(reference.initial(InitialValue::Value(ParameterValue::Text(
            "slabTop".to_string(),
        )))),
        DoorField::new(anchor),
        DoorField::new(threshold_height),
        DoorField::new(head_height).read_by(|_, json| head_height_of(json).map(number)),
        // The kind of the door comes first, so that what applies only to a hinged or only to
        // a sliding door is written after it (#442).
        choice(
            DOOR_KIND,
            "Art der Tür",
            ParameterGroup::Leaf,
            &[
                ("single", "Einflügelig"),
                ("double", "Zweiflügelig"),
                (SLIDING, "Schiebetür"),
            ],
        ),
        applying(
            choice(
                SLIDING_KIND,
                "Laufart",
                ParameterGroup::Leaf,
                &[(SURFACE, "Vor der Wand"), (POCKET, "In die Wand")],
            ),
            &sliding,
        ),
        applying(
            side(SLIDE_TO, "Schieberichtung", ["Zum Anfang", "Zum Ende"]),
            &sliding,
        ),
        applying(
            DoorField::new(
                SchemaField::new(ParameterDefinition {
                    min: Some(ParameterBound {
                        value: 0.0,
                        inclusive: true,
                    }),
                    ..parameter(
                        OVERLAP,
                        "Überdeckung",
                        ParameterGroup::Leaf,
                        ParameterKind::Length,
                    )
                })
                .at("parameters.overlap")
                .standard(number(STANDARD_OVERLAP))
                .initial(InitialValue::Value(number(STANDARD_OVERLAP))),
            ),
            &sliding,
        ),
        // The hinge, the direction after DIN and the swing symbol are those of a hinged door.
        applying(side(HINGE_SIDE, "Bandseite", ["Links", "Rechts"]), &hinged),
        applying(
            side(SWING_SIDE, "Aufschlagseite", ["Links", "Rechts"]),
            &not_into_wall,
        ),
        applying(
            computed(
                "handing",
                "Drehrichtung",
                ParameterGroup::Swing,
                ParameterKind::Choice(vec![
                    ParameterOption::new("dinLeft", "DIN links"),
                    ParameterOption::new("dinRight", "DIN rechts"),
                ]),
                |_, json| Some(ParameterValue::Text(handing(json).to_string())),
            ),
            &hinged,
        ),
        DoorField::new(inset_reference),
        DoorField::new(inset_offset),
        // Of the width between the jambs.
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                min: greater_than_zero,
                max: Some(ParameterBound {
                    value: 1.0,
                    inclusive: false,
                }),
                condition: only_with(DOOR_KIND, "double"),
                ..parameter(
                    "activeLeafShare",
                    "Anteil Gangflügel",
                    ParameterGroup::Leaf,
                    ParameterKind::Number,
                )
            })
            .at("parameters.activeLeafShare")
            .standard(number(STANDARD_ACTIVE_LEAF_SHARE))
            .initial(InitialValue::Value(number(STANDARD_ACTIVE_LEAF_SHARE))),
        ),
        choice(
            LEAF_KIND,
            "Blattart",
            ParameterGroup::Leaf,
            &[
                ("plain", "Glatt"),
                ("glazedCutout", "Mit Glasausschnitt"),
                ("allGlass", "Ganzglas"),
                (PANELLED, "Kassetten"),
            ],
        ),
        length(
            "leaf.thickness",
            "Blattdicke",
            ParameterGroup::Leaf,
            STANDARD_LEAF_THICKNESS,
        ),
        material(
            "leaf.materialRef",
            "Baustoff Türblatt",
            ParameterGroup::Leaf,
        ),
    ]);
    let glazed_cutout = only_with(LEAF_KIND, "glazedCutout");
    let [cutout_x, cutout_y, cutout_width, cutout_height] = STANDARD_CUTOUT;
    // Where the cutout lies, from the hinge edge or the bottom of its leaf, without bounds:
    // the check of the cutout keeps it inside the leaf.
    let place = |key: &str, label: &str, standard: f64| {
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                condition: glazed_cutout.clone(),
                ..parameter(key, label, ParameterGroup::Leaf, ParameterKind::Length)
            })
            .at(&format!("parameters.{key}"))
            .standard(number(standard))
            .initial(InitialValue::Value(number(standard))),
        )
    };
    let panelled = only_with(LEAF_KIND, PANELLED);
    let [rows, columns] = STANDARD_PANEL_GRID;
    let [stile_width, panel_depth] = STANDARD_PANELS;
    // How many rows or columns of panels a panelled leaf has, a whole number from 1 (#444).
    let count = |key: &str, label: &str, standard: f64| {
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                min: Some(ParameterBound {
                    value: 1.0,
                    inclusive: true,
                }),
                condition: panelled.clone(),
                ..parameter(key, label, ParameterGroup::Leaf, ParameterKind::Integer)
            })
            .at(&format!("parameters.{key}"))
            .standard(number(standard))
            .initial(InitialValue::Value(number(standard))),
        )
    };
    fields.extend([
        place("leaf.cutout.x", "Ausschnitt ab Bandkante", cutout_x),
        place("leaf.cutout.y", "Ausschnitt ab Blattunterkante", cutout_y),
        applying(
            length(
                "leaf.cutout.width",
                "Breite Ausschnitt",
                ParameterGroup::Leaf,
                cutout_width,
            ),
            &glazed_cutout,
        ),
        applying(
            length(
                "leaf.cutout.height",
                "Höhe Ausschnitt",
                ParameterGroup::Leaf,
                cutout_height,
            ),
            &glazed_cutout,
        ),
        applying(
            material(
                "leaf.cutout.glazing",
                "Verglasung Ausschnitt",
                ParameterGroup::Leaf,
            ),
            &glazed_cutout,
        ),
        // The panels of a panelled leaf (#444): their rows and columns, the stiles round and
        // between them, their depth on each face; checked in `panels.rs`.
        count("leaf.panels.rows", "Kassettenzeilen", rows),
        count("leaf.panels.columns", "Kassettenspalten", columns),
        applying(
            length(
                "leaf.panels.stileWidth",
                "Friesbreite",
                ParameterGroup::Leaf,
                stile_width,
            ),
            &panelled,
        ),
        applying(
            length(
                "leaf.panels.depth",
                "Kassettentiefe",
                ParameterGroup::Leaf,
                panel_depth,
            ),
            &panelled,
        ),
        // A door without one has none, a new door 1 cm.
        DoorField::new(
            SchemaField::new(ParameterDefinition {
                min: Some(ParameterBound {
                    value: 0.0,
                    inclusive: true,
                }),
                ..parameter(
                    "undercut",
                    "Bodenluft",
                    ParameterGroup::Leaf,
                    ParameterKind::Length,
                )
            })
            .at("parameters.undercut")
            .standard(number(0.0))
            .initial(InitialValue::Value(number(NEW_UNDERCUT))),
        ),
        // A door without one has none, a new door one.
        DoorField::new(
            SchemaField::new(parameter(
                "handle",
                "Griff",
                ParameterGroup::Leaf,
                ParameterKind::Switch,
            ))
            .at("parameters.handle")
            .standard(ParameterValue::Switch(false))
            .initial(InitialValue::Value(ParameterValue::Switch(true))),
        ),
        choice(
            FRAME_KIND,
            "Zargenart",
            ParameterGroup::DoorFrame,
            &[("block", "Blockzarge"), ("wraparound", "Umfassungszarge")],
        ),
        length(
            "doorFrame.width",
            "Ansichtsbreite",
            ParameterGroup::DoorFrame,
            frame_width,
        ),
        // A wraparound frame is as deep as the wall.
        applying(
            length(
                "doorFrame.depth",
                "Zargentiefe",
                ParameterGroup::DoorFrame,
                frame_depth,
            ),
            &only_with(FRAME_KIND, "block"),
        ),
        material(
            "doorFrame.materialRef",
            "Baustoff Zarge",
            ParameterGroup::DoorFrame,
        ),
        applying(
            DoorField::new(
                SchemaField::new(ParameterDefinition {
                    min: greater_than_zero,
                    max: Some(ParameterBound {
                        value: 180.0,
                        inclusive: true,
                    }),
                    ..parameter(
                        "swingSymbol.angle",
                        "Öffnungswinkel",
                        ParameterGroup::Swing,
                        ParameterKind::Angle,
                    )
                })
                .at("parameters.swingSymbol.angle")
                .standard(number(STANDARD_SWING_ANGLE))
                .initial(InitialValue::Value(number(STANDARD_SWING_ANGLE))),
            ),
            &hinged,
        ),
        applying(
            choice(
                "swingSymbol.arc",
                "Aufschlagbogen",
                ParameterGroup::Swing,
                &[
                    ("solid", "Voll"),
                    ("dashed", "Gestrichelt"),
                    ("none", "Aus"),
                ],
            ),
            &hinged,
        ),
        // Without one the pen of the contour of the wall.
        applying(
            DoorField::new(
                SchemaField::new(ParameterDefinition {
                    group: ParameterGroup::Swing,
                    optional: true,
                    ..pen("swingSymbol.pen", "Stift des Symbols")
                })
                .at("parameters.swingSymbol.pen"),
            ),
            &hinged,
        ),
    ]);
    fields.extend(reveal_fields().into_iter().map(DoorField::new));
    fields.push(DoorField::new(
        SchemaField::new(parameter(
            "layerRef",
            "Layer",
            ParameterGroup::Display,
            ParameterKind::CadAttribute(CadAttributeKind::Layer),
        ))
        .initial(InitialValue::FromProject(|snapshot, _| {
            wall_layer(snapshot).map(ParameterValue::Text)
        })),
    ));
    fields.push(DoorField::new(type_field(CadAttributeKind::DoorType)));
    fields
}

/// The kind of the door `value` of `parameters.doorKind` names: single without one or for
/// another value, like its standard.
pub(crate) fn door_kind_of(value: Option<&ParameterValue>) -> DoorKind {
    match value {
        Some(ParameterValue::Text(kind)) if kind == "double" => DoorKind::Double,
        Some(ParameterValue::Text(kind)) if kind == SLIDING => DoorKind::Sliding,
        _ => DoorKind::Single,
    }
}

/// The kind of the door `json` (`doorKind`), see [`door_kind_of`].
pub(crate) fn door_kind(json: &Value) -> DoorKind {
    door_kind_of(value_of(DOOR_KIND, json).as_ref())
}

/// How the door `json` slides (`slidingKind`): on the face of its wall without a value or for
/// another one; `None` for a door that does not slide.
pub(in crate::component) fn sliding_kind(json: &Value) -> Option<SlidingKind> {
    (door_kind(json) == DoorKind::Sliding).then(|| match value_of(SLIDING_KIND, json) {
        Some(ParameterValue::Text(kind)) if kind == POCKET => SlidingKind::Pocket,
        _ => SlidingKind::Surface,
    })
}

/// The side `key` (`hingeSide` or `swingSide`) of the door `json`: `left` or `right`, `left`
/// without one or for another value.
pub(in crate::component) fn side_of(key: &str, json: &Value) -> &'static str {
    match value_of(key, json) {
        Some(ParameterValue::Text(side)) if side == "right" => "right",
        _ => "left",
    }
}

/// The direction of rotation of the door `json` after DIN (Drehrichtung, seen from its swing
/// side): `dinLeft` with the hinge on the left of whoever stands on the swing side, else
/// `dinRight`. Seen from the left face of the wall its start lies on the right, seen from the
/// right face on the left; so a door is DIN links where its hinge side and its swing side
/// differ.
pub(in crate::component) fn handing(json: &Value) -> &'static str {
    if side_of(HINGE_SIDE, json) == side_of(SWING_SIDE, json) {
        "dinRight"
    } else {
        "dinLeft"
    }
}

/// The clear size (lichtes Maß) of the door `json`, width and height: the rough opening less
/// the installation gap and the frame on either side, and less them at the head (a door has
/// no frame at its threshold), of a block frame and of a wraparound one alike, which lies in
/// the opening with the same width in the view; of a double door the width of its active leaf
/// (see [`leaf_widths`]); rounded to 1e-9 m; `None` without a rough opening.
pub(in crate::component) fn clear_size(json: &Value) -> Option<[f64; 2]> {
    let [between, height] = between_frames(json)?;
    let width = leaf_widths(json)
        .and_then(|widths| widths.first().copied())
        .unwrap_or(between);
    Some([width, height])
}

/// The width between the jambs of the frame and the height from the threshold to the head of
/// the frame of the door `json`, rounded to 1e-9 m; `None` without a rough opening.
fn between_frames(json: &Value) -> Option<[f64; 2]> {
    let opening = json.get("parameters")?.get("opening")?;
    let rough = |key: &str| opening.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let frame = match value_of("doorFrame.width", json) {
        Some(ParameterValue::Number(width)) => width,
        _ => STANDARD_DOOR_FRAME[0],
    };
    let border = installation_gap(json) + frame;
    Some([
        round_coordinate(rough("width") - 2.0 * border),
        round_coordinate(rough("height") - border),
    ])
}

/// The widths of the leaves of the door `json` between the jambs (metres, rounded to 1e-9 m):
/// one of a single door; of a double door the active leaf (Gangflügel) with its share of the
/// width, then the standing leaf (Standflügel) with the rest. `None` without a rough opening.
pub(in crate::component) fn leaf_widths(json: &Value) -> Option<Vec<f64>> {
    let [between, _] = between_frames(json)?;
    if value_of(DOOR_KIND, json) != Some(text("double")) {
        return Some(vec![between]);
    }
    let active = round_coordinate(between * length_of("activeLeafShare", json));
    Some(vec![active, round_coordinate(between - active)])
}

/// The height of the leaves of the door `json`: from the undercut above the threshold to the
/// head of the frame (metres, rounded to 1e-9 m); `None` without a rough opening.
pub(in crate::component) fn leaf_height(json: &Value) -> Option<f64> {
    let [_, height] = between_frames(json)?;
    Some(round_coordinate(height - length_of("undercut", json)))
}

/// The length of the door `json` at the field `key`: its value, else 0.
pub(in crate::component) fn length_of(key: &str, json: &Value) -> f64 {
    match value_of(key, json) {
        Some(ParameterValue::Number(length)) => length,
        _ => 0.0,
    }
}

/// The Building Material of the door `json` at the field `key`, `None` without one.
pub(in crate::component) fn material_of(key: &str, json: &Value) -> Option<String> {
    match value_of(key, json) {
        Some(ParameterValue::Text(material)) => Some(material),
        _ => None,
    }
}

/// The Building Materials of the parts of the door `json`, leaf, glazing of its cutout, then
/// frame, for its cache key.
pub(super) fn materials(json: &Value) -> Vec<String> {
    let cutout = value_of(LEAF_KIND, json) == Some(text("glazedCutout"));
    [
        material_of("leaf.materialRef", json),
        material_of("leaf.cutout.glazing", json).filter(|_| cutout),
        material_of("doorFrame.materialRef", json),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What the record `json` of a door holds outside the bounds of its fields, as the end of a
/// message after the door, e.g. `leaf.thickness must be greater than zero`: each number that
/// stands in the record at the path of a field with bounds, in the order of the fields (the
/// rough opening has its own messages); then a glazed cutout greater than zero that does not
/// lie inside each leaf, away from all its edges (of a double door the narrower one counts).
pub(in crate::component) fn bound_errors(json: &Value) -> Vec<String> {
    let mut errors = field_bound_errors(json);
    if value_of(LEAF_KIND, json) != Some(text("glazedCutout")) {
        return errors;
    }
    let [x, y, width, height] =
        ["x", "y", "width", "height"].map(|key| length_of(&format!("leaf.cutout.{key}"), json));
    let (Some(widths), Some(leaf_height)) = (leaf_widths(json), leaf_height(json)) else {
        return errors;
    };
    let leaf_width = widths.into_iter().fold(f64::INFINITY, f64::min);
    if width > 0.0
        && height > 0.0
        && !(x > 0.0 && y > 0.0 && x + width < leaf_width && y + height < leaf_height)
    {
        errors.push(format!(
            "leaf.cutout must lie inside the leaf {leaf_width} × {leaf_height}"
        ));
    }
    errors
}

/// Each number of the record `json` of a door at the path of a field with bounds outside
/// them, in the order of the fields, the rough opening left out.
fn field_bound_errors(json: &Value) -> Vec<String> {
    let mut errors = Vec::new();
    for field in fields() {
        let definition = &field.field.definition;
        if !field.in_record
            || ["width", "height"].contains(&definition.key.as_str())
            || (definition.min.is_none() && definition.max.is_none())
        {
            continue;
        }
        if let Some(number) = field
            .field
            .path
            .iter()
            .try_fold(json, |json, key| json.get(key))
            .and_then(Value::as_f64)
            && !definition.allows(number)
        {
            errors.push(format!(
                "{} must be {}",
                definition.key,
                definition.bounds_text()
            ));
        }
    }
    errors
}

fn number(value: f64) -> ParameterValue {
    ParameterValue::Number(value)
}

fn text(text: &str) -> ParameterValue {
    ParameterValue::Text(text.to_string())
}
