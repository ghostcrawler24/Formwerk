//! The wall pocket (Wandtasche, #443) of a pocket door: a cavity inside its wall beside the hole
//! of the door, as the Project Kernel derives it (`project_kernel::WallPocket`). In 3D it is cut
//! out of every layer it passes together with the hole ([`OpeningPocket::cut`]), so that the
//! two are one cavity that opens into the hole; in the floor plan it is lines in the wall, its
//! two faces and its end inside the wall, which the door draws (`door_body/sliding.rs`), while
//! the cut areas of the wall stay whole.

use crate::{FaceNames, PlanLine, PlanLineKind, Profile, Segment, Solid};

/// How far the pocket reaches into the hole of its door, and beyond the end of its wall where it
/// reaches it (metres), so that none of its faces lies on a face of the hole or of the wall.
const BEYOND: f64 = 0.1;

/// Two lengths are the same within this many metres.
const TOLERANCE: f64 = 1e-6;

/// The pocket of a pocket door in neutral types, in the frame of its opening: positions along
/// the chord of the opening from its end nearer the start of the axis of the wall, across the
/// axis towards its left (metres); as high as the opening.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpeningPocket {
    /// From and to where it lies along the chord: past the other end of the opening, or before
    /// this one.
    pub along: [f64; 2],
    /// The part of `along` within the length of the wall; `None` for none.
    pub along_in_wall: Option<[f64; 2]>,
    /// Its faces across the axis, the one nearer the right face of the wall first.
    pub across: [f64; 2],
}

impl From<&project_kernel::WallPocket> for OpeningPocket {
    fn from(pocket: &project_kernel::WallPocket) -> Self {
        Self {
            along: pocket.along(),
            along_in_wall: pocket.along_in_wall(),
            across: pocket.across(),
        }
    }
}

impl OpeningPocket {
    /// The cavity of the pocket beside a hole `width` wide, as an extrusion from `bottom` to
    /// `top` (absolute z, those of the hole), whose plan point `along` the chord and `across`
    /// the axis is `point`, all its faces named `pocket`. It reaches into the hole by up to half
    /// its width and, where it reaches an end of its wall, which lies `wall` along the chord
    /// (`None` where the wall does not run along the chord), beyond it by [`BEYOND`].
    pub(crate) fn cut(
        &self,
        point: impl Fn(f64, f64) -> [f64; 2],
        width: f64,
        [bottom, top]: [f64; 2],
        wall: Option<[f64; 2]>,
    ) -> Solid {
        let into_hole = (width / 2.0).min(BEYOND);
        let [mut from, mut to] = self.along;
        if from >= width - TOLERANCE {
            from -= into_hole;
        }
        if to <= TOLERANCE {
            to += into_hole;
        }
        if let Some([start, end]) = wall {
            if from <= start + TOLERANCE {
                from = from.min(start) - BEYOND;
            }
            if to >= end - TOLERANCE {
                to = to.max(end) + BEYOND;
            }
        }
        let [right, left] = self.across;
        let corners = [
            point(from, right),
            point(to, right),
            point(to, left),
            point(from, left),
        ];
        Solid::Extrude {
            profile: Profile {
                z: bottom,
                start: corners[0],
                segments: corners[1..]
                    .iter()
                    .chain(&corners[..1])
                    .map(|&end| Segment::Line { end })
                    .collect(),
            },
            vector: [0.0, 0.0, top - bottom],
            names: FaceNames {
                edges: vec!["pocket".to_string(); 4],
                bottom: "pocket".to_string(),
                top: "pocket".to_string(),
            },
        }
    }

    /// The lines of the pocket in the floor plan where it lies in its wall (`Contour`), whose
    /// plan point `along` the chord and `across` the axis is `point`: its two faces from the
    /// opening to its end, then its end across where that lies in the wall; none for a pocket
    /// wholly beyond the wall.
    pub(crate) fn plan_lines(&self, point: impl Fn(f64, f64) -> [f64; 2]) -> Vec<PlanLine> {
        let Some([from, to]) = self.along_in_wall else {
            return Vec::new();
        };
        let [right, left] = self.across;
        let line = |points: Vec<[f64; 2]>| PlanLine {
            kind: PlanLineKind::Contour,
            points,
        };
        let mut lines = vec![
            line(vec![point(from, right), point(to, right)]),
            line(vec![point(from, left), point(to, left)]),
        ];
        // The end away from the opening, where it lies in the wall.
        let end = if self.along[0] >= 0.0 {
            ((self.along[1] - to).abs() <= TOLERANCE).then_some(to)
        } else {
            ((self.along[0] - from).abs() <= TOLERANCE).then_some(from)
        };
        if let Some(end) = end {
            lines.push(line(vec![point(end, right), point(end, left)]));
        }
        lines
    }
}
