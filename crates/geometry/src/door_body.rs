//! The body of a door (#335, ADR 0006): its block frame (Blockzarge) and its closed leaf as
//! extrusions, boxes in the frame of reference of its wall, together one solid and one
//! display mesh with the ID of the door; and its pieces of the floor plan, analytically like
//! the window's: the cut frame, and the symbol of the leaf opened square to the wall with its
//! swing arc on the swing side. The door stays flat: in an arc wall it stands on the chord
//! between its ends on the arc. The hole it sits in is the wall's ([`crate::WallOpening`]).

use std::f64::consts::FRAC_PI_2;

use project_kernel::{OpeningParameters, WallSide};

use crate::contract::CHORD_TOLERANCE;
use crate::{
    DisplayMesh, FaceNames, GeometryEngine, GeometryError, PlanLine, PlanLineKind, Profile,
    Segment, Solid,
};

/// A door from the Project Kernel's typed opening parameters, in neutral types: where its
/// rough opening lies in its wall, its sides and the sizes of its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct DoorBody {
    /// ID of the door's 3D Object.
    pub entity_id: String,
    /// The two ends of the rough opening on the axis of the wall in plan, the one nearer the
    /// start first; the door stands on their chord.
    pub ends: [[f64; 2]; 2],
    /// The z of the floor of the wall (metres), which `bottom` and `top` are measured from.
    pub floor: f64,
    /// Height of the bottom and of the top of the rough opening above the floor (metres).
    pub bottom: f64,
    pub top: f64,
    /// The installation gap (metres) between the rough opening and the frame at its jambs
    /// and its head.
    pub installation_gap: f64,
    /// The faces of the frame across the axis towards its left (metres), by its installation
    /// position.
    pub inset_faces: [f64; 2],
    /// The width of the frame in the view, at its jambs and its head (metres).
    pub frame_width: f64,
    /// The thickness of the leaf (metres).
    pub leaf_thickness: f64,
    /// The edge of the opening with the hinge: `Left` the one at the first end.
    pub hinge_side: WallSide,
    /// The side of the wall the leaf opens to.
    pub swing_side: WallSide,
}

impl From<&OpeningParameters> for DoorBody {
    /// The body of the door `opening`; a window has no parts of a door and so a frame and a
    /// leaf of no size.
    fn from(opening: &OpeningParameters) -> Self {
        let parts = opening.door();
        Self {
            entity_id: opening.entity_id().to_string(),
            ends: opening.ends(),
            floor: opening.floor(),
            bottom: opening.bottom(),
            top: opening.top(),
            installation_gap: opening.installation_gap(),
            inset_faces: opening.inset_faces(),
            frame_width: parts.map_or(0.0, |parts| parts.frame().width()),
            leaf_thickness: parts.map_or(0.0, |parts| parts.leaf().thickness()),
            hinge_side: parts.map_or(WallSide::Left, |parts| parts.hinge_side()),
            swing_side: parts.map_or(WallSide::Left, |parts| parts.swing_side()),
        }
    }
}

/// One part of the door: a box along the chord from and to `along` (metres from its first
/// end), across the axis from and to `across`, up from and to `up` (absolute z), whose faces
/// all carry `name`.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    name: &'static str,
    along: [f64; 2],
    across: [f64; 2],
    up: [f64; 2],
}

impl DoorBody {
    /// The parts of the door, in the order of their names: the two jambs and the head of the
    /// block frame (`door-frame`), the jambs from the bottom of the rough opening up to the
    /// head; and the closed leaf (`leaf`) inside the frame, flush with the face of the frame
    /// on the swing side.
    fn parts(&self) -> Vec<Part> {
        let length = self.chord_length();
        let [gap, width] = [self.installation_gap, self.frame_width];
        let [bottom, top] = [self.floor + self.bottom, self.floor + self.top - gap];
        let [outer, inner] = self.inset_faces;
        let across = [outer.min(inner), outer.max(inner)];
        let frame = |along: [f64; 2], up: [f64; 2]| Part {
            name: "door-frame",
            along,
            across,
            up,
        };
        let [inside_from, inside_to] = [gap + width, length - gap - width];
        let leaf_across = match self.swing_side {
            WallSide::Left => [across[1] - self.leaf_thickness, across[1]],
            WallSide::Right => [across[0], across[0] + self.leaf_thickness],
        };
        let mut parts = vec![
            frame([gap, inside_from], [bottom, top]),
            frame([inside_to, length - gap], [bottom, top]),
            frame([inside_from, inside_to], [top - width, top]),
            Part {
                name: "leaf",
                along: [inside_from, inside_to],
                across: leaf_across,
                up: [bottom, top - width],
            },
        ];
        parts.retain(|part| {
            [part.along, part.across, part.up]
                .iter()
                .all(|[from, to]| to - from >= 1e-6)
        });
        parts
    }

    /// The solid of the door: the union of its parts, each an extrusion whose faces carry the
    /// name of the part (ADR 0007); `None` for a door without any.
    pub fn solid(&self) -> Option<Solid> {
        self.parts()
            .iter()
            .map(|part| self.extrusion(part))
            .reduce(|first, second| Solid::Union(Box::new(first), Box::new(second)))
    }

    /// The display mesh of the door with its ID, its triangles grouped by the names of its
    /// parts; none for a door without parts.
    pub fn display_mesh(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Option<DisplayMesh>, GeometryError> {
        self.solid()
            .map(|solid| engine.tessellate(&solid, &self.entity_id))
            .transpose()
    }

    /// The lines of the floor plan of the door with the cut plane at the height `cut_z`
    /// (absolute z): the outline of each part of the frame the plane cuts as contour, of each
    /// below it as view line, nothing of those above it, each outline closed; then, while the
    /// plane passes through the opening, the symbol (`Symbol`): the leaf opened square to the
    /// wall as a line from its hinge, on the face of the frame on the swing side, as long as
    /// the leaf is wide, and the swing arc round the hinge from its end to the closed leaf at
    /// the other jamb, its chords no farther than 1 mm from it. The closed leaf is not drawn.
    pub fn plan_lines(&self, cut_z: f64) -> Vec<PlanLine> {
        let parts = self.parts();
        let mut lines: Vec<PlanLine> = parts
            .iter()
            .filter(|part| part.name == "door-frame")
            .filter_map(|part| {
                let kind = if part.up[1] <= cut_z {
                    PlanLineKind::View
                } else if part.up[0] <= cut_z {
                    PlanLineKind::Contour
                } else {
                    return None;
                };
                let mut points = self.outline(part);
                points.push(points[0]);
                Some(PlanLine { kind, points })
            })
            .collect();
        let Some(leaf) = parts.iter().find(|part| part.name == "leaf") else {
            return lines;
        };
        if !(self.floor + self.bottom <= cut_z && cut_z < self.floor + self.top) {
            return lines;
        }
        let radius = leaf.along[1] - leaf.along[0];
        // The hinge at its jamb and the way to the other one, along the chord.
        let (hinge, closed) = match self.hinge_side {
            WallSide::Left => (leaf.along[0], 1.0),
            WallSide::Right => (leaf.along[1], -1.0),
        };
        let (face, opened) = match self.swing_side {
            WallSide::Left => (leaf.across[1], 1.0),
            WallSide::Right => (leaf.across[0], -1.0),
        };
        lines.push(PlanLine {
            kind: PlanLineKind::Symbol,
            points: vec![
                self.point(hinge, face),
                self.point(hinge, face + opened * radius),
            ],
        });
        // Enough chords that each lies within the tolerance of the arc.
        let step = 2.0 * (1.0 - CHORD_TOLERANCE / radius).clamp(-1.0, 1.0).acos();
        let count = (FRAC_PI_2 / step).ceil().max(1.0) as usize;
        lines.push(PlanLine {
            kind: PlanLineKind::Symbol,
            points: (0..=count)
                .map(|index| {
                    let angle = FRAC_PI_2 * index as f64 / count as f64;
                    self.point(
                        hinge + closed * radius * angle.sin(),
                        face + opened * radius * angle.cos(),
                    )
                })
                .collect(),
        });
        lines
    }

    /// The length of the chord between the ends (metres).
    fn chord_length(&self) -> f64 {
        let [from, to] = self.ends;
        (to[0] - from[0]).hypot(to[1] - from[1])
    }

    /// The point `along` the chord from its first end and `across` it towards its left.
    fn point(&self, along: f64, across: f64) -> [f64; 2] {
        let [from, to] = self.ends;
        let length = self.chord_length();
        let direction = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        [
            from[0] + direction[0] * along - direction[1] * across,
            from[1] + direction[1] * along + direction[0] * across,
        ]
    }

    /// The four corners of `part` in plan, counter-clockwise.
    fn outline(&self, part: &Part) -> Vec<[f64; 2]> {
        let [[a0, a1], [c0, c1]] = [part.along, part.across];
        vec![
            self.point(a0, c0),
            self.point(a1, c0),
            self.point(a1, c1),
            self.point(a0, c1),
        ]
    }

    /// The extrusion of `part`: its outline in plan extruded up from its bottom to its top.
    fn extrusion(&self, part: &Part) -> Solid {
        let corners = self.outline(part);
        Solid::Extrude {
            profile: Profile {
                z: part.up[0],
                start: corners[0],
                segments: corners[1..]
                    .iter()
                    .chain([&corners[0]])
                    .map(|&end| Segment::Line { end })
                    .collect(),
            },
            vector: [0.0, 0.0, part.up[1] - part.up[0]],
            names: FaceNames {
                edges: vec![part.name.to_string(); 4],
                bottom: part.name.to_string(),
                top: part.name.to_string(),
            },
        }
    }
}
