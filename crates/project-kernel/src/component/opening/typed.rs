//! Typisierte Öffnungsparameter (#331, like the wall's of ADR 0004): what the geometry and
//! the scene build a window or a door from, without reading Project Records, with the cache
//! key under which its bodies are kept. The wall carries the openings it hosts
//! ([`crate::WallParameters::openings`]), so that its body has their holes and its cache key
//! follows them.

use serde_json::Value;

use super::OpeningPlacement;
use crate::component::component_module;
use crate::component_kind::ComponentKind;
use crate::derivation::{DerivedOutputKind, DerivedOutputMetadata, met_derivation_input};
use crate::numerical_interpretation::{number_field, round_coordinate, wall_axis, wall_axis_arc};
use crate::representation::{ProjectSnapshot, object_host_reference, string_field};
use crate::validation::ValidationSeverity;

/// Which kind of opening: a window or a door, both hosted by a wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpeningKind {
    Window,
    Door,
}

/// A side of a wall, seen from the start of its axis to its end: its left or its right face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WallSide {
    Left,
    Right,
}

impl WallSide {
    /// The side named `left` or `right` in a record; `None` for any other value.
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "left" => Some(Self::Left),
            "right" => Some(Self::Right),
            _ => None,
        }
    }

    /// The name of the side in a record: `left` or `right`.
    pub fn value(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
        }
    }
}

/// Typed opening parameters of every window and door whose values are readable, in the
/// order of the snapshot's 3D Objects. Readable means: a Subblock whose host
/// (`references.hostRef`) is a wall with a readable axis, its rough opening
/// `parameters.opening` with a width and height greater than zero, and its height above the
/// floor of the wall (`parameters.sillHeight` of a window, `parameters.thresholdHeight` of a
/// door). Validity is not required: an opening that reaches beyond its wall keeps its
/// parameters, with its warning (ADR 0014).
pub fn derive_opening_parameters(snapshot: &ProjectSnapshot) -> Vec<OpeningParameters> {
    snapshot
        .objects()
        .iter()
        .filter_map(|object| {
            let kind = match object.kind() {
                ComponentKind::Window => OpeningKind::Window,
                ComponentKind::Door => OpeningKind::Door,
                _ => return None,
            };
            let record = snapshot.record(object.record_path())?;
            let json = record.json()?;
            if string_field(json, "role") != Some("subblock") {
                return None;
            }
            let host_id = object_host_reference(json)?;
            let host = snapshot.first_object(host_id)?;
            if host.kind() != &ComponentKind::Wall {
                return None;
            }
            let host_json = snapshot.record(host.record_path())?.json()?;
            let OpeningPlacement {
                center_distance,
                width,
                height,
            } = OpeningPlacement::of(json)?;
            if width <= 0.0 || height <= 0.0 {
                return None;
            }
            let bottom = opening_bottom(json, kind)?;
            let exterior_side = match kind {
                OpeningKind::Window => Some(exterior_side(json)),
                OpeningKind::Door => None,
            };
            Some(OpeningParameters {
                entity_id: object.id().to_string(),
                host_id: host_id.to_string(),
                kind,
                center_distance,
                width,
                height,
                bottom,
                exterior_side,
                ends: ends_in_plan(host_json, center_distance, width)?,
                has_warning: component_module(object.kind()).is_some_and(|module| {
                    module
                        .validate(snapshot, record, json)
                        .iter()
                        .any(|diagnostic| diagnostic.severity() == ValidationSeverity::Warning)
                }),
                metadata: DerivedOutputMetadata::new(
                    object.id(),
                    DerivedOutputKind::OpeningParameters,
                    &format!(
                        "{}{}",
                        record.text(),
                        met_derivation_input(snapshot, &[host_id.to_string()])
                    ),
                ),
            })
        })
        .collect()
}

/// The height of the bottom of the opening `json` of the kind `kind` above the floor of its
/// wall: `parameters.sillHeight` of a window, `parameters.thresholdHeight` of a door.
fn opening_bottom(json: &Value, kind: OpeningKind) -> Option<f64> {
    let key = match kind {
        OpeningKind::Window => "sillHeight",
        OpeningKind::Door => "thresholdHeight",
    };
    number_field(json.get("parameters")?, key)
}

/// `parameters.exteriorSide` of the window `json`; `left` without one or for another value.
fn exterior_side(json: &Value) -> WallSide {
    json.pointer("/parameters/exteriorSide")
        .and_then(Value::as_str)
        .and_then(WallSide::from_value)
        .unwrap_or(WallSide::Left)
}

/// The two ends of the opening on the axis of its wall `host_json` in plan, `width` apart,
/// round `center_distance` along it: on the straight axis, or on the arc of an arc wall,
/// where the opening stays flat and its width is the chord between them.
fn ends_in_plan(host_json: &Value, center_distance: f64, width: f64) -> Option<[[f64; 2]; 2]> {
    let rounded = |point: [f64; 2]| point.map(round_coordinate);
    let [start, end] = wall_axis(host_json)?;
    if let Some(arc) = wall_axis_arc(host_json)? {
        // Half the chord of the width subtends this much of the arc on either side; an
        // opening wider than the circle reaches round it by half the width.
        let half = (width / 2.0 / arc.radius()).asin() * arc.radius();
        let half = if half.is_nan() { width / 2.0 } else { half };
        return Some(
            [center_distance - half, center_distance + half]
                .map(|along| rounded(arc.point(along, 0.0))),
        );
    }
    let alongs = [center_distance - width / 2.0, center_distance + width / 2.0];
    let [dx, dy] = [end[0] - start[0], end[1] - start[1]];
    let length = dx.hypot(dy);
    if length == 0.0 {
        return None;
    }
    Some(alongs.map(|along| {
        rounded([
            start[0] + dx / length * along,
            start[1] + dy / length * along,
        ])
    }))
}

/// Parameters of a window or a door as the kernel interprets its Project Record.
/// `metadata().cache_key()` is its ID plus the hash of its Project Record's text and of the
/// Project Record, CAD entries, Storeys and Layer of its host wall (its body sits in the
/// wall): it changes whenever one of them changes.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningParameters {
    entity_id: String,
    host_id: String,
    kind: OpeningKind,
    center_distance: f64,
    width: f64,
    height: f64,
    bottom: f64,
    exterior_side: Option<WallSide>,
    ends: [[f64; 2]; 2],
    has_warning: bool,
    metadata: DerivedOutputMetadata,
}

impl OpeningParameters {
    pub fn entity_id(&self) -> &str {
        &self.entity_id
    }

    /// ID of the wall that hosts the opening (`references.hostRef`).
    pub fn host_id(&self) -> &str {
        &self.host_id
    }

    pub fn kind(&self) -> OpeningKind {
        self.kind
    }

    /// Distance of the centre of the opening along the axis of its wall from its start
    /// (metres), on an arc along the arc.
    pub fn center_distance(&self) -> f64 {
        self.center_distance
    }

    /// Width of the rough opening (Rohbaumaß, metres).
    pub fn width(&self) -> f64 {
        self.width
    }

    /// Height of the rough opening (Rohbaumaß, metres).
    pub fn height(&self) -> f64 {
        self.height
    }

    /// Height of the bottom of the opening above the floor of its wall, the z of its axis
    /// (metres).
    pub fn bottom(&self) -> f64 {
        self.bottom
    }

    /// Height of the top of the opening above the floor of its wall (metres), rounded to
    /// 1e-9 m.
    pub fn top(&self) -> f64 {
        round_coordinate(self.bottom + self.height)
    }

    /// The side of the wall that faces outside, for a window (`parameters.exteriorSide`);
    /// `None` for a door.
    pub fn exterior_side(&self) -> Option<WallSide> {
        self.exterior_side
    }

    /// The two ends of the opening on the axis of its wall in plan (`[x, y]`, metres), the
    /// one nearer the start of the axis first, as far apart as the opening is wide. In an arc
    /// wall they lie on the arc, the centre halfway between them along it, and the opening
    /// stays flat between them, on their chord.
    pub fn ends(&self) -> [[f64; 2]; 2] {
        self.ends
    }

    /// Whether the check of the opening gives it a Validation Warning, e.g. that it reaches
    /// beyond its wall (code `openingDoesNotFit`, ADR 0014): what the scene marks.
    pub fn has_warning(&self) -> bool {
        self.has_warning
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }
}

/// The derivation input of the openings the wall `wall_id` hosts, in the order of the
/// snapshot's 3D Objects: the text of each Project Record of a window or door whose
/// `references.hostRef` names the wall, readable or not. Empty for a wall without openings,
/// so that its cache key stays as it was.
pub(crate) fn hosted_derivation_input(snapshot: &ProjectSnapshot, wall_id: &str) -> String {
    snapshot
        .objects()
        .iter()
        .filter(|object| object.kind().is_hosted_opening())
        .filter_map(|object| {
            let record = snapshot.record(object.record_path())?;
            let json = record.json()?;
            (object_host_reference(json) == Some(wall_id))
                .then(|| format!("\n# hosts {}\n{}", object.id(), record.text()))
        })
        .collect()
}
