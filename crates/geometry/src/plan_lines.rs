//! The lines of a wall's floor plan cut, each of its kind ([`WallBody::plan_lines`]).
//!
//! The lines run along the outlines of the cut areas, split by what they show: the outer
//! faces are contour; the face between two areas is a boundary where the layers on both
//! sides of it are, and contour where only one of them is (where a wall butting into it at
//! a T joint cuts one of them away, or where one runs on into a partner at an L corner);
//! a square end shows the end of each layer, an end cut at a joint or a notch contour.
//!
//! [`WallBody::plan_lines`]: crate::WallBody::plan_lines

use crate::corner::{Body, EndCut, PathPoint};
use crate::wall_body::{CutGroup, Footprint};
use crate::{CHORD_TOLERANCE, Profile, Segment};

/// A line of a wall's floor plan ([`WallBody::plan_lines`](crate::WallBody::plan_lines)):
/// an open polyline of one kind.
#[derive(Debug, Clone, PartialEq)]
pub struct PlanLine {
    /// What the line shows of the wall.
    pub kind: PlanLineKind,
    /// The polyline from its first point to its last, arcs split into chords no farther
    /// than [`CHORD_TOLERANCE`] from them; a closed line repeats its first point at the end.
    pub points: Vec<[f64; 2]>,
}

/// What a line of a wall's floor plan shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanLineKind {
    /// The outline of the cut wall at its faces and at its joints (Kontur).
    Contour,
    /// The boundary between the layer `layer` and the layer after it (Schichtlinie).
    Boundary { layer: usize },
    /// The end of the layer `layer` at a free end of the wall (Endlinie).
    End { layer: usize },
    /// The outline of a wall below the cut plane, seen from above (Ansichtslinie).
    View,
    /// A line of the symbol of a component, neither cut nor seen (Symbollinie), e.g. the
    /// opened leaf of a door and its swing arc (#335).
    Symbol,
}

/// Distance along the axis (metres) within which two ends of lines on a face count as one.
const SAME_ALONG: f64 = 1e-7;

/// The lines of the cut at `footprint` of the areas `groups`, from the left face to the
/// right one.
pub(crate) fn cut_lines(footprint: &Footprint, groups: &[CutGroup]) -> Vec<PlanLine> {
    let body = &footprint.body;
    let pieces: Vec<Vec<Piece>> = groups
        .iter()
        .map(|group| {
            footprint
                .piece_ends(group.right(), group.left(), group.layers[0])
                .into_iter()
                .filter_map(|(start, end)| Piece::of(body, start, end, group))
                .collect()
        })
        .collect();
    let mut lines = Vec::new();
    for (index, (group, own)) in groups.iter().zip(&pieces).enumerate() {
        // Whether the group before or after shares a face with this one; not across a layer
        // left out of the plan (#588).
        let touches = |left: &CutGroup, right: &CutGroup| {
            left.layers.last().map(|last| last + 1) == right.layers.first().copied()
        };
        if index == 0 || !touches(&groups[index - 1], group) {
            for piece in own {
                lines.push(piece.left.line(body, group.left(), PlanLineKind::Contour));
            }
        }
        for piece in own {
            lines.extend(end_lines(body, group, &piece.start, &piece.start_path));
            lines.extend(end_lines(body, group, &piece.end, &piece.end_path));
        }
        let next = groups
            .get(index + 1)
            .filter(|next| touches(group, next))
            .and_then(|_| pieces.get(index + 1));
        match next {
            Some(next) => lines.extend(boundary_lines(body, group, own, next)),
            None => {
                for piece in own {
                    lines.push(piece.right.line(body, group.right(), PlanLineKind::Contour));
                }
            }
        }
    }
    lines
}

/// The lines at the end `cut` of a piece of `group`, whose path from the right to the
/// left is `path`: the end of each layer at a square end, contour at any other.
fn end_lines(body: &Body, group: &CutGroup, cut: &EndCut, path: &[PathPoint]) -> Vec<PlanLine> {
    match cut {
        EndCut::Square { .. } => group
            .layers
            .iter()
            .zip(group.faces.windows(2))
            .map(|(&layer, faces)| PlanLine {
                kind: PlanLineKind::End { layer },
                points: polyline(&cut.path(body, faces[1], faces[0], false)),
            })
            .collect(),
        EndCut::Joint(_) | EndCut::Notch { .. } => vec![PlanLine {
            kind: PlanLineKind::Contour,
            points: polyline(path),
        }],
    }
}

/// The lines on the face between `group` and the group right of it: the boundary where
/// the pieces `own` of `group` and `next` of the other one both run along it, contour
/// where only one of them does.
fn boundary_lines(body: &Body, group: &CutGroup, own: &[Piece], next: &[Piece]) -> Vec<PlanLine> {
    let face = group.right();
    let layer = group.layers[group.layers.len() - 1];
    let rights: Vec<Span> = own.iter().map(|piece| piece.right).collect();
    let lefts: Vec<Span> = next.iter().map(|piece| piece.left).collect();
    let boundary = overlaps(&rights, &lefts)
        .into_iter()
        .map(|span| span.line(body, face, PlanLineKind::Boundary { layer }));
    let contour = outside(&rights, &lefts)
        .into_iter()
        .chain(outside(&lefts, &rights))
        .map(|span| span.line(body, face, PlanLineKind::Contour));
    boundary.chain(contour).collect()
}

/// A piece of an area of the cut: how it begins and ends, the paths of its ends from its
/// right face to its left one, and where it runs along its right and its left face.
struct Piece {
    start: EndCut,
    end: EndCut,
    start_path: Vec<PathPoint>,
    end_path: Vec<PathPoint>,
    right: Span,
    left: Span,
}

impl Piece {
    /// The piece of `group` from `start` to `end`; `None` if an end has no path.
    fn of(body: &Body, start: EndCut, end: EndCut, group: &CutGroup) -> Option<Self> {
        let start_path = start.path(body, group.right(), group.left(), false);
        let end_path = end.path(body, group.right(), group.left(), false);
        let mark = |point: &PathPoint| Mark {
            along: body.along(point.point),
            point: point.point,
        };
        Some(Self {
            right: Span {
                from: mark(start_path.first()?),
                to: mark(end_path.first()?),
            },
            left: Span {
                from: mark(start_path.last()?),
                to: mark(end_path.last()?),
            },
            start,
            end,
            start_path,
            end_path,
        })
    }
}

/// A point on a face of the wall and how far along the axis it lies.
#[derive(Debug, Clone, Copy)]
struct Mark {
    along: f64,
    point: [f64; 2],
}

/// A stretch of a face of the wall from one point on it towards the end of the wall.
#[derive(Debug, Clone, Copy)]
struct Span {
    from: Mark,
    to: Mark,
}

impl Span {
    /// Whether the stretch has no length worth a line.
    fn is_empty(&self) -> bool {
        self.to.along - self.from.along < SAME_ALONG
    }

    /// The stretch on the face `across` as a line of the kind `kind`.
    fn line(&self, body: &Body, across: f64, kind: PlanLineKind) -> PlanLine {
        let path = [
            PathPoint {
                point: self.from.point,
                through: None,
            },
            PathPoint {
                point: self.to.point,
                through: body.face_between(across, self.from.point, self.to.point),
            },
        ];
        PlanLine {
            kind,
            points: polyline(&path),
        }
    }
}

/// Of two marks the one farther along the axis; the first if they count as one.
fn later(a: Mark, b: Mark) -> Mark {
    if b.along - a.along >= SAME_ALONG {
        b
    } else {
        a
    }
}

/// Of two marks the one less far along the axis; the first if they count as one.
fn earlier(a: Mark, b: Mark) -> Mark {
    if a.along - b.along >= SAME_ALONG {
        b
    } else {
        a
    }
}

/// The stretches where one of `spans` and one of `others` run along the same face.
fn overlaps(spans: &[Span], others: &[Span]) -> Vec<Span> {
    spans
        .iter()
        .flat_map(|span| {
            others.iter().map(move |other| Span {
                from: later(span.from, other.from),
                to: earlier(span.to, other.to),
            })
        })
        .filter(|span| !span.is_empty())
        .collect()
}

/// The parts of `spans` along which none of `others` runs.
fn outside(spans: &[Span], others: &[Span]) -> Vec<Span> {
    let mut parts: Vec<Span> = spans
        .iter()
        .filter(|span| !span.is_empty())
        .copied()
        .collect();
    for other in others.iter().filter(|other| !other.is_empty()) {
        parts = parts
            .into_iter()
            .flat_map(|part| {
                [
                    Span {
                        from: part.from,
                        to: earlier(part.to, other.from),
                    },
                    Span {
                        from: later(part.from, other.to),
                        to: part.to,
                    },
                ]
            })
            .filter(|part| !part.is_empty())
            .collect();
    }
    parts
}

/// The points of the open path `path`, its arcs split into chords like the outlines of the
/// cut areas.
fn polyline(path: &[PathPoint]) -> Vec<[f64; 2]> {
    let Some((first, rest)) = path.split_first() else {
        return Vec::new();
    };
    let profile = Profile {
        z: 0.0,
        start: first.point,
        segments: rest
            .iter()
            .map(|point| match point.through {
                Some(through) => Segment::Arc {
                    through,
                    end: point.point,
                },
                None => Segment::Line { end: point.point },
            })
            .collect(),
    };
    let mut points = profile.polyline(CHORD_TOLERANCE);
    points.extend(rest.last().map(|point| point.point));
    points
}

/// The `lines` of what stands in a wall, such as a window, as far as they lie between the
/// faces `cut_off`, right then left across the chord from `ends[0]` to `ends[1]` (see
/// [`WallBody::plan_faces_cut_off`](crate::WallBody::plan_faces_cut_off)). Symbol lines, such
/// as the swing of a door, stay whole.
pub(crate) fn between_faces(
    lines: Vec<PlanLine>,
    ends: [[f64; 2]; 2],
    cut_off: [Option<f64>; 2],
) -> Vec<PlanLine> {
    if cut_off == [None, None] {
        return lines;
    }
    let [from, to] = ends;
    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
    let left = [-(to[1] - from[1]) / length, (to[0] - from[0]) / length];
    let across = |point: [f64; 2]| (point[0] - from[0]) * left[0] + (point[1] - from[1]) * left[1];
    // How far a point lies beyond each face that cuts off.
    let beyond: Vec<(f64, f64)> = [-1.0, 1.0]
        .into_iter()
        .zip(cut_off)
        .filter_map(|(outward, face)| Some((outward, face?)))
        .collect();
    let mut kept = Vec::new();
    for line in lines {
        if line.kind == PlanLineKind::Symbol {
            kept.push(line);
            continue;
        }
        let closed = line.points.len() > 2 && line.points.first() == line.points.last();
        if closed {
            let mut points = line.points[1..].to_vec();
            for &(outward, face) in &beyond {
                points = clip_polygon(&points, |point| outward * (across(point) - face));
            }
            // One that only touches the face has no area left.
            let inside = points.iter().any(|&point| {
                beyond
                    .iter()
                    .all(|&(out, face)| out * (across(point) - face) < -1e-9)
            });
            if points.len() > 2 && inside {
                points.push(points[0]);
                kept.push(PlanLine { points, ..line });
            }
            continue;
        }
        for segment in line.points.windows(2) {
            let mut segment = Some([segment[0], segment[1]]);
            for &(outward, face) in &beyond {
                segment = segment.and_then(|[a, b]| {
                    let [here, there] = [a, b].map(|point| outward * (across(point) - face));
                    if here > 1e-9 && there > 1e-9 {
                        return None;
                    }
                    let at = || between(a, b, here / (here - there));
                    Some([
                        if here > 1e-9 { at() } else { a },
                        if there > 1e-9 { at() } else { b },
                    ])
                });
            }
            if let Some(segment) = segment {
                kept.push(PlanLine {
                    kind: line.kind,
                    points: segment.to_vec(),
                });
            }
        }
    }
    kept
}

/// The point the share `share` of the way from `a` to `b`.
fn between(a: [f64; 2], b: [f64; 2], share: f64) -> [f64; 2] {
    [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share]
}

/// The part of the polygon `points` where `distance` is not positive.
fn clip_polygon(points: &[[f64; 2]], distance: impl Fn([f64; 2]) -> f64) -> Vec<[f64; 2]> {
    let mut kept = Vec::new();
    for (index, &point) in points.iter().enumerate() {
        let next = points[(index + 1) % points.len()];
        let [here, there] = [distance(point), distance(next)];
        if here <= 0.0 {
            kept.push(point);
        }
        if (here < 0.0 && there > 0.0) || (here > 0.0 && there < 0.0) {
            kept.push(between(point, next, here / (here - there)));
        }
    }
    kept
}
