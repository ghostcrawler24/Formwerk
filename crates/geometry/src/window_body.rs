//! The body of a window (#333, ADR 0006): its frame, glass and sills as extrusions, boxes in
//! the frame of reference of its wall, together one solid and one display mesh with the ID of
//! the window; and its pieces of the floor plan, analytically like the wall's. Since #341 the
//! frame is divided by mullions and transoms into fields, each with its glass and, if it
//! opens, its sash, where the Project Kernel's typed opening parameters put them. The window
//! stays flat: in an arc wall it stands on the chord between its ends on the arc. The hole
//! it sits in is the wall's ([`crate::WallOpening`]). A corner window (#440) is one body of
//! its two legs, each in its wall; what reaches the corner meets the other leg on the mitre.
//! An arched or round window (#439) has a frame that follows its outline, and what lies
//! inside the frame ends at the arch: the mullions, the transoms, the sashes and the glass.
//! Its simplified floor plan (#589) is the outline of its opening with one line for the glass.

use project_kernel::{OpeningParameters, OutlineKind, ShapeOutline, WallSide};

use crate::plan_lines::between_faces;
use crate::shaped::{self, named_alike};
use crate::{
    DisplayMesh, FaceNames, GeometryEngine, GeometryError, OpeningInWall, PlanLine, PlanLineKind,
    Plane, Profile, Segment, Solid,
};

/// How far the solid a part of an arched or round window loses reaches beyond the part across
/// the wall and beyond the arch (metres), so that no face of it lies on a face of the part.
const CUT_MARGIN: f64 = 0.01;

/// Lengths closer than this count as equal (metres).
const TOLERANCE: f64 = 1e-9;

/// Parts thinner than this in any direction (metres) are left out: a frame of no width, a
/// sill of no thickness.
const SMALLEST_PART: f64 = 1e-6;

/// How far a part of a leg of a corner window reaches beyond the mitre before it is cut there
/// (metres), so that no face of it lies on the mitre before the cut.
const BEYOND_MITRE: f64 = 0.01;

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
    /// The outline of an arched or round window (#439), along the chord from its first end
    /// and up from the floor like `bottom` and `top`; `None` for a rectangle.
    pub outline: Option<ShapeOutline>,
    /// The corner of a leg of a corner window (#440): its frame runs up to the end at the
    /// corner without installation gap, and what reaches that end meets the other leg on the
    /// mitre; `None` for any other window.
    pub corner: Option<CornerBody>,
    /// The second leg of a corner window, in the partner wall, a body built with this one;
    /// `None` for any other window and for the second leg itself.
    pub leg: Option<Box<WindowBody>>,
}

/// The corner of a leg of a corner window (#440).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerBody {
    /// Which of the ends lies at the corner: 0 or 1.
    pub at: usize,
    /// Two points in plan on the vertical plane where the legs meet (the mitre).
    pub mitre: [[f64; 2]; 2],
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
            corner: opening.corner().map(|corner| CornerBody {
                at: corner.at(),
                mitre: corner.mitre(),
            }),
            leg: opening
                .corner()
                .and_then(|corner| corner.leg())
                .map(|leg| Box::new(Self::from(leg))),
            outline: Some(opening.outline())
                .filter(|outline| outline.kind() != OutlineKind::Rectangle),
        }
    }
}

/// One part of the window: a box along the chord from and to `along` (metres from its first
/// end), across the axis from and to `across`, up from and to `up` (absolute z), whose faces
/// all carry `name`; cut at the mitre of a corner window if `mitred` (#440); in an arched or
/// round window shaped in the plane of the wall (`shape`).
#[derive(Debug, Clone, PartialEq)]
struct Part {
    name: &'static str,
    along: [f64; 2],
    across: [f64; 2],
    up: [f64; 2],
    mitred: bool,
    shape: PartShape,
}

/// How a part of an arched or round window is shaped in the plane of its wall (#439), its
/// outlines along the chord and up in absolute z like the part.
#[derive(Debug, Clone, Copy, PartialEq)]
enum PartShape {
    /// The box itself.
    Box,
    /// The outline the box encloses: the glass of a field that fills the arch or the circle.
    Outline(ShapeOutline),
    /// The box less what lies above the arch of this outline: a mullion, a transom, a sash or
    /// the glass of a field up to the arch.
    UnderArch(ShapeOutline),
    /// The first outline less the second: the frame.
    Ring(ShapeOutline, ShapeOutline),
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
        // The frame of a leg of a corner window runs up to the corner (#440).
        match self.corner.map(|corner| corner.at) {
            Some(0) => along_from = 0.0,
            Some(_) => along_to = length,
            None => {}
        }
        let [frame_from, frame_to] = [along_from, along_to];
        let [mut up_from, mut up_to] = [floor + bottom + gap, floor + top - gap];
        // The outline of an arched or round window in absolute z, inside the installation gap
        // (#439), and inside the frame.
        let shaped = self
            .outline
            .map(|outline| outline.moved(0.0, floor).inset([gap; 4]));
        let mut inside_frame = shaped;
        if let Some([width_top, width_bottom, left, right]) = self.frame {
            // Seen from outside on the left face the end of the chord lies to the left.
            let [at_start, at_end] = match self.exterior_side {
                WallSide::Left => [right, left],
                WallSide::Right => [left, right],
            };
            inside_frame =
                shaped.map(|outline| outline.inset([width_top, width_bottom, at_start, at_end]));
            let frame = |along: [f64; 2], up: [f64; 2]| Part {
                name: "frame",
                along,
                across: frame_across,
                up,
                mitred: false,
                shape: PartShape::Box,
            };
            match (shaped, inside_frame) {
                // One frame round the arch or the circle.
                (Some(outer), Some(inner)) => parts.push(Part {
                    shape: PartShape::Ring(outer, inner),
                    ..frame(outer.along(), outer.up())
                }),
                _ => parts.extend([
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
                ]),
            }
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
            mitred: false,
            shape: PartShape::Box,
        };
        match (&self.division, self.glass) {
            (Some(division), glass_thickness) => {
                // From the frame size, across from its left seen from outside and up from its
                // bottom, into the chord and up the wall.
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
                    mitred: false,
                    shape: PartShape::Box,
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
                mitred: false,
                shape: PartShape::Box,
            });
        }
        parts.retain(|part| {
            [part.along, part.across, part.up]
                .iter()
                .all(|[from, to]| to - from >= SMALLEST_PART)
        });
        if let Some(corner) = self.corner {
            self.reach_mitre(&mut parts, corner);
        }
        if let Some(inner) = inside_frame {
            for part in parts.iter_mut() {
                if ["mullion", "transom", "sash", "glass"].contains(&part.name) {
                    part.shape = within(part, inner);
                }
            }
        }
        parts
    }

    /// Lengthens each part of a leg of a corner window that reaches the end at the corner
    /// (the frame at the head and the bottom, the half corner post, the glass of a corner all
    /// of glass, the transoms, the sills) on beyond the mitre, where [`Self::extrusion`] cuts
    /// it, so that it meets the same part of the other leg there (#440).
    fn reach_mitre(&self, parts: &mut [Part], corner: CornerBody) {
        let length = self.chord_length();
        for part in parts.iter_mut() {
            let [Some(a), Some(b)] = part
                .across
                .map(|across| self.along_at_mitre(corner, across))
            else {
                return;
            };
            if corner.at == 0 && part.along[0] <= 1e-9 {
                part.along[0] = part.along[0].min(a).min(b) - BEYOND_MITRE;
                part.mitred = true;
            } else if corner.at != 0 && part.along[1] >= length - 1e-9 {
                part.along[1] = part.along[1].max(a).max(b) + BEYOND_MITRE;
                part.mitred = true;
            }
        }
    }

    /// Where along the chord the mitre of `corner` lies at `across`; `None` for a mitre along the
    /// chord, which meets no corner.
    fn along_at_mitre(&self, corner: CornerBody, across: f64) -> Option<f64> {
        let [m0, m1] = corner.mitre.map(|point| self.local(point));
        ((m1[1] - m0[1]).abs() >= 1e-12)
            .then(|| m0[0] + (across - m0[1]) * (m1[0] - m0[0]) / (m1[1] - m0[1]))
    }

    /// The point `point` in plan as along the chord from its first end and across it towards
    /// its left, the inverse of [`Self::point`].
    fn local(&self, point: [f64; 2]) -> [f64; 2] {
        let [from, to] = self.ends;
        let length = self.chord_length();
        let direction = [(to[0] - from[0]) / length, (to[1] - from[1]) / length];
        let offset = [point[0] - from[0], point[1] - from[1]];
        [
            offset[0] * direction[0] + offset[1] * direction[1],
            -offset[0] * direction[1] + offset[1] * direction[0],
        ]
    }

    /// The mitre of a leg of a corner window as a vertical plane whose front, which a
    /// [`Solid::Trim`] cuts away, lies beyond the corner; `None` for any other window.
    fn mitre_plane(&self) -> Option<Plane> {
        let corner = self.corner?;
        let [m0, m1] = corner.mitre;
        let normal = [-(m1[1] - m0[1]), m1[0] - m0[0]];
        let length = self.chord_length();
        let [outer, inner] = self.inset_faces;
        let beyond = self.point(
            if corner.at == 0 {
                -100.0
            } else {
                length + 100.0
            },
            (outer + inner) / 2.0,
        );
        let side = normal[0] * (beyond[0] - m0[0]) + normal[1] * (beyond[1] - m0[1]);
        let sign = if side < 0.0 { -1.0 } else { 1.0 };
        Some(Plane {
            point: [m0[0], m0[1], self.floor],
            normal: [normal[0] * sign, normal[1] * sign, 0.0],
        })
    }

    /// The solid of the window: the union of its parts, each an extrusion whose faces carry
    /// the name of the part (ADR 0007); `None` for a window without any, an empty window
    /// without sills.
    pub fn solid(&self) -> Option<Solid> {
        self.parts()
            .iter()
            .map(|part| self.part_solid(part))
            .chain(self.leg.as_ref().and_then(|leg| leg.solid()))
            .reduce(|first, second| Solid::Union(Box::new(first), Box::new(second)))
    }

    /// The solid of `part`: its box, or in an arched or round window its outline upright in
    /// the wall, the frame as the outer outline less the inner one, a part up to the arch as
    /// its box less what lies above the arch (#439).
    fn part_solid(&self, part: &Part) -> Solid {
        let widened = [part.across[0] - CUT_MARGIN, part.across[1] + CUT_MARGIN];
        let upright = |profile: Profile, across: [f64; 2]| {
            let names = named_alike(&profile, part.name);
            let [from, _] = self.ends;
            shaped::upright(from, self.direction(), profile, across, names)
        };
        match part.shape {
            PartShape::Box => self.extrusion(part),
            PartShape::Outline(outline) => upright(shaped::profile(&outline).0, part.across),
            PartShape::Ring(outer, inner) => Solid::Difference(
                Box::new(upright(shaped::profile(&outer).0, part.across)),
                Box::new(upright(shaped::profile(&inner).0, widened)),
            ),
            PartShape::UnderArch(outline) => match shaped::above_arch(&outline, CUT_MARGIN) {
                Some(above) => Solid::Difference(
                    Box::new(self.extrusion(part)),
                    Box::new(upright(above, widened)),
                ),
                None => self.extrusion(part),
            },
        }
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
        self.plan_lines_between(cut_z, [None; 2], [None; 2])
    }

    /// [`WindowBody::plan_lines`] in a wall whose floor plan ends at the faces `cut_off` (#588,
    /// `WallBody::plan_faces_cut_off`), of the second leg of a corner window at `leg_cut_off` of
    /// the partner wall. The sills, which lie on the wall, end there with it; the window itself,
    /// its frame, division and glass, is drawn whole and where it is (#589).
    pub fn plan_lines_between(
        &self,
        cut_z: f64,
        cut_off: [Option<f64>; 2],
        leg_cut_off: [Option<f64>; 2],
    ) -> Vec<PlanLine> {
        let mitre = self.mitre_plane();
        let mut lines: Vec<PlanLine> = self
            .parts()
            .iter()
            .filter_map(|part| {
                let kind = if part.up[1] <= cut_z {
                    PlanLineKind::View
                } else if part.up[0] <= cut_z {
                    PlanLineKind::Contour
                } else {
                    return None;
                };
                // Where along the cut plane passes through it; a part below it seen whole.
                let spans = match kind {
                    PlanLineKind::Contour => part_spans(part, cut_z),
                    _ => vec![part.along],
                };
                Some(spans.into_iter().filter_map(move |along| {
                    let outline = self.outline(&Part {
                        along,
                        ..part.clone()
                    });
                    let mut points = match (part.mitred, mitre) {
                        (true, Some(mitre)) => behind(&outline, &mitre),
                        _ => outline,
                    };
                    if points.len() < 3 {
                        return None;
                    }
                    points.push(points[0]);
                    let line = PlanLine { kind, points };
                    Some(if part.name.starts_with("sill-") {
                        between_faces(vec![line], self.ends, cut_off)
                    } else {
                        vec![line]
                    })
                }))
            })
            .flatten()
            .flatten()
            .collect();
        if let Some(leg) = &self.leg {
            lines.extend(leg.plan_lines_between(cut_z, leg_cut_off, [None; 2]));
        }
        lines
    }

    /// The lines of the simplified floor plan of the window (#589) with the cut plane at the
    /// height `cut_z`: the outline of its opening `placed` in its wall, seen from above, round
    /// the corner for a corner window with its second leg in `leg`, and one line for the glass
    /// in the middle of the frame from reveal to reveal, contour where the plane cuts the
    /// window and view line below it; no frame, no division and no sills. The legs of a corner
    /// window meet with their glass on the mitre. An empty window is its outline only, one
    /// above the plane has no lines. With `core_only` the outline runs across the core of the
    /// wall (#588); the glass is drawn where it is, also beside the core.
    pub fn simplified_plan_lines(
        &self,
        placed: OpeningInWall<'_>,
        leg: Option<OpeningInWall<'_>>,
        cut_z: f64,
        core_only: bool,
    ) -> Vec<PlanLine> {
        let second = self.leg.as_deref().zip(leg);
        let corners = self
            .corner
            .zip(second.and_then(|(body, placed)| Some((body.corner?, placed))));
        let outline = match corners {
            Some((own, (other, leg))) => {
                placed.corner_outline(own.at, &leg, other.at, cut_z, core_only)
            }
            None => placed.outline(cut_z, core_only),
        };
        let mut lines: Vec<PlanLine> = outline.into_iter().collect();
        lines.extend(self.glass_line(placed, cut_z));
        if let Some((body, placed)) = second {
            lines.extend(body.glass_line(placed, cut_z));
        }
        lines
    }

    /// The line of the glass in the simplified floor plan, of a leg of a corner window up to the
    /// mitre; none for an empty window.
    fn glass_line(&self, placed: OpeningInWall<'_>, cut_z: f64) -> Option<PlanLine> {
        let [outer, inner] = self.inset_faces;
        let middle = (outer + inner) / 2.0;
        let mut points = self
            .glass
            .and_then(|_| placed.line_at(middle, cut_z))?
            .to_vec();
        let at_mitre = self
            .corner
            .and_then(|corner| Some((corner.at.min(1), self.along_at_mitre(corner, middle)?)));
        if let Some((at, along)) = at_mitre {
            points[at] = self.point(along, middle);
        }
        let kind = if self.floor + self.top <= cut_z {
            PlanLineKind::View
        } else {
            PlanLineKind::Contour
        };
        Some(PlanLine { kind, points })
    }

    /// The length of the chord between the ends (metres).
    fn chord_length(&self) -> f64 {
        let [from, to] = self.ends;
        (to[0] - from[0]).hypot(to[1] - from[1])
    }

    /// The unit direction of the chord from its first end to the other one.
    fn direction(&self) -> [f64; 2] {
        let [from, to] = self.ends;
        let length = self.chord_length();
        [(to[0] - from[0]) / length, (to[1] - from[1]) / length]
    }

    /// The point `along` the chord from its first end and `across` it towards its left.
    fn point(&self, along: f64, across: f64) -> [f64; 2] {
        let [from, _] = self.ends;
        let direction = self.direction();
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

    /// The extrusion of `part`: its outline in plan extruded up from its bottom to its top;
    /// cut at the mitre of a corner window where it reaches it (#440).
    fn extrusion(&self, part: &Part) -> Solid {
        let corners = self.outline(part);
        let extrusion = Solid::Extrude {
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
        };
        match (part.mitred, self.mitre_plane()) {
            (true, Some(plane)) => Solid::Trim {
                solid: Box::new(extrusion),
                plane,
                name: part.name.to_string(),
            },
            _ => extrusion,
        }
    }
}

/// The polygon `points` in plan cut at the vertical plane `plane`: what lies behind it
/// (Sutherland-Hodgman for one plane).
fn behind(points: &[[f64; 2]], plane: &Plane) -> Vec<[f64; 2]> {
    let distance = |point: [f64; 2]| {
        (point[0] - plane.point[0]) * plane.normal[0]
            + (point[1] - plane.point[1]) * plane.normal[1]
    };
    let mut kept = Vec::new();
    for (index, &point) in points.iter().enumerate() {
        let next = points[(index + 1) % points.len()];
        let [here, there] = [distance(point), distance(next)];
        if here <= 0.0 {
            kept.push(point);
        }
        if (here < 0.0 && there > 0.0) || (here > 0.0 && there < 0.0) {
            let share = here / (here - there);
            kept.push([
                point[0] + (next[0] - point[0]) * share,
                point[1] + (next[1] - point[1]) * share,
            ]);
        }
    }
    kept
}

/// How `part`, inside the frame of an arched or round window whose clear outline is `inner`
/// (#439), is shaped: the outline itself where the part covers it whole (the glass of an
/// undivided window), the box up to the arch where it reaches above the springline, else the
/// box.
fn within(part: &Part, inner: ShapeOutline) -> PartShape {
    let covers = |part: [f64; 2], outline: [f64; 2]| {
        part[0] <= outline[0] + TOLERANCE && part[1] >= outline[1] - TOLERANCE
    };
    if covers(part.along, inner.along()) && covers(part.up, inner.up()) {
        return PartShape::Outline(inner);
    }
    match inner.kind() {
        OutlineKind::Arch { spring } if part.up[1] > spring + TOLERANCE => {
            PartShape::UnderArch(inner)
        }
        _ => PartShape::Box,
    }
}

/// Where along the chord the cut plane at `cut_z` passes through `part`: its whole length for
/// a box; in an arched or round window (#439) as far as its outline reaches there, the frame
/// on either side of the clear outline.
fn part_spans(part: &Part, cut_z: f64) -> Vec<[f64; 2]> {
    let overlap = |[a0, a1]: [f64; 2], [b0, b1]: [f64; 2]| {
        let [from, to] = [a0.max(b0), a1.min(b1)];
        (to - from > TOLERANCE).then_some([from, to])
    };
    match part.shape {
        PartShape::Box => vec![part.along],
        PartShape::Outline(outline) | PartShape::UnderArch(outline) => outline
            .span_at(cut_z)
            .and_then(|span| overlap(span, part.along))
            .into_iter()
            .collect(),
        PartShape::Ring(outer, inner) => {
            let Some([from, to]) = outer.span_at(cut_z) else {
                return Vec::new();
            };
            match inner.span_at(cut_z) {
                Some([inner_from, inner_to]) => [[from, inner_from], [inner_to, to]]
                    .into_iter()
                    .filter(|[a, b]| b - a > TOLERANCE)
                    .collect(),
                None => vec![[from, to]],
            }
        }
    }
}
