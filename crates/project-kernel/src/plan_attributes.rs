//! The CAD Attributes the floor plan is drawn with, as the kernel interprets them: the cut
//! fill of each Building Material, the Hatch Patterns and the pens of the Pen Set. Like
//! [`derive_surfaces`](crate::derive_surfaces) they are forgiving projections: an entry
//! whose values are unreadable is left out, and validation reports it.

use serde_json::Value;

use crate::cad_attributes::CadAttributeKind;
use crate::numerical_interpretation::number_field;
use crate::representation::{ProjectSnapshot, string_field};

/// How the cut areas of a Building Material are drawn in plan: its `cutHatchRef`,
/// `cutForegroundPen` and `cutBackgroundPen`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CutFill {
    material: String,
    hatch_pattern: String,
    foreground_pen: u32,
    background_pen: Option<u32>,
}

impl CutFill {
    /// ID of the Building Material.
    pub fn material(&self) -> &str {
        &self.material
    }

    /// ID of the Hatch Pattern of the cut areas (`cutHatchRef`).
    pub fn hatch_pattern(&self) -> &str {
        &self.hatch_pattern
    }

    /// Number of the pen of the pattern's lines or solid fill (`cutForegroundPen`).
    pub fn foreground_pen(&self) -> u32 {
        self.foreground_pen
    }

    /// Number of the pen that fills behind the pattern (`cutBackgroundPen`); `None` for a
    /// transparent background.
    pub fn background_pen(&self) -> Option<u32> {
        self.background_pen
    }
}

/// The cut fill of every Building Material whose `cutHatchRef` is a string,
/// `cutForegroundPen` a pen number and `cutBackgroundPen` a pen number or `null`, in the
/// order of `cad/building-materials.json`.
pub fn derive_cut_fills(snapshot: &ProjectSnapshot) -> Vec<CutFill> {
    entries_of(snapshot, CadAttributeKind::BuildingMaterial)
        .filter_map(|(id, json)| {
            Some(CutFill {
                material: id.to_string(),
                hatch_pattern: string_field(json, "cutHatchRef")?.to_string(),
                foreground_pen: pen_number(json.get("cutForegroundPen")?)?,
                background_pen: optional_pen_number(json.get("cutBackgroundPen")?)?,
            })
        })
        .collect()
}

/// Whether a Hatch Pattern is a solid fill or made of line families (`kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatchKind {
    /// `solid`: the area is filled with the foreground pen.
    Solid,
    /// `lines`: families of parallel lines in the foreground pen.
    Lines,
}

/// What the spacings of a Hatch Pattern are measured in (`scale`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HatchScale {
    /// `paper`: millimetres on paper; the pattern looks equally dense at every scale.
    Paper,
    /// `model`: metres in the model; the pattern has its true size.
    Model,
}

/// One family of parallel lines of a Hatch Pattern.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HatchLine {
    /// Direction of the lines in degrees, counter-clockwise from the x axis.
    pub angle: f64,
    /// Distance between neighbouring lines, in the pattern's scale.
    pub spacing: f64,
    /// Shift of the lines across their direction, in the pattern's scale.
    pub offset: f64,
}

/// A Hatch Pattern (CAD Attribute in `cad/hatch-patterns.json`) as the floor plan draws
/// it; its own pens serve the 2D hatch tool, a cut area takes those of its Building
/// Material.
#[derive(Debug, Clone, PartialEq)]
pub struct HatchPattern {
    id: String,
    kind: HatchKind,
    lines: Vec<HatchLine>,
    scale: HatchScale,
    opacity: f64,
}

impl HatchPattern {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn kind(&self) -> HatchKind {
        self.kind
    }

    /// The line families; none for a solid fill.
    pub fn lines(&self) -> &[HatchLine] {
        &self.lines
    }

    pub fn scale(&self) -> HatchScale {
        self.scale
    }

    /// Opacity of the foreground from 0 to 100 (Mischschraffur).
    pub fn opacity(&self) -> f64 {
        self.opacity
    }
}

/// Every Hatch Pattern whose values are readable, in the order of the file: `kind` `solid`
/// or `lines` (then `lines` a list of families with numeric `angle`, `spacing` and
/// `offset`), `scale` `paper` or `model` and a numeric `opacity`.
pub fn derive_hatch_patterns(snapshot: &ProjectSnapshot) -> Vec<HatchPattern> {
    entries_of(snapshot, CadAttributeKind::HatchPattern)
        .filter_map(|(id, json)| {
            let kind = match string_field(json, "kind")? {
                "solid" => HatchKind::Solid,
                "lines" => HatchKind::Lines,
                _ => return None,
            };
            let lines = match kind {
                HatchKind::Solid => Vec::new(),
                HatchKind::Lines => json
                    .get("lines")?
                    .as_array()?
                    .iter()
                    .map(|line| {
                        Some(HatchLine {
                            angle: number_field(line, "angle")?,
                            spacing: number_field(line, "spacing")?,
                            offset: number_field(line, "offset")?,
                        })
                    })
                    .collect::<Option<_>>()?,
            };
            let scale = match string_field(json, "scale")? {
                "paper" => HatchScale::Paper,
                "model" => HatchScale::Model,
                _ => return None,
            };
            Some(HatchPattern {
                id: id.to_string(),
                kind,
                lines,
                scale,
                opacity: number_field(json, "opacity")?,
            })
        })
        .collect()
}

/// A pen of the Pen Set: its number, colour and width.
#[derive(Debug, Clone, PartialEq)]
pub struct Pen {
    number: u32,
    color: String,
    width: f64,
}

impl Pen {
    pub fn number(&self) -> u32 {
        self.number
    }

    /// Colour as `#rrggbb`.
    pub fn color(&self) -> &str {
        &self.color
    }

    /// Width in millimetres on paper.
    pub fn width(&self) -> f64 {
        self.width
    }
}

/// The readable pens (a pen number, a `color` string and a numeric `width`) of the Pen Set
/// `pen_set_id` in `cad/pen-sets.json`, in its order: the one a floor plan is drawn with
/// (#185). Without an ID those of the first Pen Set, with an ID that is no Pen Set none.
pub fn derive_pens(snapshot: &ProjectSnapshot, pen_set_id: Option<&str>) -> Vec<Pen> {
    entries_of(snapshot, CadAttributeKind::PenSet)
        .find(|(id, _)| pen_set_id.is_none_or(|chosen| *id == chosen))
        .and_then(|(_, json)| json.get("pens")?.as_array())
        .into_iter()
        .flatten()
        .filter_map(|pen| {
            Some(Pen {
                number: pen_number(pen.get("number")?)?,
                color: string_field(pen, "color")?.to_string(),
                width: number_field(pen, "width")?,
            })
        })
        .collect()
}

/// ID and value of each entry of `kind`, in file order.
fn entries_of(
    snapshot: &ProjectSnapshot,
    kind: CadAttributeKind,
) -> impl Iterator<Item = (&str, &Value)> {
    snapshot
        .cad_attributes()
        .iter()
        .filter(move |entry| entry.kind() == kind)
        .map(|entry| (entry.id(), entry.json()))
}

/// `value` as a pen number, an integer from 1 to 255.
fn pen_number(value: &Value) -> Option<u32> {
    value
        .as_u64()
        .filter(|number| (1..=255).contains(number))
        .and_then(|number| u32::try_from(number).ok())
}

/// `value` as a pen number or `null`: `Some(None)` for `null`, `None` for anything else
/// that is no pen number.
fn optional_pen_number(value: &Value) -> Option<Option<u32>> {
    match value {
        Value::Null => Some(None),
        value => pen_number(value).map(Some),
    }
}
