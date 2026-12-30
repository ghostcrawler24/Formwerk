//! The hole of a window or door in its wall (#331, ADR 0006): one extrusion of the rough
//! opening (Rohbaumaß) through the whole wall, cut out of every layer by
//! [`Solid::Difference`], with straight reveals (gerade Laibung) or the reveal of #343:
//! splayed sides, head and sill, a rebate in the outer layer and a layer wrapped round into
//! the reveal. In an arc wall the opening stays flat and sits on the chord between its ends on
//! the arc. In the floor plan the same opening is a notch through every layer where the cut
//! plane passes through it. An arched or round window (#439) cuts a hole of its outline,
//! upright in the wall, with a straight reveal or a rebate; in the floor plan its notch is as
//! wide as the outline at the cut plane. The pocket of a pocket door (#443, `wall_pocket.rs`)
//! is cut out with the hole.

use project_kernel::{OpeningParameters, OpeningReveal, OutlineKind, ShapeOutline, WallSide};

use crate::corner::{self, Bend, Body, RevealSide};
use crate::shaped::{self, OutlineSide};
use crate::{FaceNames, OpeningPocket, Plane, Profile, Segment, Solid, WallBody};

/// How far the hole reaches beyond the faces of the wall, and below its bottom or above its
/// top where the opening reaches them (metres), so that no face of the hole lies on a face
/// of the wall.
const BEYOND: f64 = 0.1;

/// A window or door in a [`WallBody`], from the Project Kernel's typed opening parameters:
/// where its hole lies in the wall.
#[derive(Debug, Clone, PartialEq)]
pub struct WallOpening {
    /// ID of the window's or door's 3D Object.
    pub entity_id: String,
    /// The two ends of the opening on the axis of the wall in plan, the one nearer the start
    /// first; the reveals at its sides run through them square to their chord. Of a leg of a
    /// corner window (#440) the end at the corner lies beyond both walls.
    pub ends: [[f64; 2]; 2],
    /// Height of the bottom of the opening above the axis of the wall (metres).
    pub bottom: f64,
    /// Height of the top of the opening above the axis of the wall (metres).
    pub top: f64,
    /// The side of the wall that faces outside, from which the reveals are named left and
    /// right; `None` (a door) names them as from the left face.
    pub exterior_side: Option<WallSide>,
    /// Die Laibung (#343): straight by default.
    pub reveal: Reveal,
    /// The outline of an arched or round window (#439), along the chord from the first end
    /// and up from the axis of the wall; `None` for a rectangle, the one between the ends, the
    /// bottom and the top.
    pub outline: Option<ShapeOutline>,
    /// The pocket of a pocket door beside the hole (#443), cut out with it; `None` for any
    /// other opening.
    pub pocket: Option<OpeningPocket>,
}

/// The reveal of a [`WallOpening`] (#343), as `project_kernel::OpeningReveal`. Its sides and
/// its head and sill bend in the middle of the frame, at the installation position of the
/// opening (#333), where the hole is as wide and as high as the rough opening (the
/// Laibungsknick); without a frame in the middle of the wall's thickness.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Reveal {
    /// Angle of the sides from the bend to the interior face (degrees): the hole widens on
    /// either side by its tangent per metre.
    pub interior_angle: f64,
    /// Angle of the sides from the bend to the exterior face (degrees).
    pub exterior_angle: f64,
    /// Angle of the head from the bend to the interior face, rising (degrees).
    pub head_angle: f64,
    /// Angle of the sill from the bend to the interior face, falling (degrees).
    pub sill_angle: f64,
    /// How far the outer layer, the one on the exterior side, stands into the hole at the
    /// sides and the head (metres); 0 for no rebate.
    pub rebate_depth: f64,
    /// Index of the layer, from 0 at the left face, that wraps round into the reveal up to
    /// the frame, flush with its own reveal; `None` for none.
    pub wrap_layer: Option<usize>,
    /// Where the frame sits across the axis (metres, towards its left like the faces of the
    /// wall): its exterior face, then its interior one, as
    /// `project_kernel::OpeningParameters::inset_faces`; `None` for the middle of the wall.
    pub frame: Option<[f64; 2]>,
}

impl From<&OpeningReveal> for Reveal {
    fn from(reveal: &OpeningReveal) -> Self {
        Self {
            interior_angle: reveal.interior_angle(),
            exterior_angle: reveal.exterior_angle(),
            head_angle: reveal.head_angle(),
            sill_angle: reveal.sill_angle(),
            rebate_depth: reveal.rebate_depth(),
            wrap_layer: reveal.wrap_layer(),
            frame: None,
        }
    }
}

impl From<&OpeningParameters> for WallOpening {
    /// The hole of the window or door `opening`; of a leg of a corner window (#440) with its
    /// end at the corner moved on along the chord by `beyond`, so that the hole cuts through
    /// the corner of both walls (each wall cuts only its own leg out of itself).
    fn from(opening: &OpeningParameters) -> Self {
        let mut ends = opening.ends();
        if let Some(corner) = opening.corner() {
            let [from, to] = ends;
            let length = (to[0] - from[0]).hypot(to[1] - from[1]);
            if length > 0.0 {
                let outward = if corner.at() == 1 { 1.0 } else { -1.0 };
                let step = outward * corner.beyond() / length;
                let at = corner.at().min(1);
                ends[at] = [
                    ends[at][0] + (to[0] - from[0]) * step,
                    ends[at][1] + (to[1] - from[1]) * step,
                ];
            }
        }
        Self {
            entity_id: opening.entity_id().to_string(),
            ends,
            bottom: opening.bottom(),
            top: opening.top(),
            exterior_side: opening.exterior_side(),
            reveal: Reveal {
                frame: Some(opening.inset_faces()),
                ..opening.reveal().into()
            },
            outline: Some(opening.outline())
                .filter(|outline| outline.kind() != OutlineKind::Rectangle),
            pocket: opening
                .door()
                .and_then(|door| door.sliding())
                .and_then(|sliding| sliding.pocket())
                .map(OpeningPocket::from),
        }
    }
}

impl WallOpening {
    /// Whether the cut plane `height` metres above the axis of the wall passes through the
    /// opening: from its bottom up to below its top.
    pub(crate) fn is_cut_at(&self, height: f64) -> bool {
        self.bottom <= height && height < self.top
    }

    /// The area of the opening in the floor plan of `wall` (#332), which a click hits: the
    /// rectangle between its ends along their chord, from the right face of the wall to its
    /// left one, counter-clockwise from the right of the end nearer the start. In an arc wall
    /// it lies on the chord like the hole.
    pub fn plan_outline(&self, wall: &WallBody) -> Vec<[f64; 2]> {
        self.plan_outline_shown(wall, false)
    }

    /// [`WallOpening::plan_outline`] across what [`WallBody::plan_cut_shown`] shows of `wall`
    /// (#588).
    pub fn plan_outline_shown(&self, wall: &WallBody, core_only: bool) -> Vec<[f64; 2]> {
        let [from, to] = self.ends;
        let chord = [to[0] - from[0], to[1] - from[1]];
        let length = chord[0].hypot(chord[1]);
        if length == 0.0 {
            return Vec::new();
        }
        let left = [-chord[1] / length, chord[0] / length];
        let side = |point: [f64; 2], across: f64| {
            [point[0] + left[0] * across, point[1] + left[1] * across]
        };
        let whole = wall.faces_across_axis();
        let cut_off = wall.plan_faces_cut_off(core_only);
        let [right_face, left_face] = [0, 1].map(|face| cut_off[face].unwrap_or(whole[face]));
        vec![
            side(from, right_face),
            side(to, right_face),
            side(to, left_face),
            side(from, left_face),
        ]
    }

    /// The layer `layer` (from 0 at the left face) of `wall`, whose axis lies at the height
    /// `z`, as `solid`, with the hole of the opening cut out of it ([`Solid::Difference`]),
    /// and, if it is the wrapped layer of the reveal, with its strip in the reveal
    /// ([`Solid::Union`], #343).
    ///
    /// The hole is the rough opening along the chord between its ends, across the whole wall
    /// and beyond it, from its bottom to its top, or beyond the bottom and the top of the wall
    /// where it reaches them; a straight reveal is a box. A splayed reveal makes it wider from
    /// the bend (the middle of the frame) towards each face, by the tangent of the angle of that side per
    /// metre (a trapezoid in plan on either side of the bend); a splayed head or sill adds
    /// the wedge between the level hole and a [`Solid::Trim`] by the plane that rises or falls
    /// from the bend towards the interior face. In the outer layer, the one on the exterior
    /// side, a rebate makes the hole narrower at the sides and lower at the head.
    ///
    /// Its faces name the reveals of the wall (ADR 0007): `reveal-left` and `reveal-right` at
    /// its sides, seen from outside, `reveal-bottom` and `reveal-top`, also where they slant;
    /// the faces beyond the wall are `opening` and never part of it. The faces of the strip of
    /// a wrapped layer that lie on the reveals of the other layers are `wrap`.
    pub(crate) fn cut_out_of(
        &self,
        wall: &WallBody,
        body: &Body,
        z: f64,
        layer: usize,
        solid: Solid,
    ) -> Solid {
        let Some(hole) = Hole::of(self, wall, body, z) else {
            return solid;
        };
        let cut = Solid::Difference(
            Box::new(solid),
            Box::new(self.with_pocket(&hole, wall, layer)),
        );
        match hole.wrap_strip(layer) {
            Some(strip) => Solid::Union(Box::new(cut), Box::new(strip)),
            None => cut,
        }
    }

    /// The hole in the layer `layer` of `wall`, with the pocket of a pocket door beside it
    /// (#443) as one cavity ([`Solid::Union`]).
    fn with_pocket(&self, hole: &Hole, wall: &WallBody, layer: usize) -> Solid {
        let Some(pocket) = &self.pocket else {
            return hole.solid(layer);
        };
        // Where the wall begins and ends along the chord, if it runs along it.
        let ends = (wall.arc_angle == 0.0).then(|| {
            [wall.axis_start, wall.axis_end].map(|[x, y, _]| {
                (x - hole.from[0]) * hole.along[0] + (y - hole.from[1]) * hole.along[1]
            })
        });
        let cut = pocket.cut(
            |along, across| hole.point(along, across),
            hole.width,
            [hole.bottom, hole.top],
            ends,
        );
        Solid::Union(Box::new(hole.solid(layer)), Box::new(cut))
    }

    /// The two reveals of the opening in the layer `layer` of `wall` in plan, at the end
    /// nearer the start and at the other one, as [`cut_out_of`](Self::cut_out_of) makes them
    /// at the cut plane: square to the chord through its ends, splayed from the bend in the
    /// frame, bent there where it lies in the layer, and narrower by the rebate in the
    /// outer layer and by the thickness of the wrapped layer in it (#343). An arched or round
    /// opening (#439) is as wide as its outline, less the rebate, at the cut plane `height`
    /// metres above the axis of the wall. `None` for an opening without width and for a layer
    /// whose outline the cut plane misses.
    pub(crate) fn plan_sides(
        &self,
        wall: &WallBody,
        body: &Body,
        layer: usize,
        height: f64,
    ) -> Option<[RevealSide; 2]> {
        let hole = Hole::of(self, wall, body, 0.0)?;
        let [left, right] = [*hole.faces.get(layer)?, *hole.faces.get(layer + 1)?];
        let inset = match self.outline {
            Some(outline) => {
                let rebate = hole.inset(layer);
                let [from, _] = outline
                    .inset([rebate, 0.0, rebate, rebate])
                    .span_at(height)?;
                from
            }
            None => {
                hole.inset(layer)
                    + if hole.wrap_span(layer).is_some() {
                        left - right
                    } else {
                        0.0
                    }
            }
        };
        let straight = hole.reveal.exterior_angle == 0.0 && hole.reveal.interior_angle == 0.0;
        let bends = !straight && right < hole.bend_at && hole.bend_at < left;
        let side = |at: &dyn Fn(f64) -> [f64; 2], near: [f64; 2]| {
            if straight {
                // Square to the chord through the end, or through the point the rebate and
                // the wrapped layer move it to.
                let point = if inset == 0.0 { near } else { at(0.0) };
                Some(RevealSide {
                    curve: corner::square_to_chord(point, self.ends)?,
                    bend: None,
                    near,
                })
            } else if bends {
                Some(RevealSide {
                    curve: corner::line_through(at(right), at(hole.bend_at))?,
                    bend: Some(Bend {
                        across: hole.bend_at,
                        curve: corner::line_through(at(hole.bend_at), at(left))?,
                    }),
                    near,
                })
            } else {
                Some(RevealSide {
                    curve: corner::line_through(at(right), at(left))?,
                    bend: None,
                    near,
                })
            }
        };
        let at_from = |across: f64| hole.point(inset - hole.splay(across), across);
        let at_to = |across: f64| hole.point(hole.width - inset + hole.splay(across), across);
        Some([side(&at_from, self.ends[0])?, side(&at_to, self.ends[1])?])
    }

    /// The strip of the wrapped layer of the reveal in plan where it lies on the reveals of
    /// the other layers (#343, #302), as [`cut_out_of`](Self::cut_out_of) makes it at the cut
    /// plane: from the face of the wrapped layer towards the frame up to the frame, as thick
    /// along the chord as the layer, at the end nearer the start and at the other one, each
    /// counter-clockwise from its corner on the reveal and the right. The index of the layer
    /// with the two; `None` without a wrapped layer, for one the frame lies in or touches,
    /// and for an opening without width. Within its own layer the strip is part of the
    /// layer, whose reveal stands into the hole by its thickness ([`Self::plan_sides`]).
    pub(crate) fn plan_wrap(
        &self,
        wall: &WallBody,
        body: &Body,
    ) -> Option<(usize, [Vec<[f64; 2]>; 2])> {
        let hole = Hole::of(self, wall, body, 0.0)?;
        let layer = hole.reveal.wrap_layer?;
        let [far, end] = hole.wrap_span(layer)?;
        let [left, right] = [hole.faces[layer], hole.faces[layer + 1]];
        let near = if far == left { right } else { left };
        if near == end {
            return None;
        }
        let thickness = left - right;
        let [low, high] = [near.min(end), near.max(end)];
        let at_from = |inset: f64, across: f64| hole.point(inset - hole.splay(across), across);
        let at_to =
            |inset: f64, across: f64| hole.point(hole.width - inset + hole.splay(across), across);
        Some((
            layer,
            [
                vec![
                    at_from(0.0, low),
                    at_from(thickness, low),
                    at_from(thickness, high),
                    at_from(0.0, high),
                ],
                vec![
                    at_to(thickness, low),
                    at_to(0.0, low),
                    at_to(0.0, high),
                    at_to(thickness, high),
                ],
            ],
        ))
    }
}

/// The hole of a [`WallOpening`] in its wall, worked out: positions along the chord between
/// the ends of the opening (from the end nearer the start) and across it (towards its left,
/// like across the axis), heights in project coordinates.
struct Hole {
    /// The outline of an arched or round opening in absolute z (#439).
    outline: Option<ShapeOutline>,
    from: [f64; 2],
    along: [f64; 2],
    left: [f64; 2],
    /// Length of the chord, the width of the rough opening.
    width: f64,
    /// How far across the chord the hole reaches on either side, beyond the wall.
    reach: f64,
    /// Where across the hole bends: the middle of the frame, else of the wall's thickness.
    bend_at: f64,
    /// 1 if the exterior face is the left one, -1 if the right one.
    outward: f64,
    /// The faces between the layers across the axis, from the left face to the right one.
    faces: Vec<f64>,
    bottom: f64,
    top: f64,
    /// Whether the bottom and the top lie within the wall, where they are a sill and a head.
    has_sill: bool,
    has_head: bool,
    /// The names of the sides at the end nearer the start and at the other one.
    at_from: &'static str,
    at_to: &'static str,
    reveal: Reveal,
}

/// The names of the faces of a [`Hole::prism`]: at its two ends across, at its sides, at its
/// bottom and its top.
struct PrismNames {
    ends: [&'static str; 2],
    sides: Option<&'static str>,
    bottom: &'static str,
    top: &'static str,
}

impl Hole {
    fn of(opening: &WallOpening, wall: &WallBody, body: &Body, z: f64) -> Option<Self> {
        let [from, to] = opening.ends;
        let chord = [to[0] - from[0], to[1] - from[1]];
        let width = chord[0].hypot(chord[1]);
        if width == 0.0 {
            return None;
        }
        let along = [chord[0] / width, chord[1] / width];
        // On an arc the wall lies farther from the chord in its middle, by its sagitta.
        let centre = body.point((body.along(from) + body.along(to)) / 2.0, 0.0);
        let sagitta =
            ((from[0] + to[0]) / 2.0 - centre[0]).hypot((from[1] + to[1]) / 2.0 - centre[1]);
        let [right_face, left_face] = wall.faces_across_axis();
        let lean = wall.inclination.to_radians().tan().abs() * wall.height;
        let mut faces = vec![left_face];
        for thickness in &wall.layer_thicknesses {
            faces.push(faces[faces.len() - 1] - thickness);
        }
        let exterior = opening.exterior_side.unwrap_or(WallSide::Left);
        // Seen from outside on the left face the end of the axis lies to the left, on the
        // right face its start.
        let [at_from, at_to] = match exterior {
            WallSide::Left => ["reveal-right", "reveal-left"],
            WallSide::Right => ["reveal-left", "reveal-right"],
        };
        let has_sill = opening.bottom > 0.0;
        let has_head = opening.top < wall.height;
        Some(Self {
            outline: opening.outline.map(|outline| outline.moved(0.0, z)),
            from,
            along,
            left: [-along[1], along[0]],
            width,
            reach: right_face.abs().max(left_face.abs()) + sagitta + lean + BEYOND,
            bend_at: match opening.reveal.frame {
                Some([exterior, interior]) => (exterior + interior) / 2.0,
                None => (right_face + left_face) / 2.0,
            },
            outward: match exterior {
                WallSide::Left => 1.0,
                WallSide::Right => -1.0,
            },
            faces,
            bottom: z + if has_sill {
                opening.bottom
            } else {
                opening.bottom.min(0.0) - BEYOND
            },
            top: z + if has_head {
                opening.top
            } else {
                opening.top.max(wall.height) + BEYOND
            },
            has_sill,
            has_head,
            at_from,
            at_to,
            reveal: opening.reveal,
        })
    }

    /// The point `along` metres along the chord from the end nearer the start and `across`
    /// beside it.
    fn point(&self, along: f64, across: f64) -> [f64; 2] {
        [
            self.from[0] + self.along[0] * along + self.left[0] * across,
            self.from[1] + self.along[1] * along + self.left[1] * across,
        ]
    }

    /// How far a side of the hole gives way at `across`, from the bend: by the
    /// tangent of the angle of the exterior or the interior reveal per metre.
    fn splay(&self, across: f64) -> f64 {
        let depth = across - self.bend_at;
        let angle = if depth * self.outward > 0.0 {
            self.reveal.exterior_angle
        } else {
            self.reveal.interior_angle
        };
        depth.abs() * angle.to_radians().tan()
    }

    /// Whether `across` lies on the interior side of the bend.
    fn is_inside(&self, across: f64) -> bool {
        (across - self.bend_at) * self.outward < 0.0
    }

    /// The part of the hole between `first` and `last` across, its sides `inset` into the
    /// hole, extruded from `bottom` to `top`: in plan its two sides as they give way
    /// ([`Self::splay`]), bent at the bend where it lies between them.
    fn prism(
        &self,
        [first, last]: [f64; 2],
        inset: f64,
        [bottom, top]: [f64; 2],
        names: PrismNames,
    ) -> Solid {
        let straight = self.reveal.exterior_angle == 0.0 && self.reveal.interior_angle == 0.0;
        let mut acrosses = vec![first];
        if !straight && (self.bend_at - first) * (self.bend_at - last) < 0.0 {
            acrosses.push(self.bend_at);
        }
        acrosses.push(last);
        let at_to = |across: f64| self.point(self.width - inset + self.splay(across), across);
        let at_from = |across: f64| self.point(inset - self.splay(across), across);
        let side = |name: &str| names.sides.unwrap_or(name).to_string();
        let mut segments = Vec::new();
        let mut edges = Vec::new();
        segments.push(Segment::Line { end: at_to(first) });
        edges.push(names.ends[0].to_string());
        for &across in &acrosses[1..] {
            segments.push(Segment::Line { end: at_to(across) });
            edges.push(side(self.at_to));
        }
        segments.push(Segment::Line { end: at_from(last) });
        edges.push(names.ends[1].to_string());
        for &across in acrosses.iter().rev().skip(1) {
            segments.push(Segment::Line {
                end: at_from(across),
            });
            edges.push(side(self.at_from));
        }
        Solid::Extrude {
            profile: Profile {
                z: bottom,
                start: at_from(first),
                segments,
            },
            vector: [0.0, 0.0, top - bottom],
            names: FaceNames {
                edges,
                bottom: names.bottom.to_string(),
                top: names.top.to_string(),
            },
        }
    }

    /// The plane of a splayed head at the height `top`, rising from the bend
    /// towards the interior face; a [`Solid::Trim`] by it keeps what lies below.
    fn head_plane(&self, top: f64) -> Plane {
        let slope = self.outward * self.reveal.head_angle.to_radians().tan();
        let [x, y] = self.point(0.0, self.bend_at);
        Plane {
            point: [x, y, top],
            normal: [self.left[0] * slope, self.left[1] * slope, 1.0],
        }
    }

    /// The plane of a splayed sill at the height `bottom`, falling from the bend
    /// towards the interior face; a [`Solid::Trim`] by it keeps what lies above.
    fn sill_plane(&self, bottom: f64) -> Plane {
        let slope = self.outward * self.reveal.sill_angle.to_radians().tan();
        let [x, y] = self.point(0.0, self.bend_at);
        Plane {
            point: [x, y, bottom],
            normal: [self.left[0] * slope, self.left[1] * slope, -1.0],
        }
    }

    /// Whether the head and the sill slant.
    fn slants(&self) -> [bool; 2] {
        [
            self.has_head && self.reveal.head_angle != 0.0,
            self.has_sill && self.reveal.sill_angle != 0.0,
        ]
    }

    /// How far a slanting head rises or a sill falls at most within the reach of the hole.
    fn rise(&self, angle: f64) -> f64 {
        2.0 * self.reach * angle.to_radians().tan() + BEYOND
    }

    /// `solid` trimmed by the slanting head at `top` and the slanting sill at `bottom`, where
    /// they slant, the cut faces named `names` (head, sill).
    fn slanted(&self, solid: Solid, [bottom, top]: [f64; 2], names: [&str; 2]) -> Solid {
        let [head, sill] = self.slants();
        let mut solid = solid;
        if head {
            solid = Solid::Trim {
                solid: Box::new(solid),
                plane: self.head_plane(top),
                name: names[0].to_string(),
            };
        }
        if sill {
            solid = Solid::Trim {
                solid: Box::new(solid),
                plane: self.sill_plane(bottom),
                name: names[1].to_string(),
            };
        }
        solid
    }

    /// How far the sides of the hole in the layer `layer` stand into it: by the rebate in the
    /// outer layer, the one on the exterior side; 0 in any other.
    fn inset(&self, layer: usize) -> f64 {
        let outer = if self.outward > 0.0 {
            0
        } else {
            self.faces.len().saturating_sub(2)
        };
        if layer == outer {
            self.reveal.rebate_depth
        } else {
            0.0
        }
    }

    /// Where the strip of the layer `layer` runs across if it is the wrapped layer: from the
    /// face of the layer away from the bend to the face of the frame towards it (the bend
    /// without a frame), the far face first; `None` for another layer and for one the frame
    /// or the bend lies in.
    fn wrap_span(&self, layer: usize) -> Option<[f64; 2]> {
        // An arched or round opening wraps no layer (#439).
        if self.reveal.wrap_layer != Some(layer) || self.outline.is_some() {
            return None;
        }
        let [left, right] = [*self.faces.get(layer)?, *self.faces.get(layer + 1)?];
        let [low, high] = match self.reveal.frame {
            Some([a, b]) => [a.min(b), a.max(b)],
            None => [self.bend_at; 2],
        };
        if high < right {
            Some([left, high])
        } else if low > left {
            Some([right, low])
        } else {
            None
        }
    }

    /// The hole in the layer `layer`: with the rebate if it is the outer layer, and with the
    /// wedges of a slanting head and sill inside the bend.
    fn solid(&self, layer: usize) -> Solid {
        let inset = self.inset(layer);
        if let Some(outline) = self.outline {
            return self.shaped(outline, inset);
        }
        let top = if self.has_head {
            self.top - inset
        } else {
            self.top
        };
        let level = self.prism(
            [-self.reach, self.reach],
            inset,
            [self.bottom, top],
            PrismNames {
                ends: ["opening"; 2],
                sides: None,
                bottom: "reveal-bottom",
                top: "reveal-top",
            },
        );
        let [head, sill] = self.slants();
        if !head && !sill {
            return level;
        }
        let middle = (self.bottom + top) / 2.0;
        let wedge = self.prism(
            [self.bend_at, -self.outward * self.reach],
            inset,
            [
                if sill {
                    self.bottom - self.rise(self.reveal.sill_angle)
                } else {
                    middle
                },
                if head {
                    top + self.rise(self.reveal.head_angle)
                } else {
                    middle
                },
            ],
            PrismNames {
                ends: ["opening"; 2],
                sides: None,
                bottom: "opening",
                top: "opening",
            },
        );
        let wedge = self.slanted(wedge, [self.bottom, top], ["reveal-top", "reveal-bottom"]);
        Solid::Union(Box::new(level), Box::new(wedge))
    }

    /// The hole of an arched or round opening (#439) in a layer whose rebate stands `inset`
    /// into it: its outline narrower by it at the sides and lower at the crown, upright in
    /// the wall and through it, reaching below the bottom of the wall where it has no sill (an
    /// arch; a circle stays as it is). A splayed reveal, head or sill is left out, as the
    /// Project Kernel allows none (`revealNotForShape`). Its faces name the reveals like
    /// [`Self::solid`]: the bottom (the lower half of a circle) `reveal-bottom`, the arc (the
    /// upper half) `reveal-top`, the sides `reveal-left` and `reveal-right`.
    fn shaped(&self, outline: ShapeOutline, inset: f64) -> Solid {
        let lower = if outline.kind() == OutlineKind::Circle {
            0.0
        } else {
            outline.up()[0] - self.bottom
        };
        let outline = outline.inset([inset, -lower, inset, inset]);
        let (profile, sides) = shaped::profile(&outline);
        let names = FaceNames {
            edges: sides
                .iter()
                .map(|side| {
                    match side {
                        OutlineSide::Bottom => "reveal-bottom",
                        OutlineSide::End => self.at_to,
                        OutlineSide::Top => "reveal-top",
                        OutlineSide::Start => self.at_from,
                    }
                    .to_string()
                })
                .collect(),
            bottom: "opening".to_string(),
            top: "opening".to_string(),
        };
        shaped::upright(
            self.from,
            self.along,
            profile,
            [-self.reach, self.reach],
            names,
        )
    }

    /// The strip of the layer `layer` in the reveal if it is the wrapped one: from its face
    /// away from the frame up to the frame ([`Self::wrap_span`]), as thick as the layer, along
    /// the sides and the head of the hole, its faces inside the hole the reveals; `None` for
    /// another layer and for one the frame lies in.
    fn wrap_strip(&self, layer: usize) -> Option<Solid> {
        let [far, end] = self.wrap_span(layer)?;
        let thickness = self.faces[layer] - self.faces[layer + 1];
        let inside = self.is_inside(far);
        let slants = |solid: Solid, [bottom, top]: [f64; 2], names: [&str; 2]| {
            if inside {
                self.slanted(solid, [bottom, top], names)
            } else {
                solid
            }
        };
        let [head, sill] = self.slants();
        let high = |top: f64| {
            if inside && head {
                top + self.rise(self.reveal.head_angle)
            } else {
                top
            }
        };
        let low = if inside && sill {
            self.bottom - self.rise(self.reveal.sill_angle)
        } else {
            self.bottom
        };
        let outer = slants(
            self.prism(
                [end, far],
                0.0,
                [low, high(self.top)],
                PrismNames {
                    ends: ["wrap"; 2],
                    sides: Some("wrap"),
                    bottom: "wrap",
                    top: "wrap",
                },
            ),
            [self.bottom, self.top],
            ["wrap", "wrap"],
        );
        let toward = (far - end).signum();
        let top = if self.has_head {
            self.top - thickness
        } else {
            self.top + BEYOND
        };
        let open = self.prism(
            [end - toward * BEYOND, far + toward * BEYOND],
            thickness,
            [self.bottom - self.rise(self.reveal.sill_angle), high(top)],
            PrismNames {
                ends: ["opening"; 2],
                sides: None,
                bottom: "opening",
                top: "reveal-top",
            },
        );
        let open = if inside && head {
            Solid::Trim {
                solid: Box::new(open),
                plane: self.head_plane(top),
                name: "reveal-top".to_string(),
            }
        } else {
            open
        };
        Some(Solid::Difference(Box::new(outer), Box::new(open)))
    }
}
