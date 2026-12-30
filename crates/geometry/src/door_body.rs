//! The body of a door (#335, ADR 0006): its frame and its closed leaves as extrusions, boxes in
//! the frame of reference of its wall, together one solid and one display mesh with the ID of
//! the door; and its pieces of the floor plan, analytically like the window's: the cut frame,
//! and the symbol of each leaf opened by its angle with its swing arc on the swing side. The
//! door stays flat: in an arc wall it stands on the chord between its ends on the arc. The
//! hole it sits in is the wall's ([`crate::WallOpening`]). #336 adds the second leaf of a
//! double door, the leaf all of glass and the leaf with a glazed cutout, the undercut, the
//! handle, and the swing arc dashed or left out. #444 sinks the panels of a panelled leaf
//! into either face. #442 adds the sliding door in front of the wall (`door_body/sliding.rs`):
//! its closed leaf stands beside the wall without a frame, and its plan shows the leaf where
//! it runs to; #443 the sliding door into the wall, whose leaf stands in its pocket and whose
//! plan shows the pocket. #589 adds the simplified floor plan: the outline of the opening with
//! the symbol, without the frame.

mod sliding;

use project_kernel::{LeafKind, OpeningParameters, SwingArc, WallSide};

use crate::contract::CHORD_TOLERANCE;
use crate::{
    DisplayMesh, FaceNames, GeometryEngine, GeometryError, OpeningInWall, OpeningPocket, PlanLine,
    PlanLineKind, Profile, Segment, Solid,
};

/// The thickness of the glass in a glazed cutout, in the middle of the leaf (metres); at most
/// that of the leaf.
const CUTOUT_GLASS_THICKNESS: f64 = 0.01;

/// Where the handle sits on the active leaf: the height of its middle above the threshold, how
/// far it stays from the edge of the leaf away from the hinge and how long it is along the
/// leaf, how far it stands off each face and how high it is (metres).
const HANDLE_HEIGHT: f64 = 1.05;
const HANDLE_FROM_EDGE: f64 = 0.04;
const HANDLE_LENGTH: f64 = 0.12;
const HANDLE_DEPTH: f64 = 0.05;
const HANDLE_SIZE: f64 = 0.02;

/// A dashed swing arc: each dash and the gap after it, along the arc from the opened leaf
/// (metres).
const ARC_DASH: [f64; 2] = [0.05, 0.05];

/// By how much the cutout reaches beyond the faces of the leaf it is cut out of, and the
/// recess of a panel beyond the face it is sunk into (metres), so that it cuts cleanly.
const CUTOUT_OVERLAP: f64 = 0.001;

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
    /// position; of a wraparound frame the faces of the wall.
    pub inset_faces: [f64; 2],
    /// The width of the frame in the view, at its jambs and its head (metres).
    pub frame_width: f64,
    /// The thickness of the leaf (metres).
    pub leaf_thickness: f64,
    /// The edge of the opening with the hinge (of a double door that of its active leaf):
    /// `Left` the one at the first end.
    pub hinge_side: WallSide,
    /// The side of the wall the leaf opens to.
    pub swing_side: WallSide,
    /// The widths of the leaves (metres): one, or the active leaf from the hinge side, then
    /// the standing leaf at the other jamb (#336).
    pub leaf_widths: Vec<f64>,
    /// How far the leaves stay above the threshold (Bodenluft, metres).
    pub undercut: f64,
    /// Whether the active leaf has a handle.
    pub handle: bool,
    /// Plain, with a glazed cutout or all of glass.
    pub leaf_kind: LeafKind,
    /// The glazed cutout of each leaf: from its hinge edge and from its bottom, its width and
    /// its height (metres); `None` without one.
    pub cutout: Option<[f64; 4]>,
    /// The panels of each leaf of a panelled leaf (#444): how many rows and columns, then the
    /// width of the stiles round and between them and how deep each panel is sunk into either
    /// face (metres); `None` without them.
    pub panels: Option<([u32; 2], [f64; 2])>,
    /// The opening angle of each leaf in the floor plan (degrees).
    pub swing_angle: f64,
    /// How the swing arc is drawn.
    pub swing_arc: SwingArc,
    /// Where the long faces of the wall lie at the opening across the axis towards its left
    /// (metres), the left one first; a sliding door stands in front of one of them.
    pub wall_faces: [f64; 2],
    /// How a sliding door runs (#442); `None` for a hinged door, whose frame and leaves the
    /// other fields describe.
    pub sliding: Option<SlidingLeaf>,
}

/// The leaf of a sliding door in front of its wall (Schiebetür vor der Wand, #442), on the swing
/// side of the door; it has no frame and does not touch the wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlidingLeaf {
    /// The direction the leaf runs to: `Left` towards the first end of the opening, the one
    /// nearer the start of the axis of the wall, `Right` towards the second.
    pub slide_to: WallSide,
    /// How far the leaf covers the rough opening beyond either edge (metres).
    pub overlap: f64,
    /// How far it runs from its closed position to its open one (metres).
    pub travel: f64,
    /// The pocket in the wall the leaf runs into (#443): then the leaf stands in the middle of
    /// the pocket, closes against the far edge of the opening and stays by its overlap in the
    /// pocket. `None` for a leaf in front of the wall.
    pub pocket: Option<OpeningPocket>,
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
            leaf_widths: parts.map_or_else(Vec::new, |parts| parts.leaf_widths().to_vec()),
            undercut: parts.map_or(0.0, |parts| parts.undercut()),
            handle: parts.is_some_and(|parts| parts.handle()),
            leaf_kind: parts.map_or(LeafKind::Plain, |parts| parts.leaf().kind()),
            cutout: parts
                .and_then(|parts| parts.leaf().cutout())
                .map(|cutout| [cutout.x(), cutout.y(), cutout.width(), cutout.height()]),
            panels: parts.and_then(|parts| parts.leaf().panels()).map(|panels| {
                (
                    [panels.rows(), panels.columns()],
                    [panels.stile_width(), panels.depth()],
                )
            }),
            swing_angle: parts.map_or(90.0, |parts| parts.swing_symbol().angle()),
            swing_arc: parts.map_or(SwingArc::Solid, |parts| parts.swing_symbol().arc()),
            wall_faces: opening.wall_faces(),
            sliding: parts
                .and_then(|parts| parts.sliding())
                .map(|sliding| SlidingLeaf {
                    slide_to: sliding.slide_to(),
                    overlap: sliding.overlap(),
                    travel: sliding.travel(opening.width()),
                    pocket: sliding.pocket().map(OpeningPocket::from),
                }),
        }
    }
}

/// One part of the door: a box along the chord from and to `along` (metres from its first
/// end), across the axis from and to `across`, up from and to `up` (absolute z), whose faces
/// all carry `name`; less the boxes `cuts`, each along, across and up: the hole of a glazed
/// cutout through it, the recesses of its panels.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    name: &'static str,
    along: [f64; 2],
    across: [f64; 2],
    up: [f64; 2],
    cuts: Vec<[[f64; 2]; 3]>,
}

/// A leaf of the door in plan: where it lies along the chord and at which end its hinge is.
#[derive(Debug, Clone, Copy)]
struct Leaf {
    along: [f64; 2],
    /// `1.0` with the hinge at `along[0]`, `-1.0` with it at `along[1]`: the way from the
    /// hinge to the other edge.
    closing: f64,
}

impl Leaf {
    fn hinge(&self) -> f64 {
        if self.closing > 0.0 {
            self.along[0]
        } else {
            self.along[1]
        }
    }

    fn width(&self) -> f64 {
        self.along[1] - self.along[0]
    }
}

impl DoorBody {
    /// The leaves of the door along the chord inside the frame: the active one at the jamb of
    /// the hinge side with its width, then of a double door the standing one with its hinge at
    /// the other jamb, filling the rest.
    fn leaves(&self) -> Vec<Leaf> {
        let length = self.chord_length();
        let border = self.installation_gap + self.frame_width;
        let [from, to] = [border, length - border];
        let active = self.leaf_widths.first().copied().unwrap_or(to - from);
        let two = self.leaf_widths.len() > 1;
        match self.hinge_side {
            WallSide::Left if two => vec![
                Leaf {
                    along: [from, from + active],
                    closing: 1.0,
                },
                Leaf {
                    along: [from + active, to],
                    closing: -1.0,
                },
            ],
            WallSide::Left => vec![Leaf {
                along: [from, to],
                closing: 1.0,
            }],
            WallSide::Right if two => vec![
                Leaf {
                    along: [to - active, to],
                    closing: -1.0,
                },
                Leaf {
                    along: [from, to - active],
                    closing: 1.0,
                },
            ],
            WallSide::Right => vec![Leaf {
                along: [from, to],
                closing: -1.0,
            }],
        }
    }

    /// The parts of the door, in the order of their names: the two jambs and the head of the
    /// frame (`door-frame`), the jambs from the bottom of the rough opening up to the head;
    /// each closed leaf (`leaf`) inside the frame, flush with the face of the frame on the
    /// swing side, from its undercut up to the head, with the hole of its glazed cutout or the
    /// recesses of its panels; the glass (`leaf-glass`) of the cutouts, or the whole leaf of a
    /// leaf all of glass; and the handle (`handle`) of the active leaf on either face, near its
    /// edge away from the hinge.
    fn parts(&self) -> Vec<Part> {
        if let Some(sliding) = &self.sliding {
            return self.sliding_parts(sliding);
        }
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
            cuts: Vec::new(),
        };
        let [inside_from, inside_to] = [gap + width, length - gap - width];
        let leaf_across = match self.swing_side {
            WallSide::Left => [across[1] - self.leaf_thickness, across[1]],
            WallSide::Right => [across[0], across[0] + self.leaf_thickness],
        };
        let leaf_up = [bottom + self.undercut, top - width];
        let mut parts = vec![
            frame([gap, inside_from], [bottom, top]),
            frame([inside_to, length - gap], [bottom, top]),
            frame([inside_from, inside_to], [top - width, top]),
        ];
        let leaves = self.leaves();
        // The cutout of each leaf, along and up, from its hinge edge and its bottom.
        let cutout_of = |leaf: &Leaf| {
            let [x, y, width, height] = self.cutout?;
            let along = if leaf.closing > 0.0 {
                [leaf.along[0] + x, leaf.along[0] + x + width]
            } else {
                [leaf.along[1] - x - width, leaf.along[1] - x]
            };
            Some([along, [leaf_up[0] + y, leaf_up[0] + y + height]])
        };
        let glass = self.leaf_kind == LeafKind::AllGlass;
        for leaf in &leaves {
            let hole = cutout_of(leaf).map(|[along, up]| {
                let across = [
                    leaf_across[0] - CUTOUT_OVERLAP,
                    leaf_across[1] + CUTOUT_OVERLAP,
                ];
                [along, across, up]
            });
            parts.push(Part {
                name: if glass { "leaf-glass" } else { "leaf" },
                along: leaf.along,
                across: leaf_across,
                up: leaf_up,
                cuts: hole
                    .into_iter()
                    .chain(self.panel_recesses(leaf, leaf_across, leaf_up))
                    .collect(),
            });
        }
        let middle = (leaf_across[0] + leaf_across[1]) / 2.0;
        let half_glass = CUTOUT_GLASS_THICKNESS.min(self.leaf_thickness) / 2.0;
        for [along, up] in leaves.iter().filter_map(cutout_of) {
            parts.push(Part {
                name: "leaf-glass",
                along,
                across: [middle - half_glass, middle + half_glass],
                up,
                cuts: Vec::new(),
            });
        }
        if let Some(active) = leaves.first().filter(|_| self.handle) {
            let edge = if active.closing > 0.0 {
                active.along[1]
            } else {
                active.along[0]
            };
            let ends = [
                edge - active.closing * HANDLE_FROM_EDGE,
                edge - active.closing * (HANDLE_FROM_EDGE + HANDLE_LENGTH),
            ];
            let along = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            let height = bottom + HANDLE_HEIGHT;
            let up = [height - HANDLE_SIZE / 2.0, height + HANDLE_SIZE / 2.0];
            for across in [
                [leaf_across[0] - HANDLE_DEPTH, leaf_across[0]],
                [leaf_across[1], leaf_across[1] + HANDLE_DEPTH],
            ] {
                parts.push(Part {
                    name: "handle",
                    along,
                    across,
                    up,
                    cuts: Vec::new(),
                });
            }
        }
        parts.retain(|part| {
            [part.along, part.across, part.up]
                .iter()
                .all(|[from, to]| to - from >= 1e-6)
        });
        parts
    }

    /// The solid of the door: the union of its parts, each an extrusion whose faces carry the
    /// name of the part (ADR 0007), a leaf less the hole of its cutout or the recesses of its
    /// panels, whose faces carry its name too; `None` for a door without any.
    pub fn solid(&self) -> Option<Solid> {
        self.parts()
            .iter()
            .map(|part| {
                part.cuts
                    .iter()
                    .fold(self.extrusion(part), |solid, &[along, across, up]| {
                        let cut = self.extrusion(&Part {
                            name: part.name,
                            along,
                            across,
                            up,
                            cuts: Vec::new(),
                        });
                        Solid::Difference(Box::new(solid), Box::new(cut))
                    })
            })
            .reduce(|first, second| Solid::Union(Box::new(first), Box::new(second)))
    }

    /// The recesses of the panels of `leaf` (#444), each along, across and up: in rows from
    /// the bottom of the leaf at `up` and in columns along it, between stiles of their width
    /// round and between them, sunk by their depth into either face of the leaf at `across`
    /// and reaching a little beyond that face, so that they cut cleanly. None without panels
    /// and where they do not fit, which the check of the door reports (`panelsDoNotFit`).
    fn panel_recesses(&self, leaf: &Leaf, across: [f64; 2], up: [f64; 2]) -> Vec<[[f64; 2]; 3]> {
        let Some(([rows, columns], [stile, depth])) = self.panels else {
            return Vec::new();
        };
        if rows == 0 || columns == 0 || depth < 1e-6 || 2.0 * depth >= across[1] - across[0] {
            return Vec::new();
        }
        // The size of each of `count` panels between `count + 1` stiles over `[from, to]`.
        let size = |[from, to]: [f64; 2], count: u32| {
            (to - from - f64::from(count + 1) * stile) / f64::from(count)
        };
        let [width, height] = [size(leaf.along, columns), size(up, rows)];
        if width < 1e-6 || height < 1e-6 {
            return Vec::new();
        }
        let faces = [
            [across[0] - CUTOUT_OVERLAP, across[0] + depth],
            [across[1] - depth, across[1] + CUTOUT_OVERLAP],
        ];
        let mut recesses = Vec::new();
        for row in 0..rows {
            let bottom = up[0] + stile + f64::from(row) * (height + stile);
            for column in 0..columns {
                let start = leaf.along[0] + stile + f64::from(column) * (width + stile);
                for face in faces {
                    recesses.push([[start, start + width], face, [bottom, bottom + height]]);
                }
            }
        }
        recesses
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
    /// plane passes through the opening, the symbol (`Symbol`) of each leaf, the active one
    /// first: the leaf opened by the swing angle as a line from its hinge, on the face of the
    /// frame on the swing side, as long as the leaf is wide, and its swing arc round the hinge
    /// from its end to the closed leaf, its chords no farther than 1 mm from it; a dashed arc
    /// in dashes of 5 cm with 5 cm between them from the opened leaf, each a line of its own;
    /// no arc for `None`. The closed leaves are not drawn.
    pub fn plan_lines(&self, cut_z: f64) -> Vec<PlanLine> {
        self.plan_lines_between(cut_z, [None; 2])
    }

    /// [`DoorBody::plan_lines`], first the frame, then the leaves, in a wall whose floor plan
    /// ends at the faces `cut_off` (#588, `WallBody::plan_faces_cut_off`). The lines of a pocket,
    /// which lies in the wall, end there with it; the door itself, its frame, its leaves and
    /// their symbols, is drawn whole and where it is (#589).
    pub fn plan_lines_between(&self, cut_z: f64, cut_off: [Option<f64>; 2]) -> Vec<PlanLine> {
        let mut lines = self.frame_plan_lines(cut_z);
        lines.extend(self.leaf_plan_lines(cut_z, cut_off));
        lines
    }

    /// The lines of the simplified floor plan of the door (#589) with the cut plane at the
    /// height `cut_z`: the outline of its opening `placed` in its wall, seen from above, and what
    /// [`DoorBody::plan_lines`] shows but the frame, so each opened leaf with its swing arc, or
    /// the leaf of a sliding door and where it runs to. A door above the plane has no lines.
    /// With `core_only` the outline runs across the core of the wall and a pocket ends at its
    /// faces (#588); the leaves stay whole.
    pub fn simplified_plan_lines(
        &self,
        placed: OpeningInWall<'_>,
        cut_z: f64,
        core_only: bool,
    ) -> Vec<PlanLine> {
        let Some(outline) = placed.outline(cut_z, core_only) else {
            return Vec::new();
        };
        let mut lines = vec![outline];
        lines.extend(self.leaf_plan_lines(cut_z, placed.wall.plan_faces_cut_off(core_only)));
        lines
    }

    /// The outlines of the parts of the frame; none of a sliding door, which has none.
    fn frame_plan_lines(&self, cut_z: f64) -> Vec<PlanLine> {
        if self.sliding.is_some() {
            return Vec::new();
        }
        self.parts()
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
            .collect()
    }

    /// The symbol of each opened leaf with its swing arc, or the lines of a sliding leaf, those
    /// of its pocket up to the faces `cut_off` of the wall.
    fn leaf_plan_lines(&self, cut_z: f64, cut_off: [Option<f64>; 2]) -> Vec<PlanLine> {
        if let Some(sliding) = &self.sliding {
            return self.sliding_plan_lines(sliding, cut_z, cut_off);
        }
        let mut lines = Vec::new();
        let parts = self.parts();
        let Some(leaf_part) = parts
            .iter()
            .find(|part| matches!(part.name, "leaf" | "leaf-glass"))
        else {
            return lines;
        };
        if !(self.floor + self.bottom <= cut_z && cut_z < self.floor + self.top) {
            return lines;
        }
        let (face, opened) = match self.swing_side {
            WallSide::Left => (leaf_part.across[1], 1.0),
            WallSide::Right => (leaf_part.across[0], -1.0),
        };
        let angle = self.swing_angle.to_radians();
        for leaf in self.leaves() {
            let radius = leaf.width();
            if radius < 1e-6 {
                continue;
            }
            let hinge = leaf.hinge();
            // The point of the arc at `angle` from the closed leaf.
            let at = |angle: f64| {
                self.point(
                    hinge + leaf.closing * radius * angle.cos(),
                    face + opened * radius * angle.sin(),
                )
            };
            lines.push(PlanLine {
                kind: PlanLineKind::Symbol,
                points: vec![self.point(hinge, face), at(angle)],
            });
            // The pieces of the arc, from and to an angle, from the opened leaf on.
            let pieces: Vec<[f64; 2]> = match self.swing_arc {
                SwingArc::None => Vec::new(),
                SwingArc::Solid => vec![[angle, 0.0]],
                SwingArc::Dashed => {
                    let [dash, gap] = ARC_DASH.map(|length| length / radius);
                    let mut pieces = Vec::new();
                    let mut from = angle;
                    while from > 1e-12 {
                        pieces.push([from, (from - dash).max(0.0)]);
                        from -= dash + gap;
                    }
                    pieces
                }
            };
            // Enough chords that each lies within the tolerance of the arc.
            let step = 2.0 * (1.0 - CHORD_TOLERANCE / radius).clamp(-1.0, 1.0).acos();
            for [from, to] in pieces {
                let count = ((from - to) / step).ceil().max(1.0) as usize;
                lines.push(PlanLine {
                    kind: PlanLineKind::Symbol,
                    points: (0..=count)
                        .map(|index| at(from + (to - from) * index as f64 / count as f64))
                        .collect(),
                });
            }
        }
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
