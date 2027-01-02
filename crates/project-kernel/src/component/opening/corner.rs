//! Eckfenster (#440, Spec #431 *Eckfenster*): a window with `parameters.corner` runs over the
//! L corner at one end of the axis of its wall (`corner.end`) into the partner wall, which is
//! never stored but computed from the connection there: exactly one wall end connected to it
//! (L), no T joint, both walls straight. Both legs measure along their axes from the crossing
//! of the axes; the own leg (`opening.width`) ends there, the second leg (`corner.legWidth`)
//! starts there in the partner wall. Since the axes stay where they are when a wall gets
//! thicker, so do the legs; the holes, the frame and the corner follow from the thicknesses.
//!
//! The second leg is read as a window of its own in the partner wall ([`leg_json`]), with the
//! height, frame, glazing, sills, reveal and type of the window, its exterior side the one
//! that lies outside the corner like that of the own wall, and `corner.division` as its
//! division. The partner wall cuts it out of itself and carries it in its cache key
//! (`typed.rs`, `derivation.rs`). The checks of the corner stand here, each a Validation Error
//! that blocks the change after which it appears, with the window named in its message.

use std::borrow::Cow;

use serde_json::{Map, Value};

use super::details::FRAME;
use super::height::bottom_above_floor;
use super::protrusion::HostArea;
use super::typed::{OpeningParameters, WallSide, exterior_side};
use super::{Coverage, OpeningPlacement};
use crate::component::cache_inputs::{CacheInput, wall_inputs};
use crate::component::window::fields::{
    CORNER, STANDARD_LEG_WIDTH, STANDARD_POST_WIDTH, WINDOW_KIND, division_errors, value_of,
};
use crate::component_kind::ComponentKind;
use crate::connection::{WallEnd, wall_connections};
use crate::numerical_interpretation::{round_coordinate, wall_axis, wall_axis_arc};
use crate::object_parameters::ParameterValue;
use crate::plane::{Line, line_crossing};
use crate::representation::{Object3d, object_host_reference, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{ProjectRecord, ProjectSnapshot};

/// The code of the Validation Error „Eckfenster ohne Ecke“: at the end of the wall the corner
/// names there is no L corner with a straight wall (none, a T joint, more than one wall, or a
/// partner that is no straight wall).
const CORNER_WITHOUT_CONNECTION: &str = "cornerWithoutConnection";

/// The code of the Validation Error „Eckfenster nicht an der Ecke“: the own leg does not end
/// at the crossing of the axes.
const CORNER_WINDOW_NOT_AT_CORNER: &str = "cornerWindowNotAtCorner";

/// The own leg ends at the corner within this many metres.
const AT_CORNER_TOLERANCE: f64 = 1e-6;

/// How far the hole of a leg reaches beyond the walls at the corner (metres), like the hole
/// beyond the faces of the wall in the geometry.
const BEYOND: f64 = 0.1;

/// The corner of a corner window as its record stores it, `parameters.corner`.
#[derive(Debug, Clone, PartialEq)]
struct CornerSpec {
    end: WallEnd,
    leg_width: f64,
    post: Option<f64>,
    division: Option<Value>,
}

impl CornerSpec {
    /// The corner of the window `json`; `None` for a window without one. A field it lacks
    /// reads as its standard: the end of the axis, a leg of 1 m, a post of 10 cm.
    fn of(json: &Value) -> Option<Self> {
        let corner = json.get("parameters")?.get(CORNER)?.as_object()?;
        Some(Self {
            end: match corner.get("end").and_then(Value::as_str) {
                Some("start") => WallEnd::Start,
                _ => WallEnd::End,
            },
            leg_width: corner
                .get("legWidth")
                .and_then(Value::as_f64)
                .unwrap_or(STANDARD_LEG_WIDTH),
            post: match corner.get("post") {
                Some(Value::Null) => None,
                post => Some(
                    post.and_then(|post| post.get("width"))
                        .and_then(Value::as_f64)
                        .unwrap_or(STANDARD_POST_WIDTH),
                ),
            },
            division: corner
                .get("division")
                .filter(|division| division.is_object())
                .cloned(),
        })
    }
}

/// The corner a corner window runs over, worked out from its wall and the partner wall: where
/// their axes cross and how far along each axis that is.
#[derive(Debug, Clone)]
pub(super) struct Corner<'s> {
    spec: CornerSpec,
    host_id: String,
    partner_id: String,
    partner_end: WallEnd,
    partner_json: &'s Value,
    /// The crossing of the axes in plan.
    point: [f64; 2],
    /// How far along the own axis from its start the crossing lies (metres).
    along: f64,
    /// How far along the axis of the partner wall from its start the crossing lies.
    partner_along: f64,
    /// The axes in plan, start and unit direction, of the own wall and the partner wall.
    own_axis: [[f64; 2]; 2],
    partner_axis: [[f64; 2]; 2],
}

impl<'s> Corner<'s> {
    /// The corner of the corner window `json`; `None` for a window without corner and for one
    /// whose wall has no L corner with a straight wall at the end the corner names.
    pub(super) fn of(snapshot: &'s ProjectSnapshot, json: &Value) -> Option<Self> {
        let spec = CornerSpec::of(json)?;
        let host_id = object_host_reference(json)?;
        let host_json = wall_json(snapshot, host_id)?;
        let connections = wall_connections(host_json).ok()?;
        let [partner] = connections.at(spec.end) else {
            return None;
        };
        if !connections.on_body(spec.end).is_empty() {
            return None;
        }
        let partner_json = wall_json(snapshot, &partner.wall_id)?;
        let own_axis = straight_axis(host_json)?;
        let partner_axis = straight_axis(partner_json)?;
        let point = line_crossing(
            Line {
                point: own_axis[0],
                direction: own_axis[1],
            },
            Line {
                point: partner_axis[0],
                direction: partner_axis[1],
            },
        )?;
        let along_axis = |[start, direction]: [[f64; 2]; 2]| {
            (point[0] - start[0]) * direction[0] + (point[1] - start[1]) * direction[1]
        };
        Some(Self {
            host_id: host_id.to_string(),
            partner_id: partner.wall_id.clone(),
            partner_end: partner.end,
            partner_json,
            point,
            along: along_axis(own_axis),
            partner_along: along_axis(partner_axis),
            own_axis,
            partner_axis,
            spec,
        })
    }

    /// Which end of the own leg lies at the corner, as an index into
    /// [`OpeningParameters::ends`] (the end nearer the start of the axis first).
    pub(super) fn own_at(&self) -> usize {
        end_index(self.spec.end)
    }

    /// Which end of the second leg lies at the corner, likewise.
    pub(super) fn leg_at(&self) -> usize {
        end_index(self.partner_end)
    }

    /// How the own leg meets the corner.
    pub(super) fn own_leg(&self) -> LegAtCorner {
        LegAtCorner {
            at: self.own_at(),
            post: self.post(),
        }
    }

    /// How the second leg meets the corner.
    pub(super) fn second_leg(&self) -> LegAtCorner {
        LegAtCorner {
            at: self.leg_at(),
            post: self.post(),
        }
    }

    /// The width of the corner post; `None` for a corner all of glass.
    pub(super) fn post(&self) -> Option<f64> {
        self.spec.post
    }

    /// From the crossing into the own wall and into the partner wall, unit vectors in plan.
    fn inward_directions(&self) -> [[f64; 2]; 2] {
        let inwards = |[_, direction]: [[f64; 2]; 2], end: WallEnd| match end {
            WallEnd::Start => direction,
            WallEnd::End => [-direction[0], -direction[1]],
        };
        [
            inwards(self.own_axis, self.spec.end),
            inwards(self.partner_axis, self.partner_end),
        ]
    }

    /// The exterior side of the second leg: the side of the partner wall that lies on the same
    /// side of the corner, inside or outside, as `exterior` of the own wall.
    fn partner_exterior(&self, exterior: WallSide) -> WallSide {
        let [into_own, into_partner] = self.inward_directions();
        let left_of = |[_, [x, y]]: [[f64; 2]; 2]| [-y, x];
        let own_left = left_of(self.own_axis);
        let own_normal = match exterior {
            WallSide::Left => own_left,
            WallSide::Right => [-own_left[0], -own_left[1]],
        };
        let partner_left = left_of(self.partner_axis);
        let dot = |a: [f64; 2], b: [f64; 2]| a[0] * b[0] + a[1] * b[1];
        if dot(partner_left, into_own).signum() == dot(own_normal, into_partner).signum() {
            WallSide::Left
        } else {
            WallSide::Right
        }
    }

    /// The window `json` read as its second leg in the partner wall: its centre and width
    /// those of the leg, its height above project zero that of the own leg, its exterior side
    /// outside the corner like that of the own leg, its division `corner.division`, without
    /// corner; `None` if the height of the own leg is unreadable.
    pub(super) fn leg_json(&self, snapshot: &ProjectSnapshot, json: &Value) -> Option<Value> {
        let host_json = wall_json(snapshot, &self.host_id)?;
        let height = OpeningPlacement::of(json)?.height;
        let bottom = bottom_above_floor(snapshot, host_json, json, height, &["sillHeight"])?
            + wall_axis(host_json)?[0][2];
        let width = self.spec.leg_width;
        let center = match self.partner_end {
            WallEnd::Start => self.partner_along + width / 2.0,
            WallEnd::End => self.partner_along - width / 2.0,
        };
        let mut leg = json.clone();
        let parameters = leg.get_mut("parameters")?.as_object_mut()?;
        for key in [CORNER, "heightAnchor", "headHeight", "division"] {
            parameters.shift_remove(key);
        }
        if let Some(division) = &self.spec.division {
            parameters.insert("division".to_string(), division.clone());
        }
        parameters.insert("heightReference".to_string(), Value::from("projectZero"));
        parameters.insert(
            "sillHeight".to_string(),
            Value::from(round_coordinate(bottom)),
        );
        parameters.insert(
            "exteriorSide".to_string(),
            Value::from(self.partner_exterior(exterior_side(json)).value()),
        );
        let opening = parameters.get_mut("opening")?.as_object_mut()?;
        opening.insert(
            "centerDistanceAlongHost".to_string(),
            Value::from(round_coordinate(center)),
        );
        opening.insert("width".to_string(), Value::from(width));
        leg.get_mut("references")?
            .as_object_mut()?
            .insert("hostRef".to_string(), Value::from(self.partner_id.as_str()));
        Some(leg)
    }

    /// Where the two legs meet: the vertical plane in plan through the crossings of the
    /// exterior faces of their frames and of their interior faces (`inset_faces` of each, across
    /// its axis towards its left), two points on it; through the crossing of the frames on the
    /// bisector of the corner where the frame has no depth.
    fn mitre(&self, own_faces: [f64; 2], leg_faces: [f64; 2]) -> [[f64; 2]; 2] {
        let offset = |[start, direction]: [[f64; 2]; 2], across: f64| Line {
            point: [
                start[0] - direction[1] * across,
                start[1] + direction[0] * across,
            ],
            direction,
        };
        let crossing = |own: f64, leg: f64| {
            line_crossing(offset(self.own_axis, own), offset(self.partner_axis, leg))
                .unwrap_or(self.point)
        };
        let exterior = crossing(own_faces[0], leg_faces[0]);
        let interior = crossing(own_faces[1], leg_faces[1]);
        if (exterior[0] - interior[0]).hypot(exterior[1] - interior[1]) > 1e-9 {
            return [exterior, interior];
        }
        let [a, b] = self.inward_directions();
        [
            exterior,
            [exterior[0] + a[0] + b[0], exterior[1] + a[1] + b[1]],
        ]
    }

    /// How far beyond the crossing of the axes the hole of a leg reaches along its axis: through
    /// both walls at any angle of the corner, and [`BEYOND`] more.
    fn beyond(&self, own_faces: [f64; 2], partner_faces: [f64; 2]) -> f64 {
        let [_, a] = self.own_axis;
        let [_, b] = self.partner_axis;
        let sine = (a[0] * b[1] - a[1] * b[0]).abs().max(0.1);
        let reach = |[right, left]: [f64; 2]| right.abs().max(left.abs());
        (reach(own_faces) + reach(partner_faces)) / sine + BEYOND
    }

    /// The corner of the own leg `own` and of the second leg `leg` (whose wall faces give how
    /// far the holes reach): each with the other wall and the plane where they meet; the own
    /// one holds the second leg.
    pub(super) fn openings(
        &self,
        own: &OpeningParameters,
        mut leg: OpeningParameters,
    ) -> OpeningCorner {
        let mitre = self.mitre(own.inset_faces(), leg.inset_faces());
        let beyond = self.beyond(own.wall_faces(), leg.wall_faces());
        leg.set_corner(OpeningCorner {
            partner_id: self.host_id.clone(),
            at: self.leg_at(),
            point: self.point,
            mitre,
            beyond,
            post: self.spec.post,
            leg: None,
        });
        OpeningCorner {
            partner_id: self.partner_id.clone(),
            at: self.own_at(),
            point: self.point,
            mitre,
            beyond,
            post: self.spec.post,
            leg: Some(Box::new(leg)),
        }
    }
}

/// The end of a leg at the corner as an index into its ends: 0 at the start, 1 at the end.
fn end_index(end: WallEnd) -> usize {
    match end {
        WallEnd::Start => 0,
        WallEnd::End => 1,
    }
}

/// The record of the wall `id`; `None` for none and for another kind.
fn wall_json<'s>(snapshot: &'s ProjectSnapshot, id: &str) -> Option<&'s Value> {
    let object = snapshot.last_object(id)?;
    if object.kind() != &ComponentKind::Wall {
        return None;
    }
    snapshot.record(object.record_path())?.json()
}

/// The start of the axis of the straight wall `json` in plan and its unit direction; `None`
/// for an arc wall and an axis without length.
fn straight_axis(json: &Value) -> Option<[[f64; 2]; 2]> {
    if wall_axis_arc(json)?.is_some() {
        return None;
    }
    let [start, end] = wall_axis(json)?;
    let [dx, dy] = [end[0] - start[0], end[1] - start[1]];
    let length = dx.hypot(dy);
    (length > 0.0).then_some([[start[0], start[1]], [dx / length, dy / length]])
}

/// The corner of a corner window on its typed opening parameters (#440): the other wall of the
/// corner, which end of the leg lies at it, the crossing of the axes, where the legs meet and
/// how far the hole reaches beyond the corner; on the own leg also the second leg, the window
/// read in the partner wall.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningCorner {
    partner_id: String,
    at: usize,
    point: [f64; 2],
    mitre: [[f64; 2]; 2],
    beyond: f64,
    post: Option<f64>,
    leg: Option<Box<OpeningParameters>>,
}

impl OpeningCorner {
    /// ID of the other wall of the corner: the partner wall for the own leg, the wall of the
    /// window for the second leg.
    pub fn partner_id(&self) -> &str {
        &self.partner_id
    }

    /// Which of the leg's [`OpeningParameters::ends`] lies at the corner: 0 or 1.
    pub fn at(&self) -> usize {
        self.at
    }

    /// The crossing of the axes of the two walls in plan.
    pub fn point(&self) -> [f64; 2] {
        self.point
    }

    /// Two points in plan on the vertical plane where the frames, glass and sills of the two
    /// legs meet: through the crossings of the exterior faces and of the interior faces of
    /// their frames (the bisector of the corner for frames alike in both walls).
    pub fn mitre(&self) -> [[f64; 2]; 2] {
        self.mitre
    }

    /// How far beyond the end at the corner the hole of the leg reaches along its axis
    /// (metres), so that it cuts through the corner of both walls.
    pub fn beyond(&self) -> f64 {
        self.beyond
    }

    /// The width of the corner post (Eckpfosten), of which each leg has half at the corner;
    /// `None` for a corner all of glass (Ganzglasecke).
    pub fn post(&self) -> Option<f64> {
        self.post
    }

    /// The second leg, the window in the partner wall; `None` on the second leg itself.
    pub fn leg(&self) -> Option<&OpeningParameters> {
        self.leg.as_deref()
    }
}

/// How a leg of a corner window meets the corner: which of its ends lies there, as an index
/// into [`OpeningParameters::ends`], and the width of the corner post, `None` for a corner all
/// of glass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LegAtCorner {
    pub(super) at: usize,
    pub(super) post: Option<f64>,
}

/// The window `json` of the leg that meets the corner as `leg` says, read for its parts
/// (frame, glass, division): its frame runs from its installation gap at the far end to the
/// crossing of the axes, where it ends with half the corner post (`frame.widths` on that side,
/// seen from outside), or with nothing for a corner all of glass.
pub(super) fn parts_json(json: &Value, LegAtCorner { at, post }: LegAtCorner) -> Value {
    let mut parts = json.clone();
    let side = match (at, exterior_side(json)) {
        (1, WallSide::Left) | (0, WallSide::Right) => "left",
        _ => "right",
    };
    let width = |key: &str| match value_of(&format!("frame.widths.{key}"), json) {
        Some(ParameterValue::Number(width)) => width,
        _ => 0.0,
    };
    let mut widths = Map::new();
    for key in ["top", "bottom", "left", "right"] {
        let value = if key == side {
            post.map_or(0.0, |post| post / 2.0)
        } else {
            width(key)
        };
        widths.insert(key.to_string(), Value::from(value));
    }
    let gap = super::fields::installation_gap(json);
    if let Some(frame) = FRAME.values_or_new(&mut parts) {
        frame.insert("widths".to_string(), Value::Object(widths));
    }
    if let Some(opening) = parts
        .pointer_mut("/parameters/opening")
        .and_then(Value::as_object_mut)
        && let Some(width) = opening.get("width").and_then(Value::as_f64)
    {
        opening.insert("width".to_string(), Value::from(width + gap));
    }
    parts
}

/// The window `json` as its division fits into its frame: of a corner window its own leg, read
/// for its parts ([`parts_json`]), any other as it is.
pub(in crate::component) fn own_parts_json(json: &Value) -> Cow<'_, Value> {
    match CornerSpec::of(json) {
        Some(CornerSpec { end, post, .. }) => {
            let at = end_index(end);
            Cow::Owned(parts_json(json, LegAtCorner { at, post }))
        }
        None => Cow::Borrowed(json),
    }
}

/// The other wall of the corner of the corner window `json`; `None` for a window without
/// corner or without an L corner at the end it names. For the tool (#441) and the AI (#445).
pub(crate) fn corner_partner(snapshot: &ProjectSnapshot, json: &Value) -> Option<String> {
    Corner::of(snapshot, json).map(|corner| corner.partner_id)
}

/// What the corner of the window `json` depends on beside its wall: which walls its wall is
/// joined to at the end the corner names, and the values of the walls that end there
/// ([`wall_inputs`]), also where they make no corner, so that one that comes is noticed.
/// Nothing for a window without a corner.
pub(super) fn corner_inputs(snapshot: &ProjectSnapshot, json: &Value) -> Vec<CacheInput> {
    let Some((spec, host_id)) = CornerSpec::of(json).zip(object_host_reference(json)) else {
        return Vec::new();
    };
    let connections = wall_json(snapshot, host_id)
        .and_then(|host| wall_connections(host).ok())
        .unwrap_or_default();
    let ends = connections.at(spec.end);
    let joined: String = ends
        .iter()
        .map(|end| format!(" {} {}", end.wall_id, end.end.key()))
        .chain(
            connections
                .on_body(spec.end)
                .iter()
                .map(|through| format!(" {through} body")),
        )
        .collect();
    let joined = CacheInput::new(host_id, format!("\n# corner at{joined}"));
    std::iter::once(joined)
        .chain(
            ends.iter()
                .flat_map(|end| wall_inputs(snapshot, "corner with", &end.wall_id)),
        )
        .collect()
}

/// The corner windows whose second leg lies in the wall `wall_id`, with the record of each
/// read as that leg ([`Corner::leg_json`]): the windows with a corner hosted by the walls
/// connected to it whose partner it is.
pub(super) fn legs_in<'s>(
    snapshot: &'s ProjectSnapshot,
    wall_id: &str,
) -> Vec<(&'s Object3d, Value)> {
    let Some(connections) =
        wall_json(snapshot, wall_id).and_then(|json| wall_connections(json).ok())
    else {
        return Vec::new();
    };
    snapshot
        .objects_hosted_by(connections.iter().map(|(_, end)| end.wall_id.as_str()))
        .filter(|object| object.kind() == &ComponentKind::Window)
        .filter_map(|object| {
            let json = snapshot.record(object.record_path())?.json()?;
            let corner = Corner::of(snapshot, json)?;
            if corner.partner_id != wall_id {
                return None;
            }
            Some((object, corner.leg_json(snapshot, json)?))
        })
        .collect()
}

/// Whether the second leg of the corner window `json` touches the partner wall at least at a
/// point; false for a window without one. The corner window as a whole must touch (ADR 0018).
pub(super) fn leg_touches(snapshot: &ProjectSnapshot, json: &Value) -> bool {
    let Some(corner) = Corner::of(snapshot, json) else {
        return false;
    };
    corner.leg_json(snapshot, json).is_some_and(|leg| {
        HostArea::of(snapshot, corner.partner_json).is_some_and(|area| {
            Coverage::of(snapshot, corner.partner_json, &leg)
                .is_some_and(|coverage| area.touches(&coverage))
        })
    })
}

/// The second leg of the opening `json` with its wall, if it is a corner window: the ID of
/// the partner wall and the record read as the leg.
pub(super) fn leg_of(snapshot: &ProjectSnapshot, json: &Value) -> Option<(String, Value)> {
    let corner = Corner::of(snapshot, json)?;
    Some((corner.partner_id.clone(), corner.leg_json(snapshot, json)?))
}

/// The checks of the corner of the window `json` (its values resolved with its type) in
/// `record`, nothing for a window without corner: a standard window (`windowKind`) in the shape
/// of a rectangle, an L corner with a straight wall at the end it names
/// (`cornerWithoutConnection`), the own leg ending at the crossing of the axes
/// (`cornerWindowNotAtCorner`), and the division of the second leg (`corner.division`) inside
/// its frame like `division`.
pub(in crate::component) fn corner_errors(
    snapshot: &ProjectSnapshot,
    record: &ProjectRecord,
    json: &Value,
) -> Vec<ValidationDiagnostic> {
    let Some(spec) = CornerSpec::of(json) else {
        return Vec::new();
    };
    let id = string_field(json, "id").unwrap_or("<unknown>");
    let host = object_host_reference(json).unwrap_or("<unknown>");
    let error = |message: String| {
        ValidationDiagnostic::error(Some(record.relative_path().to_path_buf()), message)
    };
    let mut diagnostics = Vec::new();
    if value_of(WINDOW_KIND, json) == Some(ParameterValue::Text("empty".to_string())) {
        diagnostics.push(error(format!(
            "window opening {id} with a corner must be a window of the kind standard"
        )));
    }
    if json
        .pointer("/parameters/shape")
        .and_then(Value::as_str)
        .is_some_and(|shape| shape != "rectangle")
    {
        diagnostics.push(error(format!(
            "window opening {id} with a corner must be a rectangle"
        )));
    }
    let end = spec.end.key();
    let Some(corner) = Corner::of(snapshot, json) else {
        diagnostics.push(
            error(format!(
                "window opening {id} has no L corner with a straight wall at the {end} of its wall {host}"
            ))
            .with_code(CORNER_WITHOUT_CONNECTION),
        );
        return diagnostics;
    };
    if let Some(placement) = OpeningPlacement::of(json) {
        let edge = match spec.end {
            WallEnd::Start => placement.center_distance - placement.width / 2.0,
            WallEnd::End => placement.center_distance + placement.width / 2.0,
        };
        if (edge - corner.along).abs() > AT_CORNER_TOLERANCE {
            diagnostics.push(
                error(format!(
                    "window opening {id} does not end at the corner of its wall {host} with {} at {}",
                    corner.partner_id,
                    round_coordinate(corner.along)
                ))
                .with_code(CORNER_WINDOW_NOT_AT_CORNER),
            );
        }
    }
    if let Some(leg) = corner.leg_json(snapshot, json) {
        diagnostics.extend(
            division_errors(&parts_json(&leg, corner.second_leg()))
                .into_iter()
                .map(|message| error(format!("window opening {id} corner.{message}"))),
        );
    }
    diagnostics
}
