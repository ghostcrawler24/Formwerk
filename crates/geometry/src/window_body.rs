//! The body of a window (#333, ADR 0006): its frame, glass and sills as extrusions, boxes in
//! the frame of reference of its wall, together one solid and one display mesh with the ID of
//! the window; and its pieces of the floor plan, analytically like the wall's. Since #341 the
//! frame is divided by mullions and transoms into fields, each with its glass and, if it
//! opens, its sash, where the Project Kernel's typed opening parameters put them. The window
//! stays flat: in an arc wall it stands on the chord between its ends on the arc. The hole
//! it sits in is the wall's ([`crate::WallOpening`]).

use project_kernel::{OpeningParameters, WallSide};

use crate::{
    DisplayMesh, FaceNames, GeometryEngine, GeometryError, PlanLine, PlanLineKind, Profile,
    Segment, Solid,
};

/// Parts thinner than this in any direction (metres) are left out: a frame of no width, a
/// sill of no thickness.
const SMALLEST_PART: f64 = 1e-6;

/// A window from the Project Kernel's typed opening parameters, in neutral types: where its
/// rough opening lies in its wall and the sizes of its parts.
#[derive(Debug, Clone, PartialEq)]
pub struct WindowBody {
    /// ID of the window's 3D Object.
    pub entity_id: String,
    /// The two ends of the rough opening on the axis of the wall in plan, the one nearer the
    /// start first; the window stands on their chord.
    pub ends: [[f64; 2]; 2],
    /// The z of the floor of the wall (metres), which `bottom` and `top` are measured from.
    pub floor: f64,
    /// Height of the bottom and of the top of the rough opening above the floor (metres).
    pub bottom: f64,
    pub top: f64,
    /// The installation gap (metres) between the rough opening and the frame on every side.
    pub installation_gap: f64,
    /// The side of the wall that faces outside: the left and right of the frame are seen
    /// from there.
    pub exterior_side: WallSide,
    /// The exterior and the interior face of the wall across its axis towards its left
    /// (metres).
    pub wall_faces: [f64; 2],
    /// The exterior and the interior face of the frame across the axis, by its installation
    /// position; one plane for an empty window.
    pub inset_faces: [f64; 2],
    /// The widths of the frame, top, bottom, left and right seen from outside; `None` for an
    /// empty window.
    pub frame: Option<[f64; 4]>,
    /// The thickness of the glass, in the middle of the frame; `None` for an empty window.
    pub glass: Option<f64>,
    /// The division of the frame into fields (#341); `None` for an empty window, whose glass,
    /// if any, fills the frame.
    pub division: Option<DivisionBody>,
    /// The sill inside and the sill outside, while they are switched on.
    pub sills: [Option<SillBody>; 2],
}

/// A sill of a [`WindowBody`]: from the frame across the face of the wall, on the bottom of
/// the rough opening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SillBody {
    /// How far it reaches beyond the face of the wall (metres).
    pub projection: f64,
    /// Its thickness, up from the bottom of the rough opening (metres).
    pub thickness: f64,
    /// How far it reaches beyond the rough opening on either side (metres).
    pub side_overhang: f64,
}

/// The division of a [`WindowBody`] (#341), in the frame size: across from the left of the
/// frame seen from outside, up from its bottom (metres).
#[derive(Debug, Clone, PartialEq)]
pub struct DivisionBody {
    /// Where each mullion reaches across; it runs the whole height inside the frame.
    pub mullions: Vec<[f64; 2]>,
    /// Where each transom reaches up; it runs across each column between the mullions.
    pub transoms: Vec<[f64; 2]>,
    /// Where the columns of fields reach across, between the frame and the mullions.
    pub columns: Vec<[f64; 2]>,
    /// The fields, each with its glass and its sash if it opens.
    pub fields: Vec<FieldBody>,
}

/// A field of a [`DivisionBody`]: where it reaches across and up, and the width of its sash
/// round its glass; `None` for a fixed field, whose glass fills it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldBody {
    pub across: [f64; 2],
    pub up: [f64; 2],
    pub sash: Option<f64>,
}

impl From<&OpeningParameters> for WindowBody {
    /// The body of the window `opening`; a door has no parts of a window and so none.
    fn from(opening: &OpeningParameters) -> Self {
        let parts = opening.window();
        let sill = |sill: Option<&project_kernel::WindowSill>| {
            sill.map(|sill| SillBody {
                projection: sill.projection(),
                thickness: sill.thickness(),
                side_overhang: sill.side_overhang(),
            })
        };
        Self {
            entity_id: opening.entity_id().to_string(),
            ends: opening.ends(),
            floor: opening.floor(),
            bottom: opening.bottom(),
            top: opening.top(),
            installation_gap: opening.installation_gap(),
            exterior_side: opening.exterior_side().unwrap_or(WallSide::Left),
            wall_faces: opening.wall_faces(),
            inset_faces: opening.inset_faces(),
            frame: parts
                .and_then(|parts| parts.frame())
                .map(|frame| frame.widths()),
            glass: parts
                .and_then(|parts| parts.glazing())
                .map(|glazing| glazing.thickness()),
            division: parts
                .and_then(|parts| parts.division())
                .map(|division| DivisionBody {
                    mullions: division.mullions().iter().map(|bar| bar.extent()).collect(),
                    transoms: division.transoms().iter().map(|bar| bar.extent()).collect(),
                    columns: division.columns().to_vec(),
                    fields: division
                        .fields()
                        .iter()
                        .flatten()
                        .map(|field| FieldBody {
                            across: field.across(),
                            up: field.up(),
                            sash: field.sash_width(),
                        })
                        .collect(),
                }),
            sills: [
                sill(parts.and_then(|parts| parts.sill_interior())),
                sill(parts.and_then(|parts| parts.sill_exterior())),
            ],
        }
    }
}

/// One part of the window: a box along the chord from and to `along` (metres from its first
/// end), across the axis from and to `across`, up from and to `up` (absolute z), whose faces
/// all carry `name`.
#[derive(Debug, Clone, PartialEq)]
struct Part {
    name: &'static str,
    along: [f64; 2],
    across: [f64; 2],
    up: [f64; 2],
}

impl WindowBody {
    /// The parts of the window, in the order of their names: the four members of the frame
    /// (`frame`), the mullions (`mullion`), the transoms (`transom`), the sashes (`sash`), the
    /// glass (`glass`), the sill inside (`sill-interior`) and outside (`sill-exterior`). The
    /// jambs of the frame run its whole height, the head and the bottom between them; a
    /// mullion runs the height inside the frame, a transom across each column between the
    /// mullions (#341); a sash is a frame of its own round the glass of a field that opens,
    /// as deep as the frame; the glass fills each field or its sash, in the middle of the
    /// depth of the frame; a sill lies on the bottom of the rough opening, from the frame to
    /// beyond the face of the wall.
    fn parts(&self) -> Vec<Part> {
        let length = self.chord_length();
        let gap = self.installation_gap;
        let [floor, bottom, top] = [self.floor, self.bottom, self.top];
        let [outer, inner] = self.inset_faces;
        let frame_across = [outer.min(inner), outer.max(inner)];
        let mut parts = Vec::new();
        let [mut along_from, mut along_to] = [gap, length - gap];
        let [mut up_from, mut up_to] = [floor + bottom + gap, floor + top - gap];
        if let Some([width_top, width_bottom, left, right]) = self.frame {
            // Seen from outside on the left face the end of the chord lies to the left.
            let [at_start, at_end] = match self.exterior_side {
                WallSide::Left => [right, left],
                WallSide::Right => [left, right],
            };
            let frame = |along: [f64; 2], up: [f64; 2]| Part {
                name: "frame",
                along,
                across: frame_across,
                up,
            };
            parts.extend([
                frame([along_from, along_from + at_start], [up_from, up_to]),
                frame([along_to - at_end, along_to], [up_from, up_to]),
                frame(
                    [along_from + at_start, along_to - at_end],
                    [up_from, up_from + width_bottom],
                ),
                frame(
                    [along_from + at_start, along_to - at_end],
                    [up_to - width_top, up_to],
                ),
            ]);
            along_from += at_start;
            along_to -= at_end;
            up_from += width_bottom;
            up_to -= width_top;
        }
        let middle = (outer + inner) / 2.0;
        let glass = |along: [f64; 2], up: [f64; 2], thickness: f64| Part {
            name: "glass",
            along,
            across: [middle - thickness / 2.0, middle + thickness / 2.0],
            up,
        };
        match (&self.division, self.glass) {
            (Some(division), glass_thickness) => {
                // From the frame size, across from its left seen from outside and up from its
                // bottom, into the chord and up the wall.
                let frame_from = gap;
                let frame_to = length - gap;
                let along = |[from, to]: [f64; 2]| match self.exterior_side {
                    WallSide::Left => [frame_to - to, frame_to - from],
                    WallSide::Right => [frame_from + from, frame_from + to],
                };
                let base = floor + bottom + gap;
                let up = |[from, to]: [f64; 2]| [base + from, base + to];
                let member = |name: &'static str, along: [f64; 2], up: [f64; 2]| Part {
                    name,
                    along,
                    across: frame_across,
                    up,
                };
                for &mullion in &division.mullions {
                    parts.push(member("mullion", along(mullion), [up_from, up_to]));
                }
                for &transom in &division.transoms {
                    for &column in &division.columns {
                        parts.push(member("transom", along(column), up(transom)));
                    }
                }
                let mut panes = Vec::new();
                for field in &division.fields {
                    let [a0, a1] = along(field.across);
                    let [u0, u1] = up(field.up);
                    let sash = field.sash.unwrap_or(0.0);
                    if field.sash.is_some() {
                        parts.extend([
                            member("sash", [a0, a0 + sash], [u0, u1]),
                            member("sash", [a1 - sash, a1], [u0, u1]),
                            member("sash", [a0 + sash, a1 - sash], [u0, u0 + sash]),
                            member("sash", [a0 + sash, a1 - sash], [u1 - sash, u1]),
                        ]);
                    }
                    if let Some(thickness) = glass_thickness {
                        panes.push(glass(
                            [a0 + sash, a1 - sash],
                            [u0 + sash, u1 - sash],
                            thickness,
                        ));
                    }
                }
                parts.extend(panes);
            }
            (None, Some(thickness)) => {
                parts.push(glass([along_from, along_to], [up_from, up_to], thickness));
            }
            (None, None) => {}
        }
        let [exterior_face, interior_face] = self.wall_faces;
        let inwards = (interior_face - exterior_face).signum();
        for (sill, name, from, face, outwards) in [
            (
                self.sills[0],
                "sill-interior",
                inner,
                interior_face,
                inwards,
            ),
            (
                self.sills[1],
                "sill-exterior",
                outer,
                exterior_face,
                -inwards,
            ),
        ] {
            let Some(sill) = sill else {
                continue;
            };
            let to = face + outwards * sill.projection;
            parts.push(Part {
                name,
                along: [-sill.side_overhang, length + sill.side_overhang],
                across: [from.min(to), from.max(to)],
                up: [floor + bottom, floor + bottom + sill.thickness],
            });
        }
        parts.retain(|part| {
            [part.along, part.across, part.up]
                .iter()
                .all(|[from, to]| to - from >= SMALLEST_PART)
        });
        parts
    }

    /// The solid of the window: the union of its parts, each an extrusion whose faces carry
    /// the name of the part (ADR 0007); `None` for a window without any, an empty window
    /// without sills.
    pub fn solid(&self) -> Option<Solid> {
        self.parts()
            .iter()
            .map(|part| self.extrusion(part))
            .reduce(|first, second| Solid::Union(Box::new(first), Box::new(second)))
    }

    /// The display mesh of the window with its ID, its triangles grouped by the names of its
    /// parts; none for a window without parts.
    pub fn display_mesh(
        &self,
        engine: &dyn GeometryEngine,
    ) -> Result<Option<DisplayMesh>, GeometryError> {
        self.solid()
            .map(|solid| engine.tessellate(&solid, &self.entity_id))
            .transpose()
    }

    /// The lines of the floor plan of the window with the cut plane at the height `cut_z`
    /// (absolute z): the outline of each part the plane cuts as contour, of each part below it
    /// as view line, seen from above; nothing of the parts above it. Each outline is closed,
    /// its first point repeated at the end.
    pub fn plan_lines(&self, cut_z: f64) -> Vec<PlanLine> {
        self.parts()
            .iter()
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
