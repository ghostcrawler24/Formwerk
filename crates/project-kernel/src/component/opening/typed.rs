//! Typisierte Öffnungsparameter (#331, like the wall's of ADR 0004): what the geometry and
//! the scene build a window or a door from, without reading Project Records, with the cache
//! key under which its bodies are kept. The wall carries the openings it hosts
//! ([`crate::WallParameters::openings`]), so that its body has their holes and its cache key
//! follows them. Since #333 they hold the installation of the opening in the depth of its
//! wall and the parts of a window, frame, glazing and sills, which the geometry builds its
//! body from ([`WindowParts`]); since #341 the division of a window by mullions and transoms
//! with its fields ([`WindowDivision`]); since #439 the shape of a window and its outline in
//! the wall (`shape.rs`); since #440 the corner of a corner window with its second leg in the
//! partner wall ([`OpeningCorner`], `corner.rs`).

use std::collections::HashMap;

use serde_json::Value;

use super::OpeningPlacement;
use super::Protrusion;
use super::corner::{self, Corner, LegAtCorner, OpeningCorner, legs_in};
use super::fields::{installation_gap, installation_position};
use super::height::bottom_above_floor;
use super::protrusion::protrudes;
use super::reveal::OpeningReveal;
use super::shape::{OpeningShape, ShapeOutline, arch_rise};
use super::slab_below::slab_below_derivation_input;
use super::types::{resolved, type_derivation_input};
use crate::cad_attributes::{CadAttributeKind, LayerKind};
use crate::component::door::fields as door_fields;
use crate::component::door::{pocket, sliding};
use crate::component::wall::wall_faces;
use crate::component::window::fields::{
    FRAME_SIDE_KEYS, SILLS, WINDOW_KIND, division_bars, division_grid, frame_size, is_divided,
    value_of,
};
use crate::component_kind::ComponentKind;
use crate::derivation::{
    DerivedOutputKind, DerivedOutputMetadata, WallLayer, met_derivation_input, wall_layers,
};
use crate::numerical_interpretation::{
    round_coordinate, wall_axis, wall_axis_arc, wall_axis_length,
};
use crate::object_parameters::ParameterValue;
use crate::representation::{Object3d, ProjectSnapshot, object_host_reference, string_field};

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
/// door). Validity is not required: an opening that does not touch its wall keeps its
/// parameters, with its error (ADR 0018).
pub fn derive_opening_parameters(snapshot: &ProjectSnapshot) -> Vec<OpeningParameters> {
    snapshot
        .objects()
        .iter()
        .filter_map(|object| opening_parameters_of(snapshot, object))
        .collect()
}

/// Typed openings by the wall that cuts them out of itself, grouped once for all walls (#496).
pub(crate) struct OpeningsByWall<'o> {
    /// By the ID of the wall that hosts them, in their order.
    hosted: HashMap<&'o str, Vec<&'o OpeningParameters>>,
    /// The second legs of corner windows by the ID of the partner wall (#440), in the order
    /// of the windows.
    legs: HashMap<&'o str, Vec<&'o OpeningParameters>>,
}

impl<'o> OpeningsByWall<'o> {
    pub(crate) fn of(openings: &'o [OpeningParameters]) -> Self {
        let mut hosted: HashMap<&str, Vec<&OpeningParameters>> = HashMap::new();
        let mut legs: HashMap<&str, Vec<&OpeningParameters>> = HashMap::new();
        for opening in openings {
            hosted.entry(opening.host_id()).or_default().push(opening);
            if let Some(leg) = opening.corner().and_then(OpeningCorner::leg) {
                legs.entry(leg.host_id()).or_default().push(leg);
            }
        }
        Self { hosted, legs }
    }

    /// The windows and doors of the wall `wall_id`, then the second legs of the corner
    /// windows whose partner it is.
    pub(crate) fn of_wall(&self, wall_id: &str) -> Vec<OpeningParameters> {
        [&self.hosted, &self.legs]
            .into_iter()
            .filter_map(|by_wall| by_wall.get(wall_id))
            .flatten()
            .map(|&opening| opening.clone())
            .collect()
    }
}

/// The typed opening parameters of the 3D Object `object` of `snapshot`, as
/// [`derive_opening_parameters`] gives them for each; `None` for one that is no window or door
/// or whose values are not readable. For a single opening without deriving all of them (#302).
pub(crate) fn opening_parameters_of(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
) -> Option<OpeningParameters> {
    let kind = match object.kind() {
        ComponentKind::Window => OpeningKind::Window,
        ComponentKind::Door => OpeningKind::Door,
        _ => return None,
    };
    let record = snapshot.record(object.record_path())?;
    let own = record.json()?;
    // The values of its type where the window or door has none of its own (#344).
    let resolved = resolved(snapshot, own);
    let json = resolved.as_ref();
    let corner = match kind {
        OpeningKind::Window => Corner::of(snapshot, json),
        OpeningKind::Door => None,
    };
    let Some(corner) = corner else {
        return parameters_in_wall(snapshot, object, kind, own, json, None);
    };
    // A corner window (#440): its own leg in its wall, the second leg in the partner wall,
    // each with its frame ending at the corner.
    let mut opening =
        parameters_in_wall(snapshot, object, kind, own, json, Some(corner.own_leg()))?;
    let leg = corner.leg_json(snapshot, json).and_then(|leg| {
        parameters_in_wall(snapshot, object, kind, own, &leg, Some(corner.second_leg()))
    });
    if let Some(leg) = leg {
        opening.corner = Some(corner.openings(&opening, leg));
    }
    Some(opening)
}

/// The typed opening parameters of the 3D Object `object` of the kind `kind`, from its record
/// `own` and its values `json` resolved with its type (for a corner window one of its legs);
/// `corner` gives how the leg meets the corner, so that its frame ends there
/// ([`corner::parts_json`]).
fn parameters_in_wall(
    snapshot: &ProjectSnapshot,
    object: &Object3d,
    kind: OpeningKind,
    own: &Value,
    json: &Value,
    corner: Option<LegAtCorner>,
) -> Option<OpeningParameters> {
    let record = snapshot.record(object.record_path())?;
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
    let bottom = bottom_above_floor(snapshot, host_json, json, height, &[bottom_key(kind)])?;
    let exterior_side = match kind {
        OpeningKind::Window => Some(exterior_side(json)),
        OpeningKind::Door => None,
    };
    let window = match (kind, corner) {
        (OpeningKind::Window, Some(leg)) => {
            Some(WindowParts::of(snapshot, &corner::parts_json(json, leg)))
        }
        (OpeningKind::Window, None) => Some(WindowParts::of(snapshot, json)),
        (OpeningKind::Door, _) => None,
    };
    let mut door = match kind {
        OpeningKind::Window => None,
        OpeningKind::Door => Some(DoorParts::of(snapshot, json)),
    };
    let wall_faces = exterior_and_interior(
        wall_faces(snapshot, host_json)?,
        exterior_side.unwrap_or(WallSide::Left),
    );
    // A wraparound frame (#336) is as deep as the wall at the opening.
    let wraparound = door
        .as_mut()
        .filter(|door| door.frame.kind == DoorFrameKind::Wraparound);
    if let Some(door) = wraparound {
        door.frame.depth = round_coordinate((wall_faces[0] - wall_faces[1]).abs());
    }
    // The pocket of a pocket door lies in its wall (#443).
    if let Some(sliding) = door.as_mut().and_then(|door| door.sliding.as_mut()) {
        sliding.pocket = pocket::of(snapshot, host_json, json).map(|(along, across)| {
            WallPocket::new(along, across, center_distance - width / 2.0, host_json)
        });
    }
    let depth = window
        .as_ref()
        .and_then(|window| window.frame.as_ref())
        .map(|frame| frame.depth)
        .or_else(|| door.as_ref().map(|door| door.frame.depth))
        .unwrap_or(0.0);
    let inset_faces = match &door {
        Some(door) if door.frame.kind == DoorFrameKind::Wraparound => {
            wall_faces.map(round_coordinate)
        }
        _ => inset_faces(
            snapshot,
            host_json,
            json,
            exterior_side.unwrap_or(WallSide::Left),
            depth,
        )?,
    };
    let gap = installation_gap(json);
    // Only a window has a shape (#439).
    let shape = match kind {
        OpeningKind::Window => OpeningShape::of(json),
        OpeningKind::Door => OpeningShape::Rectangle,
    };
    let arch_rise = arch_rise(json, shape, width, height);
    let outline = ShapeOutline::new(
        shape,
        arch_rise,
        [0.0, width],
        [bottom, round_coordinate(bottom + height)],
    );
    let materials = window
        .as_ref()
        .map(WindowParts::materials)
        .or_else(|| door.as_ref().map(DoorParts::materials))
        .unwrap_or_default();
    Some(OpeningParameters {
        entity_id: object.id().to_string(),
        host_id: host_id.to_string(),
        kind,
        center_distance,
        width,
        height,
        bottom,
        floor: wall_axis(host_json)?[0][2],
        exterior_side,
        installation_gap: gap,
        frame_size: [width, height].map(|rough| round_coordinate(rough - 2.0 * gap)),
        wall_faces,
        inset_faces,
        window,
        door,
        ends: ends_in_plan(host_json, center_distance, width)?,
        protrudes: protrudes(snapshot, json),
        metadata: DerivedOutputMetadata::new(
            object.id(),
            DerivedOutputKind::OpeningParameters,
            &format!(
                "{}{}{}{}{}{}",
                record.text(),
                type_derivation_input(snapshot, own),
                met_derivation_input(snapshot, &[host_id.to_string()]),
                materials_derivation_input(snapshot, &materials),
                slab_below_derivation_input(snapshot, host_json, json),
                pocket::derivation_input(snapshot, json),
            ),
        ),
        reveal: OpeningReveal::of(json),
        corner: None,
        shape,
        arch_rise,
        outline,
    })
}

/// The field of the height of the bottom edge of an opening of the kind `kind`:
/// `sillHeight` of a window, `thresholdHeight` of a door. With the anchor at the top
/// `headHeight` fixes the opening instead, and `heightReference` says what the stored value
/// is measured from (#334, `height.rs`).
fn bottom_key(kind: OpeningKind) -> &'static str {
    match kind {
        OpeningKind::Window => "sillHeight",
        OpeningKind::Door => "thresholdHeight",
    }
}

/// `parameters.exteriorSide` of the window `json`; `left` without one or for another value.
pub(in crate::component) fn exterior_side(json: &Value) -> WallSide {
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
/// wall): it changes whenever one of them changes. Measured from the top of the slab below it
/// (`slabTop`, #348), it also holds the same of that slab, and of no other slab.
#[derive(Debug, Clone, PartialEq)]
pub struct OpeningParameters {
    entity_id: String,
    host_id: String,
    kind: OpeningKind,
    center_distance: f64,
    width: f64,
    height: f64,
    bottom: f64,
    floor: f64,
    exterior_side: Option<WallSide>,
    installation_gap: f64,
    frame_size: [f64; 2],
    wall_faces: [f64; 2],
    inset_faces: [f64; 2],
    window: Option<WindowParts>,
    door: Option<DoorParts>,
    ends: [[f64; 2]; 2],
    protrudes: Vec<Protrusion>,
    metadata: DerivedOutputMetadata,
    reveal: OpeningReveal,
    corner: Option<OpeningCorner>,
    shape: OpeningShape,
    arch_rise: f64,
    outline: ShapeOutline,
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

    /// The z of the floor of its wall, the z of the axis, in project coordinates (metres):
    /// what [`Self::bottom`] and [`Self::top`] are measured from.
    pub fn floor(&self) -> f64 {
        self.floor
    }

    /// The installation gap (Einbaufuge, `parameters.installationGap`, metres): by how much
    /// the frame sits inside the rough opening on every side (#333).
    pub fn installation_gap(&self) -> f64 {
        self.installation_gap
    }

    /// The frame size (Rahmenmaß), width and height: the rough opening less the installation
    /// gap on every side, rounded to 1e-9 m (#333). Computed, never stored.
    pub fn frame_size(&self) -> [f64; 2] {
        self.frame_size
    }

    /// Where the long faces of its wall lie at the opening, across the axis towards its left
    /// (metres, like `faces_across_axis` of the wall): the exterior face first, then the
    /// interior one; a door counts its left face as exterior.
    pub fn wall_faces(&self) -> [f64; 2] {
        self.wall_faces
    }

    /// Where the frame sits in the depth of the wall by its installation position
    /// (`parameters.insetReference`, `parameters.insetOffset`, #333), across the axis towards
    /// its left like [`Self::wall_faces`]: its exterior face first, then its interior one,
    /// as far apart as the frame is deep; one plane for an empty window. From the exterior,
    /// the interior or the outside of the core layer the frame lies the offset into the wall,
    /// from the middle of the wall the offset towards the interior; a wall without core layer
    /// counts its exterior face as the outside of the core.
    pub fn inset_faces(&self) -> [f64; 2] {
        self.inset_faces
    }

    /// The parts of a window, its frame, glazing and sills (#333); `None` for a door.
    pub fn window(&self) -> Option<&WindowParts> {
        self.window.as_ref()
    }

    /// The parts of a door, its sides, leaf and frame, and its clear size (#335); `None` for a
    /// window.
    pub fn door(&self) -> Option<&DoorParts> {
        self.door.as_ref()
    }

    /// The two ends of the opening on the axis of its wall in plan (`[x, y]`, metres), the
    /// one nearer the start of the axis first, as far apart as the opening is wide. In an arc
    /// wall they lie on the arc, the centre halfway between them along it, and the opening
    /// stays flat between them, on their chord.
    pub fn ends(&self) -> [[f64; 2]; 2] {
        self.ends
    }

    /// The directions in which the rough opening reaches beyond its wall, in the order top,
    /// bottom, start, end; empty while it lies whole in it (ADR 0018). Derived, never stored,
    /// and no Validation Error or Warning: what the settings dialog of the opening notes.
    pub fn protrudes(&self) -> &[Protrusion] {
        &self.protrudes
    }

    pub fn metadata(&self) -> &DerivedOutputMetadata {
        &self.metadata
    }

    /// Die Laibung (#343): straight without `parameters.reveal`.
    pub fn reveal(&self) -> &OpeningReveal {
        &self.reveal
    }

    /// The corner of a corner window (#440): on its own leg, in its wall, with the second leg
    /// in the partner wall, and on that leg; `None` for any other window and a door, and for a
    /// corner window without its L corner (a Validation Error).
    pub fn corner(&self) -> Option<&OpeningCorner> {
        self.corner.as_ref()
    }

    pub(super) fn set_corner(&mut self, corner: OpeningCorner) {
        self.corner = Some(corner);
    }

    /// The shape of a window (`parameters.shape`, #439); a door is a rectangle.
    pub fn shape(&self) -> OpeningShape {
        self.shape
    }

    /// How far the arch of an arched window rises above its springline (metres, #439):
    /// `archRise` of a segmental arch, half the width of a round arch; 0 for a rectangle, half
    /// the height for a circle.
    pub fn arch_rise(&self) -> f64 {
        self.arch_rise
    }

    /// The outline of the rough opening in its wall (#439): along the chord from the end
    /// nearer the start of the axis, from 0 to the width, up from the floor of the wall, from
    /// the bottom of the opening to its top, the crown of an arch.
    pub fn outline(&self) -> ShapeOutline {
        self.outline
    }

    /// The outline of the glass of a window inside its frame (#439), in the frame size like
    /// the fields of its division: across from the left of the frame seen from outside, up
    /// from its bottom; the frame size itself for an empty window. `None` for a door.
    pub fn glass_outline(&self) -> Option<ShapeOutline> {
        let window = self.window.as_ref()?;
        let gap = self.installation_gap;
        let frame = self
            .outline
            .inset([gap; 4])
            .moved(-gap, -(self.bottom + gap));
        Some(match window.frame() {
            Some(widths) => frame.inset(widths.widths()),
            None => frame,
        })
    }
}

/// The derivation input of the openings the wall `wall_id` hosts, in the order of the
/// snapshot's 3D Objects: the text of each Project Record of a window or door whose
/// `references.hostRef` names the wall, readable or not, with its type (#344) and the slab
/// below one measured from its top (#348); then the same of each corner window whose second
/// leg the wall cuts out of itself, being its partner wall (#440). Empty for a wall without
/// openings, so that its cache key stays as it was.
pub(crate) fn hosted_derivation_input(snapshot: &ProjectSnapshot, wall_id: &str) -> String {
    let wall_json = snapshot
        .first_object(wall_id)
        .and_then(|wall| snapshot.record(wall.record_path()))
        .and_then(|record| record.json());
    snapshot
        .objects_hosted_by([wall_id])
        .filter(|object| object.kind().is_hosted_opening())
        .filter_map(|object| {
            let record = snapshot.record(object.record_path())?;
            let json = record.json()?;
            (object_host_reference(json) == Some(wall_id)).then(|| {
                let slab = wall_json.map_or_else(String::new, |wall_json| {
                    slab_below_derivation_input(snapshot, wall_json, json)
                });
                format!(
                    "
# hosts {}
{}{}{slab}{}",
                    object.id(),
                    record.text(),
                    type_derivation_input(snapshot, json),
                    pocket::derivation_input(snapshot, json),
                )
            })
        })
        .chain(
            legs_in(snapshot, wall_id)
                .into_iter()
                .filter_map(|(object, _)| {
                    // The corner windows whose second leg the wall cuts out of itself (#440).
                    let record = snapshot.record(object.record_path())?;
                    Some(format!(
                        "
# leg of {}
{}{}",
                        object.id(),
                        record.text(),
                        type_derivation_input(snapshot, record.json()?)
                    ))
                }),
        )
        .collect()
}

/// The parts of a window (#333), as its fields resolve them (`window/fields.rs`): its frame
/// and glazing, which an empty window (`windowKind` `empty`) has not, and the sills inside and
/// outside, each switched on by itself.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowParts {
    frame: Option<WindowFrame>,
    glazing: Option<WindowGlazing>,
    division: Option<WindowDivision>,
    sill_interior: Option<WindowSill>,
    sill_exterior: Option<WindowSill>,
}

/// The frame of a window (`parameters.frame`).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowFrame {
    widths: [f64; 4],
    depth: f64,
    material: Option<String>,
    surface: Option<String>,
}

/// The glazing of a window (`parameters.glazing`).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowGlazing {
    thickness: f64,
    panes: u32,
    material: Option<String>,
    surface: Option<String>,
}

/// A sill of a window inside or outside (`parameters.sillInterior`,
/// `parameters.sillExterior`).
#[derive(Debug, Clone, PartialEq)]
pub struct WindowSill {
    projection: f64,
    thickness: f64,
    side_overhang: f64,
    material: Option<String>,
    surface: Option<String>,
}

impl WindowParts {
    /// The parts of the window `json` in `snapshot`, whose Building Materials give their
    /// Surfaces.
    fn of(snapshot: &ProjectSnapshot, json: &Value) -> Self {
        let length = |key: &str| match value_of(key, json) {
            Some(ParameterValue::Number(length)) => length,
            _ => 0.0,
        };
        let material = |key: &str| match value_of(key, json) {
            Some(ParameterValue::Text(material)) => Some(material),
            _ => None,
        };
        let standard = value_of(WINDOW_KIND, json) != Some(ParameterValue::Text("empty".into()));
        let sill = |sill: &str| {
            (value_of(sill, json) == Some(ParameterValue::Switch(true))).then(|| {
                let material = material(&format!("{sill}.materialRef"));
                WindowSill {
                    projection: length(&format!("{sill}.projection")),
                    thickness: length(&format!("{sill}.thickness")),
                    side_overhang: length(&format!("{sill}.sideOverhang")),
                    surface: material_surface(snapshot, material.as_deref()),
                    material,
                }
            })
        };
        let [interior, exterior] = SILLS;
        let frame = standard.then(|| {
            let material = material("frame.materialRef");
            WindowFrame {
                widths: FRAME_SIDE_KEYS.map(|side| length(&format!("frame.widths.{side}"))),
                depth: length("frame.depth"),
                surface: material_surface(snapshot, material.as_deref()),
                material,
            }
        });
        Self {
            division: frame.as_ref().map(|frame| WindowDivision::of(json, frame)),
            frame,
            glazing: standard.then(|| {
                let material = material("glazing.materialRef");
                WindowGlazing {
                    thickness: length("glazing.thickness"),
                    panes: length("glazing.panes").max(0.0) as u32,
                    surface: material_surface(snapshot, material.as_deref()),
                    material,
                }
            }),
            sill_interior: sill(interior),
            sill_exterior: sill(exterior),
        }
    }

    /// The Building Materials of the parts, in the order frame, glazing, sill inside, sill
    /// outside, for the cache key.
    fn materials(&self) -> Vec<String> {
        [
            self.frame.as_ref().and_then(|frame| frame.material.clone()),
            self.glazing
                .as_ref()
                .and_then(|glazing| glazing.material.clone()),
            self.sill_interior
                .as_ref()
                .and_then(|sill| sill.material.clone()),
            self.sill_exterior
                .as_ref()
                .and_then(|sill| sill.material.clone()),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// The frame; `None` for an empty window.
    pub fn frame(&self) -> Option<&WindowFrame> {
        self.frame.as_ref()
    }

    /// The glazing; `None` for an empty window.
    pub fn glazing(&self) -> Option<&WindowGlazing> {
        self.glazing.as_ref()
    }

    /// The division of the frame into fields by mullions and transoms (#341), one fixed field
    /// without them; `None` for an empty window.
    pub fn division(&self) -> Option<&WindowDivision> {
        self.division.as_ref()
    }

    /// The sill inside; `None` while it is switched off.
    pub fn sill_interior(&self) -> Option<&WindowSill> {
        self.sill_interior.as_ref()
    }

    /// The sill outside; `None` while it is switched off.
    pub fn sill_exterior(&self) -> Option<&WindowSill> {
        self.sill_exterior.as_ref()
    }
}

impl WindowFrame {
    /// The widths of the frame in the view (Ansichtsbreite, metres): top, bottom, left and
    /// right, left and right seen from outside; four times the same while they are coupled.
    pub fn widths(&self) -> [f64; 4] {
        self.widths
    }

    /// The depth of the frame across the wall (metres).
    pub fn depth(&self) -> f64 {
        self.depth
    }

    /// ID of its Building Material; `None` without one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of its Building Material; `None` without one or if it does not exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }
}

impl WindowGlazing {
    /// The thickness of the glass (metres).
    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// The number of panes, 1, 2 or 3: information only.
    pub fn panes(&self) -> u32 {
        self.panes
    }

    /// ID of its Building Material; `None` without one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of its Building Material, which makes the glass transparent in 3D;
    /// `None` without one or if it does not exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }
}

impl WindowSill {
    /// How far the sill reaches beyond the face of the wall (Ausladung, metres).
    pub fn projection(&self) -> f64 {
        self.projection
    }

    /// Its thickness (metres), up from the bottom of the rough opening.
    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// How far it reaches beyond the rough opening on either side (metres).
    pub fn side_overhang(&self) -> f64 {
        self.side_overhang
    }

    /// ID of its Building Material; `None` without one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of its Building Material; `None` without one or if it does not exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }
}

/// The width of the sash (Flügelrahmen) of a field that opens, in the view (metres), as deep
/// as the frame: no field of the window (#341).
const SASH_WIDTH: f64 = 0.05;

/// The division of the frame of a window (Teilung, #341, `parameters.division`): its
/// mullions (Pfosten) and transoms (Kämpfer) and the fields between them and the frame. All
/// lengths are in the frame size (Rahmenmaß): across from the left of the frame seen from
/// outside, up from its bottom.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowDivision {
    mullions: Vec<DivisionBar>,
    transoms: Vec<DivisionBar>,
    columns: Vec<[f64; 2]>,
    rows: Vec<[f64; 2]>,
    fields: Vec<Vec<DivisionField>>,
}

/// A mullion or a transom of a division: where its middle lies and how wide it is (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivisionBar {
    position: f64,
    width: f64,
}

/// How a field of a division opens (Öffnungsart, `operation`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldOperation {
    /// Does not open (`fixed`, fest).
    Fixed,
    /// Turns on its hinge (`turn`, Dreh).
    Turn,
    /// Turns and tilts (`tiltTurn`, Drehkipp).
    TiltTurn,
    /// Tilts on its bottom (`tilt`, Kipp).
    Tilt,
}

/// The side a field that turns hangs on (Anschlag, `hinge`), seen from outside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldHinge {
    Left,
    Right,
}

/// A field of a division: how it opens and where it lies between the frame and the mullions
/// and transoms.
#[derive(Debug, Clone, PartialEq)]
pub struct DivisionField {
    operation: FieldOperation,
    hinge: FieldHinge,
    across: [f64; 2],
    up: [f64; 2],
}

impl WindowDivision {
    /// The division of the window `json` with `frame`: its mullions and transoms while it is
    /// divided, the fields between them in the order of their positions, each with the
    /// operation and hinge of its place in the grid of the record, else fixed.
    fn of(json: &Value, frame: &WindowFrame) -> Self {
        let divided = is_divided(json);
        let bars = |key: &str| -> Vec<DivisionBar> {
            if !divided {
                return Vec::new();
            }
            division_bars(json, key)
                .into_iter()
                .map(|[position, width]| DivisionBar { position, width })
                .collect()
        };
        let [mullions, transoms] = ["mullions", "transoms"].map(bars);
        let [top, bottom, left, right] = frame.widths;
        let [frame_width, frame_height] = frame_size(json).unwrap_or([0.0, 0.0]);
        // The places between the sides of the frame and the bars, in the order of their
        // positions.
        let places = |bars: &[DivisionBar], from: f64, to: f64| {
            let mut extents: Vec<[f64; 2]> = bars.iter().map(DivisionBar::extent).collect();
            extents.sort_by(|a, b| a[0].total_cmp(&b[0]));
            let mut edge = from;
            let mut places = Vec::new();
            for [start, end] in extents {
                places.push([edge, start].map(round_coordinate));
                edge = end;
            }
            places.push([edge, to].map(round_coordinate));
            places
        };
        let columns = places(&mullions, left, frame_width - right);
        let rows = places(&transoms, bottom, frame_height - top);
        let grid = if divided { division_grid(json) } else { None };
        let fields = rows
            .iter()
            .enumerate()
            .map(|(row, &up)| {
                columns
                    .iter()
                    .enumerate()
                    .map(|(column, &across)| {
                        let cell = grid
                            .and_then(|grid| grid.get(row)?.as_array()?.get(column))
                            .unwrap_or(&Value::Null);
                        let text = |key: &str| cell.get(key).and_then(Value::as_str);
                        DivisionField {
                            operation: text("operation")
                                .and_then(FieldOperation::from_value)
                                .unwrap_or(FieldOperation::Fixed),
                            hinge: match text("hinge") {
                                Some("right") => FieldHinge::Right,
                                _ => FieldHinge::Left,
                            },
                            across,
                            up,
                        }
                    })
                    .collect()
            })
            .collect();
        Self {
            mullions,
            transoms,
            columns,
            rows,
            fields,
        }
    }

    /// The mullions, in the order of the record.
    pub fn mullions(&self) -> &[DivisionBar] {
        &self.mullions
    }

    /// The transoms, in the order of the record.
    pub fn transoms(&self) -> &[DivisionBar] {
        &self.transoms
    }

    /// Where the columns of fields lie across the frame, from its left seen from outside:
    /// between its sides and the mullions, in the order of their positions.
    pub fn columns(&self) -> &[[f64; 2]] {
        &self.columns
    }

    /// Where the rows of fields lie up the frame, from its bottom: between its bottom and top
    /// and the transoms, in the order of their positions.
    pub fn rows(&self) -> &[[f64; 2]] {
        &self.rows
    }

    /// The fields, row by row from the bottom, each row from the left seen from outside: one
    /// per place between the mullions and transoms.
    pub fn fields(&self) -> &[Vec<DivisionField>] {
        &self.fields
    }
}

impl DivisionBar {
    /// Where its middle lies (metres): from the left of the frame seen from outside for a
    /// mullion, above its bottom for a transom.
    pub fn position(&self) -> f64 {
        self.position
    }

    /// Its width in the view (metres).
    pub fn width(&self) -> f64 {
        self.width
    }

    /// From where to where it reaches: its position less and plus half its width, rounded
    /// to 1e-9 m.
    pub fn extent(&self) -> [f64; 2] {
        [
            self.position - self.width / 2.0,
            self.position + self.width / 2.0,
        ]
        .map(round_coordinate)
    }
}

impl FieldOperation {
    /// The operation named so in a record: `fixed`, `turn`, `tiltTurn` or `tilt`.
    pub fn from_value(value: &str) -> Option<Self> {
        match value {
            "fixed" => Some(Self::Fixed),
            "turn" => Some(Self::Turn),
            "tiltTurn" => Some(Self::TiltTurn),
            "tilt" => Some(Self::Tilt),
            _ => None,
        }
    }

    /// Whether a field of it opens and so has a sash.
    pub fn opens(self) -> bool {
        self != Self::Fixed
    }
}

impl DivisionField {
    pub fn operation(&self) -> FieldOperation {
        self.operation
    }

    /// The side it hangs on, seen from outside, for a field that turns (`left` without one);
    /// `None` for a fixed field and one that only tilts.
    pub fn hinge(&self) -> Option<FieldHinge> {
        matches!(
            self.operation,
            FieldOperation::Turn | FieldOperation::TiltTurn
        )
        .then_some(self.hinge)
    }

    /// From where to where it reaches across the frame, from its left seen from outside.
    pub fn across(&self) -> [f64; 2] {
        self.across
    }

    /// From where to where it reaches up the frame, from its bottom.
    pub fn up(&self) -> [f64; 2] {
        self.up
    }

    /// The width of its sash (Flügelrahmen) round its glass for a field that opens, 5 cm;
    /// `None` for a fixed field, whose glass sits in the frame.
    pub fn sash_width(&self) -> Option<f64> {
        self.operation.opens().then_some(SASH_WIDTH)
    }

    /// Where its glass lies, across and up: the field less its sash on every side.
    pub fn glass(&self) -> [[f64; 2]; 2] {
        let sash = self.sash_width().unwrap_or(0.0);
        [self.across, self.up].map(|[from, to]| [from + sash, to - sash].map(round_coordinate))
    }
}

/// The parts of a door (#335, #336), as its fields resolve them (`door/fields.rs`): a hinged
/// door with one or two leaves, its hinge side and swing side, its leaf with an undercut and
/// a handle, its frame and its swing symbol in the floor plan.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorParts {
    kind: DoorKind,
    hinge_side: WallSide,
    swing_side: WallSide,
    clear_size: [f64; 2],
    leaf_widths: Vec<f64>,
    undercut: f64,
    handle: bool,
    leaf: DoorLeaf,
    frame: DoorFrame,
    swing_symbol: SwingSymbol,
    sliding: Option<Sliding>,
}

/// Whether a door has one leaf or two, or one that slides (`parameters.doorKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorKind {
    Single,
    /// An active leaf (Gangflügel) at the hinge side and a standing leaf (Standflügel) at the
    /// other jamb, both opening to the swing side.
    Double,
    /// A sliding door (Schiebetür, #442): one leaf that runs ([`DoorParts::sliding`]) instead
    /// of swinging; it has no hinge side, no direction after DIN and no swing symbol.
    Sliding,
}

/// How a sliding door runs (`parameters.slidingKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlidingKind {
    /// Vor der Wand: the leaf runs on the face of the wall on the swing side of the door, in
    /// front of the opening, and does not touch the wall.
    Surface,
    /// In die Wand (#443): the leaf runs into a pocket inside the wall beside the opening
    /// ([`Sliding::pocket`]).
    Pocket,
}

/// The slide of a sliding door (`parameters.slidingKind`, `slideTo`, `overlap`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sliding {
    kind: SlidingKind,
    slide_to: WallSide,
    overlap: f64,
    pocket: Option<WallPocket>,
}

/// The wall pocket (Wandtasche, #443) of a pocket door: a cavity inside its wall beside the
/// opening on the side its leaf runs to, as high as the opening, as long as the leaf (the
/// opening and the overlap) and as thick as the leaf and the clearance of the Project Settings
/// on either side, round the middle of the wall. Positions along run along the chord of the
/// opening from its end nearer the start of the axis of the wall (metres), across like
/// [`OpeningParameters::wall_faces`] towards the left of the axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WallPocket {
    along: [f64; 2],
    along_in_wall: Option<[f64; 2]>,
    across: [f64; 2],
}

/// What a leaf is made of (`parameters.leaf.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeafKind {
    Plain,
    /// With a glazed cutout ([`DoorLeaf::cutout`]).
    GlazedCutout,
    /// All of glass, its Building Material that of the leaf.
    AllGlass,
    /// With panels sunk into either face ([`DoorLeaf::panels`], #444).
    Panelled,
}

/// The kind of the frame of a door (`parameters.doorFrame.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoorFrameKind {
    /// Blockzarge, as deep as `doorFrame.depth`, at the installation position.
    Block,
    /// Umfassungszarge, from face to face of the wall.
    Wraparound,
}

/// How the swing arc is drawn (`parameters.swingSymbol.arc`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwingArc {
    Solid,
    Dashed,
    None,
}

/// The leaf of a door (`parameters.leaf`), closed in 3D; a double door has two alike.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorLeaf {
    kind: LeafKind,
    thickness: f64,
    material: Option<String>,
    surface: Option<String>,
    cutout: Option<LeafCutout>,
    panels: Option<LeafPanels>,
}

/// The panels of a panelled leaf (`parameters.leaf.panels`, #444), in each leaf alike: in rows
/// and columns between stiles (Friese) of one width round and between them, each sunk as deep
/// into either face.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafPanels {
    rows: u32,
    columns: u32,
    stile_width: f64,
    depth: f64,
}

/// The glazed cutout of a leaf (`parameters.leaf.cutout`), in each leaf alike from its hinge
/// edge.
#[derive(Debug, Clone, PartialEq)]
pub struct LeafCutout {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    material: Option<String>,
    surface: Option<String>,
}

/// The frame of a door (`parameters.doorFrame`), at its jambs and its head.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorFrame {
    kind: DoorFrameKind,
    width: f64,
    depth: f64,
    material: Option<String>,
    surface: Option<String>,
}

/// The symbol of the door in the floor plan (`parameters.swingSymbol`): each leaf opened by
/// its angle with its swing arc.
#[derive(Debug, Clone, PartialEq)]
pub struct SwingSymbol {
    angle: f64,
    arc: SwingArc,
    pen: Option<u32>,
}

impl DoorParts {
    /// The parts of the door `json` in `snapshot`, whose Building Materials give their
    /// Surfaces; the depth of a wraparound frame is that of the field until the wall gives
    /// its own.
    fn of(snapshot: &ProjectSnapshot, json: &Value) -> Self {
        let side = |key: &str| {
            WallSide::from_value(door_fields::side_of(key, json)).unwrap_or(WallSide::Left)
        };
        let text = |key: &str| match door_fields::value_of(key, json) {
            Some(ParameterValue::Text(text)) => text,
            _ => String::new(),
        };
        let length = |key: &str| door_fields::length_of(key, json);
        let leaf_material = door_fields::material_of("leaf.materialRef", json);
        let frame_material = door_fields::material_of("doorFrame.materialRef", json);
        let leaf_kind = match text(door_fields::LEAF_KIND).as_str() {
            "glazedCutout" => LeafKind::GlazedCutout,
            "allGlass" => LeafKind::AllGlass,
            door_fields::PANELLED => LeafKind::Panelled,
            _ => LeafKind::Plain,
        };
        let cutout = (leaf_kind == LeafKind::GlazedCutout).then(|| {
            let material = door_fields::material_of("leaf.cutout.glazing", json);
            LeafCutout {
                x: length("leaf.cutout.x"),
                y: length("leaf.cutout.y"),
                width: length("leaf.cutout.width"),
                height: length("leaf.cutout.height"),
                surface: material_surface(snapshot, material.as_deref()),
                material,
            }
        });
        // Rows and columns are whole numbers; fewer than 1 is an error of their bounds.
        let count = |key: &str| length(key).max(0.0) as u32;
        let panels = (leaf_kind == LeafKind::Panelled).then(|| LeafPanels {
            rows: count("leaf.panels.rows"),
            columns: count("leaf.panels.columns"),
            stile_width: length("leaf.panels.stileWidth"),
            depth: length("leaf.panels.depth"),
        });
        Self {
            kind: door_fields::door_kind(json),
            hinge_side: side(door_fields::HINGE_SIDE),
            swing_side: side(door_fields::SWING_SIDE),
            clear_size: door_fields::clear_size(json).unwrap_or([0.0, 0.0]),
            leaf_widths: door_fields::leaf_widths(json).unwrap_or_default(),
            undercut: length("undercut"),
            handle: door_fields::value_of("handle", json) == Some(ParameterValue::Switch(true)),
            leaf: DoorLeaf {
                kind: leaf_kind,
                thickness: length("leaf.thickness"),
                surface: material_surface(snapshot, leaf_material.as_deref()),
                material: leaf_material,
                cutout,
                panels,
            },
            frame: DoorFrame {
                kind: match text(door_fields::FRAME_KIND).as_str() {
                    "wraparound" => DoorFrameKind::Wraparound,
                    _ => DoorFrameKind::Block,
                },
                width: length("doorFrame.width"),
                depth: length("doorFrame.depth"),
                surface: material_surface(snapshot, frame_material.as_deref()),
                material: frame_material,
            },
            sliding: door_fields::sliding_kind(json).map(|kind| Sliding {
                kind,
                slide_to: side(door_fields::SLIDE_TO),
                overlap: length(door_fields::OVERLAP),
                // Set with the wall (`opening_parameters_of`).
                pocket: None,
            }),
            swing_symbol: SwingSymbol {
                angle: length("swingSymbol.angle"),
                arc: match text("swingSymbol.arc").as_str() {
                    "dashed" => SwingArc::Dashed,
                    "none" => SwingArc::None,
                    _ => SwingArc::Solid,
                },
                pen: match door_fields::value_of("swingSymbol.pen", json) {
                    Some(ParameterValue::Number(pen)) if pen >= 1.0 => Some(pen as u32),
                    _ => None,
                },
            },
        }
    }

    /// The Building Materials of the parts, leaf, glazing of its cutout, then frame, for the
    /// cache key.
    fn materials(&self) -> Vec<String> {
        [
            self.leaf.material.clone(),
            self.leaf
                .cutout
                .as_ref()
                .and_then(|cutout| cutout.material.clone()),
            self.frame.material.clone(),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// One leaf or two (#336).
    pub fn kind(&self) -> DoorKind {
        self.kind
    }

    /// The hinge side (Bandseite): `Left` for the hinge at the edge of the opening nearer the
    /// start of the axis of the wall, `Right` for the one nearer its end; of a double door the
    /// jamb of its active leaf, the standing leaf hangs at the other one.
    pub fn hinge_side(&self) -> WallSide {
        self.hinge_side
    }

    /// The side of the wall the leaf opens to (Aufschlagseite).
    pub fn swing_side(&self) -> WallSide {
        self.swing_side
    }

    /// The clear size (lichtes Maß), width and height: the rough opening less the installation
    /// gap and the frame on either side and at the head (metres), of a double door the width
    /// of its active leaf; computed, never stored.
    pub fn clear_size(&self) -> [f64; 2] {
        self.clear_size
    }

    /// The widths of the leaves between the jambs (metres): one, or of a double door the
    /// active leaf by its share (`activeLeafShare`), then the standing leaf (#336).
    pub fn leaf_widths(&self) -> &[f64] {
        &self.leaf_widths
    }

    /// The undercut (Bodenluft, metres): how far the leaves stay above the threshold.
    pub fn undercut(&self) -> f64 {
        self.undercut
    }

    /// Whether the active leaf has a handle on either face.
    pub fn handle(&self) -> bool {
        self.handle
    }

    pub fn leaf(&self) -> &DoorLeaf {
        &self.leaf
    }

    pub fn frame(&self) -> &DoorFrame {
        &self.frame
    }

    pub fn swing_symbol(&self) -> &SwingSymbol {
        &self.swing_symbol
    }

    /// How a sliding door runs; `None` for a hinged door (#442).
    pub fn sliding(&self) -> Option<&Sliding> {
        self.sliding.as_ref()
    }
}

impl Sliding {
    pub fn kind(&self) -> SlidingKind {
        self.kind
    }

    /// The direction the leaf runs to (`slideTo`): `Left` to the start of the axis of the
    /// wall, `Right` to its end.
    pub fn slide_to(&self) -> WallSide {
        self.slide_to
    }

    /// How far the leaf covers the rough opening beyond either edge (metres).
    pub fn overlap(&self) -> f64 {
        self.overlap
    }

    /// How far the leaf runs from the closed position to the open one for a rough opening
    /// `opening_width` wide (metres, rounded to 1e-9 m): in front of the wall the opening and
    /// the overlap, so that it leaves the opening free; into the wall the opening, from the
    /// far edge of the opening into its pocket (#443).
    pub fn travel(&self, opening_width: f64) -> f64 {
        match self.kind {
            SlidingKind::Surface => sliding::travel(opening_width, self.overlap),
            SlidingKind::Pocket => round_coordinate(opening_width),
        }
    }

    /// The pocket in the wall of a door that runs into it; `None` for one in front of the
    /// wall and for one whose wall has no readable faces (#443).
    pub fn pocket(&self) -> Option<&WallPocket> {
        self.pocket.as_ref()
    }
}

impl WallPocket {
    /// The pocket from and to `along` the axis of the wall `host_json` (metres from its start)
    /// and from and to `across`, for an opening whose end nearer the start lies `from` along
    /// the axis.
    fn new(along: [f64; 2], across: [f64; 2], from: f64, host_json: &Value) -> Self {
        let relative = |[start, end]: [f64; 2]| [start - from, end - from].map(round_coordinate);
        let along_in_wall = wall_axis_length(host_json).and_then(|length| {
            let [start, end] = [along[0].max(0.0), along[1].min(length)];
            (end - start > 1e-9).then(|| relative([start, end]))
        });
        Self {
            along: relative(along),
            along_in_wall,
            across,
        }
    }

    /// From and to where the pocket lies along the chord of the opening, from its end nearer
    /// the start of the axis (metres): past its other end, or before this one.
    pub fn along(&self) -> [f64; 2] {
        self.along
    }

    /// The part of [`Self::along`] within the length of the wall, where the pocket is a cavity
    /// in it; `None` for a pocket wholly beyond the wall (ADR 0018).
    pub fn along_in_wall(&self) -> Option<[f64; 2]> {
        self.along_in_wall
    }

    /// Its faces across the axis towards its left (metres), the one nearer the right face of
    /// the wall first.
    pub fn across(&self) -> [f64; 2] {
        self.across
    }
}

impl DoorLeaf {
    /// Plain, with a glazed cutout or all of glass (#336).
    pub fn kind(&self) -> LeafKind {
        self.kind
    }

    /// The thickness of the leaf (metres).
    pub fn thickness(&self) -> f64 {
        self.thickness
    }

    /// ID of its Building Material; `None` without one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of its Building Material; `None` without one or if it does not exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }

    /// The glazed cutout; `None` for another kind of leaf.
    pub fn cutout(&self) -> Option<&LeafCutout> {
        self.cutout.as_ref()
    }

    /// The panels; `None` for another kind of leaf (#444).
    pub fn panels(&self) -> Option<&LeafPanels> {
        self.panels.as_ref()
    }

    /// ID of the Surface of the glass of the leaf: of the glazing of its cutout, of the
    /// Building Material of a leaf all of glass; `None` for a plain or panelled leaf and
    /// without one.
    pub fn glass_surface(&self) -> Option<&str> {
        match self.kind {
            LeafKind::Plain | LeafKind::Panelled => None,
            LeafKind::GlazedCutout => self.cutout.as_ref()?.surface(),
            LeafKind::AllGlass => self.surface(),
        }
    }
}

impl LeafCutout {
    /// From the hinge edge of the leaf to the cutout (metres).
    pub fn x(&self) -> f64 {
        self.x
    }

    /// From the bottom of the leaf to the cutout (metres).
    pub fn y(&self) -> f64 {
        self.y
    }

    pub fn width(&self) -> f64 {
        self.width
    }

    pub fn height(&self) -> f64 {
        self.height
    }

    /// ID of the Building Material of its glazing; `None` without one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of that Building Material; `None` without one or if it does not
    /// exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }
}

impl LeafPanels {
    /// How many rows of panels, from the bottom of the leaf up.
    pub fn rows(&self) -> u32 {
        self.rows
    }

    /// How many columns of panels, along the leaf.
    pub fn columns(&self) -> u32 {
        self.columns
    }

    /// The width of the stiles (Friese) round and between the panels (metres).
    pub fn stile_width(&self) -> f64 {
        self.stile_width
    }

    /// How deep each panel is sunk into either face of the leaf (metres).
    pub fn depth(&self) -> f64 {
        self.depth
    }
}

impl DoorFrame {
    /// Block or wraparound frame (#336).
    pub fn kind(&self) -> DoorFrameKind {
        self.kind
    }

    /// The width of the frame in the view (Ansichtsbreite, metres), at the jambs and the head.
    pub fn width(&self) -> f64 {
        self.width
    }

    /// The depth of the frame across the wall (metres); of a wraparound frame the thickness
    /// of the wall at the opening.
    pub fn depth(&self) -> f64 {
        self.depth
    }

    /// ID of its Building Material; `None` without one.
    pub fn material(&self) -> Option<&str> {
        self.material.as_deref()
    }

    /// ID of the Surface of its Building Material; `None` without one or if it does not exist.
    pub fn surface(&self) -> Option<&str> {
        self.surface.as_deref()
    }
}

impl SwingSymbol {
    /// The opening angle of each leaf in the floor plan (degrees, up to 180).
    pub fn angle(&self) -> f64 {
        self.angle
    }

    /// Whether the swing arc is solid, dashed or not drawn.
    pub fn arc(&self) -> SwingArc {
        self.arc
    }

    /// The pen of the symbol; `None` for the pen of the contour of the wall.
    pub fn pen(&self) -> Option<u32> {
        self.pen
    }
}

/// The Surface of the Building Material `material`, if both exist.
fn material_surface(snapshot: &ProjectSnapshot, material: Option<&str>) -> Option<String> {
    let material = snapshot.cad_attribute_of(CadAttributeKind::BuildingMaterial, material?)?;
    string_field(material.json(), "surfaceRef")
        .filter(|surface| {
            snapshot
                .cad_attribute_of(CadAttributeKind::Surface, surface)
                .is_some()
        })
        .map(str::to_string)
}

/// The entries of the Building Materials `materials` and of their Surfaces, as text for the
/// derivation input of the opening: what its parts look like besides its record.
fn materials_derivation_input(snapshot: &ProjectSnapshot, materials: &[String]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    let mut input = String::new();
    for id in materials {
        if seen.contains(&id.as_str()) {
            continue;
        }
        seen.push(id);
        let Some(material) = snapshot.cad_attribute_of(CadAttributeKind::BuildingMaterial, id)
        else {
            continue;
        };
        let surface = string_field(material.json(), "surfaceRef")
            .and_then(|surface| snapshot.cad_attribute_of(CadAttributeKind::Surface, surface));
        for entry in std::iter::once(material).chain(surface) {
            input.push_str(&format!("\n# cad {}\n{}", entry.id(), entry.json()));
        }
    }
    input
}

/// The wall faces `[right, left]` across the axis as `[exterior, interior]` for the exterior
/// side `side`.
fn exterior_and_interior([right, left]: [f64; 2], side: WallSide) -> [f64; 2] {
    match side {
        WallSide::Left => [left, right],
        WallSide::Right => [right, left],
    }
}

/// The exterior and the interior face of a frame `depth` deep in the wall `host_json` by the
/// installation position of the opening `json` whose exterior lies on the side `side` (see
/// [`OpeningParameters::inset_faces`]); `None` if the layers of the wall are unreadable.
fn inset_faces(
    snapshot: &ProjectSnapshot,
    host_json: &Value,
    json: &Value,
    side: WallSide,
    depth: f64,
) -> Option<[f64; 2]> {
    let [exterior, interior] = exterior_and_interior(wall_faces(snapshot, host_json)?, side);
    // Towards the interior across the axis.
    let inwards = match side {
        WallSide::Left => -1.0,
        WallSide::Right => 1.0,
    };
    let (reference, offset) = installation_position(json);
    let from_exterior = |face: f64| {
        let outer = face + inwards * offset;
        [outer, outer + inwards * depth]
    };
    let faces = match reference.as_str() {
        "exterior" => from_exterior(exterior),
        "interior" => {
            let inner = interior - inwards * offset;
            [inner - inwards * depth, inner]
        }
        "core" => from_exterior(core_outside(
            &wall_layers(snapshot, host_json)?,
            exterior,
            side,
        )),
        _ => {
            let middle = (exterior + interior) / 2.0 + inwards * offset;
            [
                middle - inwards * depth / 2.0,
                middle + inwards * depth / 2.0,
            ]
        }
    };
    Some(faces.map(round_coordinate))
}

/// Where the outside of the core layers of a wall with `layers` (from its left face) lies
/// across its axis: the exterior face of its first core layer from the exterior face
/// `exterior` on the side `side`; that face without a core layer.
fn core_outside(layers: &[WallLayer], exterior: f64, side: WallSide) -> f64 {
    if !layers.iter().any(|layer| layer.kind() == LayerKind::Core) {
        return exterior;
    }
    let from_exterior: Vec<&WallLayer> = match side {
        WallSide::Left => layers.iter().collect(),
        WallSide::Right => layers.iter().rev().collect(),
    };
    let outside: f64 = from_exterior
        .into_iter()
        .take_while(|layer| layer.kind() != LayerKind::Core)
        .map(WallLayer::thickness)
        .sum();
    match side {
        WallSide::Left => exterior - outside,
        WallSide::Right => exterior + outside,
    }
}
