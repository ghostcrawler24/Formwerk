//! Die Form eines Fensters (#439, M5.1): `parameters.shape`, a rectangle (the standard, also
//! without the field), a segmental arch (Stichbogen) rising by `parameters.archRise` above its
//! springline, a round arch (Rundbogen) rising by half the width, or round (a circle as wide as
//! high). The height of the opening measures to the crown, so the rectangle round it is what
//! the opening covers in its wall: reaching beyond it, touching it and overlapping another
//! opening are checked on that rectangle. Both fields are values of the Window Type (group
//! „Form“, ADR 0015). Read typed as [`OpeningShape`] and, with the size of the opening, as its
//! outline in the wall ([`ShapeOutline`]), which the areas under the arch and the geometry use.
//! The checks of the shape stand here ([`shape_errors`]).

use std::f64::consts::PI;

use serde_json::Value;

use super::fields::{REVEAL_ANGLES, installation_gap};
use crate::ProjectRecord;
use crate::component::window::fields::{
    FRAME_SIDE_KEYS, WINDOW_KIND, division_bars, is_divided, value_of,
};
use crate::numerical_interpretation::round_coordinate;
use crate::object_parameters::{
    ParameterBound, ParameterCondition, ParameterDefinition, ParameterGroup, ParameterKind,
    ParameterOption, ParameterValue,
};
use crate::parameter_schema::SchemaField;
use crate::representation::string_field;
use crate::validation::ValidationDiagnostic;

/// Key of the shape of a window, `parameters.shape`.
pub(in crate::component) const SHAPE: &str = "shape";

/// Key of the rise of a segmental arch above its springline, `parameters.archRise` (metres).
pub(in crate::component) const ARCH_RISE: &str = "archRise";

/// The rise of a new segmental arch while the window names none (metres).
const STANDARD_ARCH_RISE: f64 = 0.2;

/// The code of the Validation Error „Form passt nicht“: a round window not as wide as high, a
/// rise of the arch outside its bounds or too small for the frame, a transom above the
/// springline of the arch.
const SHAPE_INVALID: &str = "shapeInvalid";

/// The code of the Validation Error „Rundfenster ohne Teilung“: a round window is divided.
const SHAPE_WITHOUT_DIVISION: &str = "shapeWithoutDivision";

/// The code of the Validation Error „Laibung nicht für diese Form“: a splayed reveal, head or
/// sill, or a wrapped layer, in an arched or round window (M5.1 allows them only in the
/// rectangle).
const REVEAL_NOT_FOR_SHAPE: &str = "revealNotForShape";

/// Lengths closer than this count as equal (metres), like the coordinates of a record.
const TOLERANCE: f64 = 1e-9;

/// The shape of a window (`parameters.shape`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpeningShape {
    /// `rectangle`, the standard.
    #[default]
    Rectangle,
    /// `segmentalArch` (Stichbogen): an arc rising by `archRise` above the springline.
    SegmentalArch,
    /// `roundArch` (Rundbogen): a half circle, rising by half the width.
    RoundArch,
    /// `round`: a circle, as wide as high.
    Round,
}

/// Each shape with its name in a record and its label in the dialog, in the order of the
/// choice.
const SHAPES: [(OpeningShape, &str, &str); 4] = [
    (OpeningShape::Rectangle, "rectangle", "Rechteck"),
    (OpeningShape::SegmentalArch, "segmentalArch", "Stichbogen"),
    (OpeningShape::RoundArch, "roundArch", "Rundbogen"),
    (OpeningShape::Round, "round", "Rund"),
];

impl OpeningShape {
    /// The shape named so in a record: `rectangle`, `segmentalArch`, `roundArch` or `round`.
    pub fn from_value(value: &str) -> Option<Self> {
        SHAPES
            .iter()
            .find(|(_, name, _)| *name == value)
            .map(|(shape, _, _)| *shape)
    }

    /// The name of the shape in a record.
    pub fn value(self) -> &'static str {
        SHAPES
            .iter()
            .find(|(shape, _, _)| *shape == self)
            .map(|(_, name, _)| *name)
            .expect("every shape stands in the table")
    }

    /// The shape of the window `json` as its values resolve; a rectangle without one and for
    /// a name of no shape (a Validation Error).
    pub(crate) fn of(json: &Value) -> Self {
        match value_of(SHAPE, json) {
            Some(ParameterValue::Text(shape)) => Self::from_value(&shape).unwrap_or_default(),
            _ => Self::Rectangle,
        }
    }
}

/// The fields of the shape, in the group „Form“: the shape and, for a segmental arch, its rise.
pub(in crate::component) fn shape_fields() -> Vec<SchemaField> {
    let parameter = ParameterDefinition::new;
    let rectangle = ParameterValue::Text(OpeningShape::Rectangle.value().to_string());
    vec![
        SchemaField::new(parameter(
            SHAPE,
            "Form",
            ParameterGroup::Shape,
            ParameterKind::Choice(
                SHAPES
                    .iter()
                    .map(|(_, name, label)| ParameterOption::new(name, label))
                    .collect(),
            ),
        ))
        .at("parameters.shape")
        .standard(rectangle),
        SchemaField::new(ParameterDefinition {
            min: Some(ParameterBound {
                value: 0.0,
                inclusive: false,
            }),
            condition: Some(ParameterCondition {
                key: SHAPE.to_string(),
                values: vec![Some(ParameterValue::Text(
                    OpeningShape::SegmentalArch.value().to_string(),
                ))],
                negated: false,
            }),
            ..parameter(
                ARCH_RISE,
                "Stichhöhe",
                ParameterGroup::Shape,
                ParameterKind::Length,
            )
        })
        .at("parameters.archRise")
        .standard(ParameterValue::Number(STANDARD_ARCH_RISE)),
    ]
}

/// How far the arch of the window `json` rises above its springline (metres), `width` wide
/// and `height` high: `archRise` of a segmental arch, half the width of a round arch, as far
/// as the height allows; 0 for a rectangle, half the height for a circle.
pub(crate) fn arch_rise(json: &Value, shape: OpeningShape, width: f64, height: f64) -> f64 {
    match shape {
        OpeningShape::Rectangle => 0.0,
        OpeningShape::SegmentalArch => match value_of(ARCH_RISE, json) {
            Some(ParameterValue::Number(rise)) => rise.clamp(0.0, (width / 2.0).min(height)),
            _ => 0.0,
        },
        OpeningShape::RoundArch => (width / 2.0).min(height),
        OpeningShape::Round => height / 2.0,
    }
}

/// What the curved top of a [`ShapeOutline`] is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlineKind {
    /// No curve: the rectangle itself.
    Rectangle,
    /// Straight sides up to the springline `spring`, the arc through both its ends and the
    /// middle of the top above.
    Arch { spring: f64 },
    /// The largest circle in the rectangle, in its middle.
    Circle,
}

/// The outline of an opening in its wall, or of a part of its window inside it (#439): the
/// rectangle `along` × `up` round it and how its top is curved. `along` runs along the wall,
/// `up` upwards; which point either starts from is the caller's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeOutline {
    along: [f64; 2],
    up: [f64; 2],
    kind: OutlineKind,
}

/// One side of the area of a [`ShapeOutline`] above or below a point along it.
#[derive(Debug, Clone, Copy)]
enum Bound {
    /// A straight line at this height.
    Level(f64),
    /// The upper (`1.0`) or lower (`-1.0`) half of the circle round `centre` of `radius`.
    Circle {
        centre: [f64; 2],
        radius: f64,
        side: f64,
    },
}

impl Bound {
    fn at(self, along: f64) -> f64 {
        match self {
            Self::Level(height) => height,
            Self::Circle {
                centre,
                radius,
                side,
            } => centre[1] + side * half_chord(radius, along - centre[0]),
        }
    }

    /// The area between this bound and the height 0 from `from` to `to` along.
    fn integral(self, from: f64, to: f64) -> f64 {
        match self {
            Self::Level(height) => height * (to - from),
            Self::Circle {
                centre,
                radius,
                side,
            } => {
                // ∫ √(r² − t²) dt = (t √(r² − t²) + r² asin(t / r)) / 2.
                let antiderivative = |t: f64| {
                    let t = t.clamp(-radius, radius);
                    (t * half_chord(radius, t) + radius * radius * (t / radius).asin()) / 2.0
                };
                centre[1] * (to - from)
                    + side * (antiderivative(to - centre[0]) - antiderivative(from - centre[0]))
            }
        }
    }

    /// Where along this bound lies at `height`.
    fn crossings(self, height: f64) -> Vec<f64> {
        match self {
            Self::Level(_) => Vec::new(),
            Self::Circle { centre, radius, .. } => {
                let offset = half_chord(radius, height - centre[1]);
                vec![centre[0] - offset, centre[0] + offset]
            }
        }
    }
}

/// Half the chord of a circle of `radius` at the distance `offset` from its centre; 0 beyond
/// it.
fn half_chord(radius: f64, offset: f64) -> f64 {
    (radius * radius - offset * offset).max(0.0).sqrt()
}

impl ShapeOutline {
    /// The outline of the shape `shape` in the rectangle `along` × `up`, its arch rising by
    /// `rise` (see [`arch_rise`]): an arch flatter than [`TOLERANCE`] is a rectangle.
    pub fn new(shape: OpeningShape, rise: f64, along: [f64; 2], up: [f64; 2]) -> Self {
        let kind = match shape {
            OpeningShape::Rectangle => OutlineKind::Rectangle,
            OpeningShape::SegmentalArch | OpeningShape::RoundArch if rise > TOLERANCE => {
                OutlineKind::Arch {
                    spring: round_coordinate((up[1] - rise).max(up[0])),
                }
            }
            OpeningShape::SegmentalArch | OpeningShape::RoundArch => OutlineKind::Rectangle,
            OpeningShape::Round => OutlineKind::Circle,
        };
        Self { along, up, kind }
    }

    /// From where to where along the outline reaches.
    pub fn along(&self) -> [f64; 2] {
        self.along
    }

    /// From where to where up it reaches: its bottom and the crown of its arch.
    pub fn up(&self) -> [f64; 2] {
        self.up
    }

    pub fn kind(&self) -> OutlineKind {
        self.kind
    }

    /// The circle its curve lies on, its centre (along, up) and radius; `None` for a
    /// rectangle.
    pub fn circle(&self) -> Option<([f64; 2], f64)> {
        let [a0, a1] = self.along;
        let [u0, u1] = self.up;
        let middle = (a0 + a1) / 2.0;
        match self.kind {
            OutlineKind::Rectangle => None,
            OutlineKind::Arch { spring } => {
                let half = (a1 - a0) / 2.0;
                let rise = u1 - spring;
                let radius = (half * half + rise * rise) / (2.0 * rise);
                Some(([middle, u1 - radius], radius))
            }
            OutlineKind::Circle => {
                let radius = (a1 - a0).min(u1 - u0) / 2.0;
                Some(([middle, (u0 + u1) / 2.0], radius))
            }
        }
    }

    /// The outline `widths` inside it, `[top, bottom, start, end]`, the start at the lower
    /// end along: the rectangle smaller by them, an arch through the same springline and the
    /// crown lower by the top width (a rectangle where it rises no more above the springline),
    /// the largest circle in the smaller rectangle.
    pub fn inset(&self, [top, bottom, start, end]: [f64; 4]) -> Self {
        let along = [self.along[0] + start, self.along[1] - end];
        let up = [self.up[0] + bottom, self.up[1] - top];
        let kind = match self.kind {
            OutlineKind::Arch { spring } if up[1] - spring.max(up[0]) > TOLERANCE => {
                OutlineKind::Arch {
                    spring: spring.max(up[0]),
                }
            }
            OutlineKind::Arch { .. } => OutlineKind::Rectangle,
            kind => kind,
        };
        Self { along, up, kind }
    }

    /// The same outline moved by `along` and `up`.
    pub fn moved(&self, along: f64, up: f64) -> Self {
        Self {
            along: self.along.map(|value| value + along),
            up: self.up.map(|value| value + up),
            kind: match self.kind {
                OutlineKind::Arch { spring } => OutlineKind::Arch {
                    spring: spring + up,
                },
                kind => kind,
            },
        }
    }

    /// The area it encloses (square metres).
    pub fn area(&self) -> f64 {
        self.area_within(self.along, self.up)
    }

    /// The area it shares with the rectangle `along` × `up` (square metres).
    pub fn area_within(&self, along: [f64; 2], up: [f64; 2]) -> f64 {
        let ([from, to], [low, high]) = self.extent_and_bounds();
        let [from, to] = [from.max(along[0]), to.min(along[1])];
        if to <= from {
            return 0.0;
        }
        let mut cuts = vec![from, to];
        for bound in [low, high] {
            for height in up {
                cuts.extend(bound.crossings(height));
            }
        }
        cuts.retain(|cut| (from..=to).contains(cut));
        cuts.sort_by(f64::total_cmp);
        cuts.windows(2)
            .map(|pair| {
                let [a, b] = [pair[0], pair[1]];
                let middle = (a + b) / 2.0;
                let ceiling = if high.at(middle) < up[1] {
                    high
                } else {
                    Bound::Level(up[1])
                };
                let floor = if low.at(middle) > up[0] {
                    low
                } else {
                    Bound::Level(up[0])
                };
                if ceiling.at(middle) <= floor.at(middle) {
                    0.0
                } else {
                    ceiling.integral(a, b) - floor.integral(a, b)
                }
            })
            .sum()
    }

    /// From where to where along the outline lies at `height`: the whole rectangle below the
    /// springline of an arch, the chord of the arc or circle above it; `None` where it does
    /// not reach.
    pub fn span_at(&self, height: f64) -> Option<[f64; 2]> {
        let ([from, to], _) = self.extent_and_bounds();
        if height < self.up[0] || height > self.up[1] {
            return None;
        }
        match self.kind {
            OutlineKind::Rectangle => Some(self.along),
            OutlineKind::Arch { spring } if height <= spring => Some(self.along),
            _ => {
                let ([centre_along, centre_up], radius) = self.circle()?;
                let half = half_chord(radius, height - centre_up);
                Some([
                    (centre_along - half).max(from),
                    (centre_along + half).min(to),
                ])
            }
        }
    }

    /// The length of its curve (metres): the arc of an arch, the circumference of a circle; 0
    /// for a rectangle.
    pub fn curve_length(&self) -> f64 {
        let Some(([_, centre_up], radius)) = self.circle() else {
            return 0.0;
        };
        match self.kind {
            OutlineKind::Arch { spring } => {
                // Half the angle the arc spans, seen from its centre: more than a right angle
                // where the centre lies above the springline.
                let half = (self.along[1] - self.along[0]) / 2.0;
                2.0 * radius * half.atan2(spring - centre_up)
            }
            _ => 2.0 * PI * radius,
        }
    }

    /// The extent along the area and its bounds below and above.
    fn extent_and_bounds(&self) -> ([f64; 2], [Bound; 2]) {
        match (self.kind, self.circle()) {
            (OutlineKind::Arch { .. }, Some((centre, radius))) => (
                self.along,
                [
                    Bound::Level(self.up[0]),
                    Bound::Circle {
                        centre,
                        radius,
                        side: 1.0,
                    },
                ],
            ),
            (OutlineKind::Circle, Some((centre, radius))) => (
                [centre[0] - radius, centre[0] + radius],
                [
                    Bound::Circle {
                        centre,
                        radius,
                        side: -1.0,
                    },
                    Bound::Circle {
                        centre,
                        radius,
                        side: 1.0,
                    },
                ],
            ),
            _ => (
                self.along,
                [Bound::Level(self.up[0]), Bound::Level(self.up[1])],
            ),
        }
    }
}

/// The Validation Errors of the shape of the window `json` (`record`), as its values resolve
/// with its type: `shapeInvalid` for a name of no shape, a round window not as wide as high, a
/// segmental arch whose rise is not greater than 0 and at most half the width, an arch higher
/// than the window, an arch of a standard window not rising above the installation gap and the
/// frame at the top, and a transom of the division above the springline of the arch;
/// `shapeWithoutDivision` for a divided round window; `revealNotForShape` for an arched or
/// round window with a splayed reveal, head or sill or a wrapped layer. Nothing for a rectangle.
pub(in crate::component) fn shape_errors(
    record: &ProjectRecord,
    json: &Value,
) -> Vec<ValidationDiagnostic> {
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let mut diagnostics = Vec::new();
    let mut error = |code: &'static str, message: String| {
        diagnostics.push(
            ValidationDiagnostic::error(
                Some(record.relative_path().to_path_buf()),
                format!("window opening {id} {message}"),
            )
            .with_code(code),
        );
    };
    let named = json.pointer("/parameters/shape");
    if let Some(named) = named
        && !named.is_null()
        && named.as_str().and_then(OpeningShape::from_value).is_none()
    {
        error(
            SHAPE_INVALID,
            "shape must be rectangle, segmentalArch, roundArch or round".to_string(),
        );
        return diagnostics;
    }
    let shape = OpeningShape::of(json);
    if shape == OpeningShape::Rectangle {
        return diagnostics;
    }
    let size = ["width", "height"].map(|key| {
        json.pointer(&format!("/parameters/opening/{key}"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    });
    let [width, height] = size;
    // Without a size greater than zero the opening has errors of its own.
    if width <= 0.0 || height <= 0.0 {
        return diagnostics;
    }
    let standard = value_of(WINDOW_KIND, json) != Some(ParameterValue::Text("empty".into()));
    let frame_top = if standard {
        match value_of(&format!("frame.widths.{}", FRAME_SIDE_KEYS[0]), json) {
            Some(ParameterValue::Number(width)) => width,
            _ => 0.0,
        }
    } else {
        0.0
    };
    let gap = installation_gap(json);
    let rise = match shape {
        OpeningShape::SegmentalArch => match value_of(ARCH_RISE, json) {
            Some(ParameterValue::Number(rise)) => rise,
            _ => 0.0,
        },
        OpeningShape::RoundArch => width / 2.0,
        _ => 0.0,
    };
    match shape {
        OpeningShape::Round => {
            if (width - height).abs() > TOLERANCE {
                error(
                    SHAPE_INVALID,
                    format!("shape round must be as wide as high, not {width} × {height}"),
                );
            }
            if is_divided(json) {
                error(
                    SHAPE_WITHOUT_DIVISION,
                    "shape round must not have a division".to_string(),
                );
            }
        }
        OpeningShape::SegmentalArch if rise <= 0.0 || rise > width / 2.0 + TOLERANCE => {
            error(
                SHAPE_INVALID,
                format!(
                    "archRise must be greater than 0 and at most half the width {}",
                    round_coordinate(width / 2.0)
                ),
            );
        }
        _ if rise > height + TOLERANCE => {
            error(
                SHAPE_INVALID,
                format!("archRise {rise} must be at most the height {height}"),
            );
        }
        _ if rise <= gap + frame_top + TOLERANCE => {
            error(
                SHAPE_INVALID,
                format!(
                    "archRise {rise} must be greater than {}, the installation gap and the frame width at the top",
                    round_coordinate(gap + frame_top)
                ),
            );
        }
        _ => {
            // The springline in the frame size, from the bottom of the frame.
            let spring = round_coordinate(height - rise - gap);
            let transoms = if standard && is_divided(json) {
                division_bars(json, "transoms")
            } else {
                Vec::new()
            };
            for (number, [position, bar_width]) in transoms.iter().enumerate() {
                if round_coordinate(position + bar_width / 2.0) > spring {
                    error(
                        SHAPE_INVALID,
                        format!(
                            "division.transoms {} must lie below the springline of the arch at {spring}",
                            number + 1
                        ),
                    );
                }
            }
        }
    }
    let reveal = |key: &str| {
        json.pointer(&format!("/parameters/reveal/{key}"))
            .and_then(Value::as_f64)
            .unwrap_or(0.0)
    };
    let splayed = REVEAL_ANGLES.iter().any(|key| reveal(key) != 0.0);
    let wrapped = json
        .pointer("/parameters/reveal/wrapLayer")
        .is_some_and(|layer| !layer.is_null());
    if splayed || wrapped {
        error(
            REVEAL_NOT_FOR_SHAPE,
            format!(
                "parameters.reveal must be straight or with a rebate only for shape {}",
                shape.value()
            ),
        );
    }
    diagnostics
}
