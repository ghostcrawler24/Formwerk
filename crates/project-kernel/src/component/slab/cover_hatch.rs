//! Die Deckschraffur der Decke (#320): `parameters.coverHatchRef` (a Hatch Pattern used with
//! `cover`), `coverForegroundPen`, `coverBackgroundPen` and `coverHatchOrientation`. The
//! orientation is `global` (the standard: at the project origin along x), `element` (from the
//! first corner of the outline along its first edge, y to the left of it) or `distorted`:
//! `parameters.coverHatchFrame` holds three points `[origin, point of the pattern's x,
//! point of the pattern's y]`, e.g. two edges of a slanted room that meet in a corner, so
//! that parquet lies right in it. The axes run to the points and are 1 long, so the pattern
//! shears but keeps its size. Cut-outs (#307) are cut out of the hatch by the scene.

use serde_json::{Value, json};

use super::outline::{OutlinePoint, slab_outline};
use crate::ProjectRecord;
use crate::ProjectSnapshot;
use crate::cad_attributes::CadAttributeKind;
use crate::cad_validation::{not_used_with, pen_number, resolves};
use crate::hatch_orientation::{HatchFrame, HatchOrientation};
use crate::plane::Point;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// Key of the orientation among the slab's parameters.
pub(super) const ORIENTATION: &str = "coverHatchOrientation";

/// Key of the three points of a distorted orientation, `parameters.coverHatchFrame`.
pub(super) const FRAME: &str = "coverHatchFrame";

/// Pen of the pattern without `coverForegroundPen`.
pub(super) const STANDARD_FOREGROUND_PEN: u32 = 1;

/// How the cover hatch of a slab is aligned in plan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CoverHatchOrientation {
    /// At the project origin along the project's x (`global`).
    #[default]
    Global,
    /// At the first corner of the outline along its first edge (`element`).
    Element,
    /// At three points of the record (`distorted`).
    Distorted,
}

impl CoverHatchOrientation {
    /// All, in the order of the parameter list.
    pub const ALL: [Self; 3] = [Self::Global, Self::Element, Self::Distorted];

    /// The value in the record.
    pub fn key(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Element => "element",
            Self::Distorted => "distorted",
        }
    }

    /// Label in the parameter list.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Global => "Global",
            Self::Element => "Am Element",
            Self::Distorted => "Verzerrt",
        }
    }

    fn of_key(key: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|orientation| orientation.key() == key)
    }
}

/// The cover hatch of a slab: its Hatch Pattern, its pens and where the pattern lies.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverHatch {
    hatch_pattern: String,
    foreground_pen: u32,
    background_pen: Option<u32>,
    orientation: CoverHatchOrientation,
    frame: HatchFrame,
}

impl CoverHatch {
    /// ID of the Hatch Pattern (`coverHatchRef`); it may not exist, validation reports that.
    pub fn hatch_pattern(&self) -> &str {
        &self.hatch_pattern
    }

    /// Number of the pen of the pattern's lines or solid fill (`coverForegroundPen`, 1
    /// without one).
    pub fn foreground_pen(&self) -> u32 {
        self.foreground_pen
    }

    /// Number of the pen that fills behind the pattern; `None` for a transparent background.
    pub fn background_pen(&self) -> Option<u32> {
        self.background_pen
    }

    /// How the pattern is aligned (`coverHatchOrientation`); a distorted one without readable
    /// points counts as global.
    pub fn orientation(&self) -> CoverHatchOrientation {
        self.orientation
    }

    /// Where the pattern lies in plan: its origin and axes in project coordinates.
    pub fn frame(&self) -> &HatchFrame {
        &self.frame
    }
}

/// The cover hatch of the slab `json` with the outline `outline`; `None` without a
/// `parameters.coverHatchRef`. The pens fall back to pen 1 and a transparent background, an
/// orientation that is none of the three to `global`.
pub(super) fn read_cover_hatch(json: &Value, outline: &[OutlinePoint]) -> Option<CoverHatch> {
    let parameters = json.get("parameters")?;
    let hatch_pattern = string_field(parameters, "coverHatchRef")?.to_string();
    let requested = string_field(parameters, ORIENTATION)
        .and_then(CoverHatchOrientation::of_key)
        .unwrap_or_default();
    let (orientation, frame) = match requested {
        CoverHatchOrientation::Element => (requested, element_frame(outline)),
        CoverHatchOrientation::Distorted => match distorted_points(json) {
            Some(frame) => (requested, frame),
            None => (CoverHatchOrientation::Global, HatchFrame::GLOBAL),
        },
        CoverHatchOrientation::Global => (requested, HatchFrame::GLOBAL),
    };
    Some(CoverHatch {
        hatch_pattern,
        foreground_pen: parameters
            .get("coverForegroundPen")
            .and_then(pen_number)
            .map_or(STANDARD_FOREGROUND_PEN, |pen| pen as u32),
        background_pen: parameters
            .get("coverBackgroundPen")
            .and_then(pen_number)
            .map(|pen| pen as u32),
        orientation,
        frame,
    })
}

/// From the first corner along the first edge (for an arc along its chord).
fn element_frame(outline: &[OutlinePoint]) -> HatchFrame {
    match outline {
        [first, second, ..] => HatchFrame::of(HatchOrientation::Element, first.point, second.point),
        _ => HatchFrame::GLOBAL,
    }
}

/// The three points `coverHatchFrame` of the record, if it has exactly three of two numbers.
fn frame_points(json: &Value) -> Option<[Point; 3]> {
    let points = json.pointer(&format!("/parameters/{FRAME}"))?.as_array()?;
    let point = |value: &Value| -> Option<Point> {
        let [x, y] = value.as_array()?.as_slice() else {
            return None;
        };
        Some([x.as_f64()?, y.as_f64()?])
    };
    match points.as_slice() {
        [origin, x, y] => Some([point(origin)?, point(x)?, point(y)?]),
        _ => None,
    }
}

/// The frame of the points of the record; `None` without three readable points, with a point
/// on the origin or with three on a line.
fn distorted_points(json: &Value) -> Option<HatchFrame> {
    const EPSILON: f64 = 1e-9;
    let [origin, x, y] = frame_points(json)?;
    let unit = |to: Point| {
        let along = [to[0] - origin[0], to[1] - origin[1]];
        let length = along[0].hypot(along[1]);
        (length > EPSILON).then(|| [along[0] / length, along[1] / length])
    };
    let (x_axis, y_axis) = (unit(x)?, unit(y)?);
    let cross = x_axis[0] * y_axis[1] - x_axis[1] * y_axis[0];
    (cross.abs() > EPSILON).then_some(HatchFrame {
        origin,
        x_axis,
        y_axis,
    })
}

/// Called after the orientation of the slab `json` was written: `distorted` without usable
/// points takes the first corner, the next one and the last one of the outline as its points,
/// so that it holds two edges of the room; any other orientation removes the points.
pub(super) fn after_orientation_written(json: &mut Value, orientation: Option<&str>) {
    let distorted = orientation == Some(CoverHatchOrientation::Distorted.key());
    let has_points = distorted_points(json).is_some();
    let outline = slab_outline(json).unwrap_or_default();
    let Some(parameters) = json.get_mut("parameters").and_then(Value::as_object_mut) else {
        return;
    };
    if !distorted {
        parameters.shift_remove(FRAME);
        return;
    }
    if has_points {
        return;
    }
    if let (Some(first), Some(second), Some(last)) =
        (outline.first(), outline.get(1), outline.last())
    {
        parameters.insert(
            FRAME.to_string(),
            json!([first.point, second.point, last.point]),
        );
    }
}

/// Checks the cover hatch of the slab `json`: the Hatch Pattern exists and is one used with
/// `cover`, the pens are pen numbers, the orientation is one of the three and a distorted one
/// has three points not on a line.
pub(super) fn validate_cover_hatch(
    record: &ProjectRecord,
    json: &Value,
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    let Some(parameters) = json.get("parameters") else {
        return;
    };
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let mut error = |message: String| {
        diagnostics.push(ValidationDiagnostic::error(
            Some(record.relative_path().to_path_buf()),
            format!("slab {id} {message}"),
        ));
    };
    let kind = CadAttributeKind::HatchPattern;
    if let Some(target) = parameters.get("coverHatchRef") {
        match target.as_str() {
            Some(target) if !resolves(snapshot, target, kind) => error(format!(
                "parameters.coverHatchRef references missing {} {target}",
                kind.label()
            )),
            Some(target) => {
                if let Some(message) = not_used_with(snapshot, target, kind, "cover") {
                    error(format!("parameters.coverHatchRef {message}"));
                }
            }
            None => error("parameters.coverHatchRef must be the ID of a Hatch Pattern".to_string()),
        }
    }
    if parameters
        .get("coverForegroundPen")
        .is_some_and(|pen| pen_number(pen).is_none())
    {
        error("parameters.coverForegroundPen must be a pen number".to_string());
    }
    if parameters
        .get("coverBackgroundPen")
        .is_some_and(|pen| !pen.is_null() && pen_number(pen).is_none())
    {
        error("parameters.coverBackgroundPen must be a pen number or null".to_string());
    }
    if let Some(value) = parameters.get(ORIENTATION) {
        match value.as_str().and_then(CoverHatchOrientation::of_key) {
            None => error(format!(
                "parameters.{ORIENTATION} must be global, element or distorted"
            )),
            Some(CoverHatchOrientation::Distorted) if distorted_points(json).is_none() => {
                error(format!(
                    "parameters.{ORIENTATION} distorted needs parameters.{FRAME}, three points not on a line"
                ));
            }
            Some(_) => {}
        }
    }
}
