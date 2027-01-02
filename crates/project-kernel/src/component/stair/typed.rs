//! Typisierte Treppenparameter (#603, like the wall's of ADR 0004): what the geometry, the
//! plan and the scene build a stair from, without reading Project Records: its layout
//! (`layout.rs`) and the parts of its construction with their Building Materials, and the cache
//! key under which its bodies are kept.

use serde_json::Value;

use super::super::cache_inputs::{CacheInput, input_text};
use super::super::component_module;
use super::super::contour::CUT_CONTOUR_LINE_TYPE_REF;
use super::super::opening::typed::material_surface;
use super::fields::{
    BASE_OFFSET, CONSTRUCTION, FORM, GOING_OVERRIDE, HANDRAIL, HANDRAIL_PROFILE, HANDRAIL_SIDE,
    LANDING_LENGTH, PLAN_NUMBERS, RISER_CLOSED, RISER_COUNT_OVERRIDE, RISER_MODE, SPIRAL_ANGLE,
    SPIRAL_TURN, STEP_RULE, STRINGER_SIDE, TARGET_RISER, TOP_OFFSET, WALKING_LINE_SIDE, WIDTH,
    is_on, length_of, material_of, number_of, text_of,
};
use super::handrail::Handrail;
use super::layout::{
    StairForm, StairLayout, StairLayoutError, StairRise, StairShape, WalkingLineSide,
};
use super::parts::{StairPart, parts};
use super::spiral::{SpiralTurn, StairSpiral};
use crate::ai_access::text_without_ai_access;
use crate::component_kind::ComponentKind;
use crate::derivation::{
    DEFAULT_CUT_CONTOUR_PEN, DerivedOutputKind, DerivedOutputMetadata, cut_contour_pen,
    line_type_reference,
};
use crate::numerical_interpretation::round_coordinate;
use crate::plane::Point;
use crate::representation::{ProjectRecord, ProjectSnapshot, Storey, string_field};

/// Typed parameters of a stair whose layout can be made (see [`StairLayout::of`]).
#[derive(Debug, Clone, PartialEq)]
pub struct StairParameters {
    entity_id: String,
    base_storey: String,
    top_storey: String,
    shape: StairShape,
    layout: StairLayout,
    construction: StairConstruction,
    tread: StairTread,
    riser_thickness: Option<f64>,
    landing: StairPlate,
    handrail: Option<StairHandrail>,
    plan_numbers: bool,
    cut_contour_pen: u32,
    cut_contour_line_type: Option<String>,
    metadata: DerivedOutputMetadata,
}

/// What carries the steps of a stair (`parameters.construction`).
#[derive(Debug, Clone, PartialEq)]
pub enum StairConstruction {
    /// Massiv: a waist (Laufplatte) under the steps, its thickness across the slope.
    Solid(StairPlate),
    /// Wangentreppe: stringers beside the steps.
    Stringer(StairStringer),
}

/// A plate of a stair, the waist or a landing: its thickness and its Building Material.
#[derive(Debug, Clone, PartialEq)]
pub struct StairPlate {
    pub thickness: f64,
    pub material: StairMaterial,
}

/// The stringers (Wangen) of a stair, inside its width: their height across the slope and their
/// thickness across the run.
#[derive(Debug, Clone, PartialEq)]
pub struct StairStringer {
    pub sides: StairSides,
    pub height: f64,
    pub thickness: f64,
    pub material: StairMaterial,
}

/// The treads (Trittstufen) of a stair. The nosing (Unterschneidung) is how far a tread
/// reaches over the riser below it, beyond its going. Closed risers have its Building
/// Material too.
#[derive(Debug, Clone, PartialEq)]
pub struct StairTread {
    pub thickness: f64,
    pub nosing: f64,
    pub material: StairMaterial,
}

/// The handrail (Handlauf) of a stair.
#[derive(Debug, Clone, PartialEq)]
pub struct StairHandrail {
    pub sides: StairSides,
    /// Its height above the front edges of the treads.
    pub height: f64,
    /// Its profile; `None` for the standard profile.
    pub profile: Option<String>,
    /// The clear distance between it and the edge of the stair.
    pub wall_offset: f64,
    pub material: StairMaterial,
}

/// The sides of a stair, seen upwards, that have a stringer or a handrail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StairSides {
    Both,
    Left,
    Right,
}

/// The Building Material of a part of a stair and its Surface, `None` where there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StairMaterial {
    pub material: Option<String>,
    pub surface: Option<String>,
}

impl StairSides {
    pub fn has_left(self) -> bool {
        self != Self::Right
    }

    pub fn has_right(self) -> bool {
        self != Self::Left
    }
}

/// Typed stair parameters of every stair whose layout can be made, in the order of the
/// snapshot's 3D Objects. Validity is not required beyond that.
pub fn derive_stair_parameters(snapshot: &ProjectSnapshot) -> Vec<StairParameters> {
    snapshot
        .objects()
        .iter()
        .filter(|object| object.kind() == &ComponentKind::Stair)
        .filter_map(|object| {
            let (record, json) = snapshot.object_record(object)?;
            let inputs = component_module(object.kind())?.cache_inputs(snapshot, json, &[]);
            stair_with_inputs(snapshot, record, json, &inputs)
        })
        .collect()
}

/// The [`derive_stair_parameters`] of the stair with the Project Record `record`, whose JSON is
/// `json`; `None` where its layout cannot be made. `inputs` are those of its cache key.
pub(crate) fn stair_with_inputs(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
    inputs: &[CacheInput],
) -> Option<StairParameters> {
    let input = input_text(&text_without_ai_access(record), inputs);
    stair_parameters(snapshot, string_field(json, "id")?, json, &input)
}

/// The typed parameters of the stair `json` with the ID `entity_id`, derived from the text
/// `input`; `None` where its layout cannot be made.
pub(super) fn stair_parameters(
    snapshot: &ProjectSnapshot,
    entity_id: &str,
    json: &Value,
    input: &str,
) -> Option<StairParameters> {
    let shape = stair_shape(snapshot, json);
    let layout = StairLayout::of(&shape).ok()?;
    let references = json.get("references")?;
    Some(StairParameters {
        entity_id: entity_id.to_string(),
        base_storey: string_field(references, "baseStorey")?.to_string(),
        top_storey: string_field(references, "topStorey")?.to_string(),
        shape,
        layout,
        construction: construction(snapshot, json),
        tread: StairTread {
            thickness: length_of("tread.thickness", json),
            nosing: length_of("tread.nosing", json),
            material: material(snapshot, "tread.materialRef", json),
        },
        riser_thickness: is_on(RISER_CLOSED, json).then(|| length_of("riser.thickness", json)),
        landing: plate(snapshot, "landing", json),
        handrail: is_on(HANDRAIL, json).then(|| StairHandrail {
            sides: sides(HANDRAIL_SIDE, json),
            height: length_of("handrail.height", json),
            profile: text_of(HANDRAIL_PROFILE, json),
            wall_offset: length_of("handrail.wallOffset", json),
            material: material(snapshot, "handrail.materialRef", json),
        }),
        plan_numbers: is_on(PLAN_NUMBERS, json),
        cut_contour_pen: json
            .get("parameters")
            .map_or(DEFAULT_CUT_CONTOUR_PEN, cut_contour_pen),
        cut_contour_line_type: line_type_reference(json, CUT_CONTOUR_LINE_TYPE_REF),
        metadata: DerivedOutputMetadata::new(entity_id, DerivedOutputKind::StairParameters, input),
    })
}

/// The layout of the stair `json`; an error where it cannot be made. A stair without a Storey
/// of the project at its base or its top has no height.
pub(super) fn stair_layout(
    snapshot: &ProjectSnapshot,
    json: &Value,
) -> Result<StairLayout, StairLayoutError> {
    StairLayout::of(&stair_shape(snapshot, json))
}

/// What decides the layout of the stair `json`, with the standard value of each field its record
/// lacks.
fn stair_shape(snapshot: &ProjectSnapshot, json: &Value) -> StairShape {
    let [base, top] = extent(snapshot, json).unwrap_or([f64::NAN; 2]);
    let rise = if text_of(RISER_MODE, json).as_deref() == Some("stepRule") {
        StairRise::StepRule(length_of(STEP_RULE, json))
    } else {
        StairRise::TargetRiser(length_of(TARGET_RISER, json))
    };
    StairShape {
        form: form(json),
        walking_line: walking_line(json).unwrap_or_default(),
        walking_line_side: walking_line_side(json),
        width: length_of(WIDTH, json),
        base,
        top,
        landing_length: number_of(LANDING_LENGTH, json),
        rise,
        riser_count: number_of(RISER_COUNT_OVERRIDE, json).map(|count| count as u32),
        going: number_of(GOING_OVERRIDE, json),
    }
}

/// The form of the stair `json`, a spiral one with how it turns.
pub(super) fn form(json: &Value) -> StairForm {
    match text_of(FORM, json).as_deref() {
        Some("winder") => StairForm::Winder,
        Some("spiral") => StairForm::Spiral(StairSpiral {
            turn: match text_of(SPIRAL_TURN, json).as_deref() {
                Some("right") => SpiralTurn::Right,
                _ => SpiralTurn::Left,
            },
            angle: length_of(SPIRAL_ANGLE, json),
        }),
        _ => StairForm::Landing,
    }
}

/// The heights above the project zero of the base and the top of the stair `json`: its Storeys
/// with their offsets. `None` without one of them in the project.
pub(super) fn extent(snapshot: &ProjectSnapshot, json: &Value) -> Option<[f64; 2]> {
    let height = |storey: &str, offset: &str| {
        let elevation = snapshot
            .first_storey(string_field(json.get("references")?, storey)?)
            .map(Storey::elevation)?;
        Some(round_coordinate(elevation + length_of(offset, json)))
    };
    Some([
        height("baseStorey", BASE_OFFSET)?,
        height("topStorey", TOP_OFFSET)?,
    ])
}

/// The Walking Line of the stair `json` as drawn, `placement.walkingLine`; `None` if it is no
/// list of points `[x, y]`.
pub(crate) fn walking_line(json: &Value) -> Option<Vec<Point>> {
    json.pointer("/placement/walkingLine")?
        .as_array()?
        .iter()
        .map(|point| match point.as_array()?.as_slice() {
            [x, y] => Some([x.as_f64()?, y.as_f64()?]),
            _ => None,
        })
        .collect()
}

fn walking_line_side(json: &Value) -> WalkingLineSide {
    match text_of(WALKING_LINE_SIDE, json).as_deref() {
        Some("left") => WalkingLineSide::Left,
        Some("right") => WalkingLineSide::Right,
        _ => WalkingLineSide::Center,
    }
}

fn construction(snapshot: &ProjectSnapshot, json: &Value) -> StairConstruction {
    if text_of(CONSTRUCTION, json).as_deref() == Some("stringer") {
        StairConstruction::Stringer(StairStringer {
            sides: sides(STRINGER_SIDE, json),
            height: length_of("stringer.height", json),
            thickness: length_of("stringer.thickness", json),
            material: material(snapshot, "stringer.materialRef", json),
        })
    } else {
        StairConstruction::Solid(plate(snapshot, "waist", json))
    }
}

/// The plate `parameters.<part>` of the stair `json`.
fn plate(snapshot: &ProjectSnapshot, part: &str, json: &Value) -> StairPlate {
    StairPlate {
        thickness: length_of(&format!("{part}.thickness"), json),
        material: material(snapshot, &format!("{part}.materialRef"), json),
    }
}

pub(super) fn sides(key: &str, json: &Value) -> StairSides {
    match text_of(key, json).as_deref() {
        Some("left") => StairSides::Left,
        Some("right") => StairSides::Right,
        _ => StairSides::Both,
    }
}

/// Whether a stair with the layout `layout` has a stringer on its left and on its right where
/// `sides` says so: never at the column of a spiral stair.
pub(super) fn stringer_sides(layout: &StairLayout, sides: StairSides) -> [bool; 2] {
    let sides = [sides.has_left(), sides.has_right()];
    layout
        .flight()
        .map_or(sides, |flight| flight.with_stringer(sides))
}

/// The Building Material at the field `key` of the stair `json`, none of a part it does not have
/// as it is built: the cache key names only the others.
fn material(snapshot: &ProjectSnapshot, key: &str, json: &Value) -> StairMaterial {
    let material = material_of(key, json);
    StairMaterial {
        surface: material_surface(snapshot, material.as_deref()),
        material,
    }
}

impl StairParameters {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// ID of the Storey the stair begins on, on which plan and 3D show it.
    pub fn base_storey(&self) -> &str {
        &self.base_storey
    }

    /// ID of the Storey it leads to.
    pub fn top_storey(&self) -> &str {
        &self.top_storey
    }

    /// The width of its runs and landings (metres).
    pub fn width(&self) -> f64 {
        self.shape.width
    }

    /// The Walking Line in plan as drawn, from the Antritt up to the Austritt or, of a spiral
    /// stair, to the centre; how it is built says [`StairLayout::walking_line`].
    pub fn walking_line(&self) -> &[Point] {
        &self.shape.walking_line
    }

    pub fn walking_line_side(&self) -> WalkingLineSide {
        self.shape.walking_line_side
    }

    /// What its layout is made from: its Walking Line, its width, its heights and what decides
    /// its risers.
    pub fn shape(&self) -> &StairShape {
        &self.shape
    }

    /// Its runs, landings and steps with their heights.
    pub fn layout(&self) -> &StairLayout {
        &self.layout
    }

    /// How far its treads and landings reach to the left and to the right of its Walking Line:
    /// like the stair itself ([`StairLayout::edge_distances`]), less its stringers. At the column
    /// of a spiral stair there is none.
    pub fn step_edge_distances(&self) -> [f64; 2] {
        let [left, right] = self.layout.edge_distances();
        match &self.construction {
            StairConstruction::Solid(_) => [left, right],
            StairConstruction::Stringer(stringer) => {
                let less = |has: bool| if has { stringer.thickness } else { 0.0 };
                let [has_left, has_right] = stringer_sides(&self.layout, stringer.sides);
                [left - less(has_left), right - less(has_right)]
            }
        }
    }

    pub fn construction(&self) -> &StairConstruction {
        &self.construction
    }

    pub fn tread(&self) -> &StairTread {
        &self.tread
    }

    /// The thickness of its riser boards (Setzstufen); `None` for open risers.
    pub fn riser_thickness(&self) -> Option<f64> {
        self.riser_thickness
    }

    /// The plate of its landings.
    pub fn landing(&self) -> &StairPlate {
        &self.landing
    }

    /// Its handrail; `None` without one.
    pub fn handrail(&self) -> Option<&StairHandrail> {
        self.handrail.as_ref()
    }

    /// How far to the left of the Walking Line the axis of each rail of its handrail lies, the
    /// left one first; none without a handrail.
    pub fn handrail_axes(&self) -> Vec<f64> {
        self.rails().map_or_else(Vec::new, |rails| rails.across())
    }

    /// Its handrail along its layout; `None` without one.
    pub(super) fn rails(&self) -> Option<Handrail<'_>> {
        self.handrail.as_ref().map(|handrail| Handrail {
            layout: &self.layout,
            nosing: self.tread.nosing,
            sides: handrail.sides,
            height: handrail.height,
            wall_offset: handrail.wall_offset,
        })
    }

    /// Whether the plan shows the numbers of its steps.
    pub fn plan_numbers(&self) -> bool {
        self.plan_numbers
    }

    /// Number of the pen of its lines in plan, like [`crate::SlabParameters::cut_contour_pen`].
    pub fn cut_contour_pen(&self) -> u32 {
        self.cut_contour_pen
    }

    /// ID of the Line Type of its lines in plan, like
    /// [`crate::SlabParameters::cut_contour_line_type`].
    pub fn cut_contour_line_type(&self) -> Option<&str> {
        self.cut_contour_line_type.as_deref()
    }

    /// The parts its body consists of, which touch but never overlap: treads and riser boards,
    /// landings, the waist or the stringers and the handrail (`parts.rs`).
    pub fn parts(&self) -> Vec<StairPart> {
        parts(self)
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}
