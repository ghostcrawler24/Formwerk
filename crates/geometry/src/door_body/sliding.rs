//! The sliding door in front of the wall (#442) as a body and in the floor plan: one closed
//! leaf of the kind of the hinged door's (plain, with a glazed cutout, all of glass), standing
//! beside the wall on the side the door is given with a clearance of [`STANDOFF`], as wide as
//! the rough opening and the overlap on either side. It has no frame; the hole in the wall is
//! the wall's. In the plan the closed leaf is drawn as the cut leaf of a window is, and the
//! leaf where it has run to dashed, with an arrow from the one to the other.
//!
//! The sliding door into the wall (#443) stands with its leaf in the middle of its pocket
//! (`SlidingLeaf::pocket`), from the far edge of the opening into the pocket by its overlap,
//! its handle near that edge; its plan shows the lines of the pocket instead of the dashed
//! leaf.

use project_kernel::{LeafKind, WallSide};

use super::{
    ARC_DASH, CUTOUT_GLASS_THICKNESS, CUTOUT_OVERLAP, DoorBody, HANDLE_DEPTH, HANDLE_FROM_EDGE,
    HANDLE_HEIGHT, HANDLE_LENGTH, HANDLE_SIZE, Leaf, Part, SlidingLeaf,
};
use crate::plan_lines::between_faces;
use crate::{PlanLine, PlanLineKind};

/// How far the leaf stands from the face of the wall (metres): more than the handle stands off
/// its face, so that it does not touch the wall.
const STANDOFF: f64 = 0.06;

/// The length and the half width of the head of the arrow of the direction (metres).
const ARROW_HEAD: [f64; 2] = [0.12, 0.05];

impl DoorBody {
    /// The parts of a sliding door in the order of their names: its closed leaf (`leaf`, or
    /// `leaf-glass` of one all of glass) from its undercut up to the top of the rough opening,
    /// in front of the face of the wall on its swing side, with the hole of its glazed cutout or
    /// the recesses of its panels; the glass (`leaf-glass`) of the cutout; and the handle
    /// (`handle`) on either face of the leaf, near its edge towards the direction it runs to.
    /// The cutout lies from the edge away from that direction.
    pub(super) fn sliding_parts(&self, sliding: &SlidingLeaf) -> Vec<Part> {
        let length = self.chord_length();
        let [bottom, top] = [self.floor + self.bottom, self.floor + self.top];
        let [low, high] = [
            self.wall_faces[0].min(self.wall_faces[1]),
            self.wall_faces[0].max(self.wall_faces[1]),
        ];
        let across = match (&sliding.pocket, self.swing_side) {
            // In the middle of its pocket (#443).
            (Some(pocket), _) => {
                let middle = (pocket.across[0] + pocket.across[1]) / 2.0;
                [
                    middle - self.leaf_thickness / 2.0,
                    middle + self.leaf_thickness / 2.0,
                ]
            }
            (None, WallSide::Left) => [high + STANDOFF, high + STANDOFF + self.leaf_thickness],
            (None, WallSide::Right) => [low - STANDOFF - self.leaf_thickness, low - STANDOFF],
        };
        let up = [bottom + self.undercut, top];
        // The hinge of the other kinds of leaf is the edge away from the way it runs.
        let closing = match sliding.slide_to {
            WallSide::Left => -1.0,
            WallSide::Right => 1.0,
        };
        // Into the wall it closes against the far edge of the opening and stays by its
        // overlap in the pocket (#443).
        let along = match (&sliding.pocket, sliding.slide_to) {
            (None, _) => [-sliding.overlap, length + sliding.overlap],
            (Some(_), WallSide::Left) => [-sliding.overlap, length],
            (Some(_), WallSide::Right) => [0.0, length + sliding.overlap],
        };
        let leaf = Leaf { along, closing };
        let cutout = self.cutout.map(|[x, y, width, height]| {
            let along = if leaf.closing > 0.0 {
                [leaf.along[0] + x, leaf.along[0] + x + width]
            } else {
                [leaf.along[1] - x - width, leaf.along[1] - x]
            };
            [along, [up[0] + y, up[0] + y + height]]
        });
        let glass = self.leaf_kind == LeafKind::AllGlass;
        let mut parts = vec![Part {
            name: if glass { "leaf-glass" } else { "leaf" },
            along: leaf.along,
            across,
            up,
            cuts: cutout
                .map(|[along, up]| {
                    [
                        along,
                        [across[0] - CUTOUT_OVERLAP, across[1] + CUTOUT_OVERLAP],
                        up,
                    ]
                })
                .into_iter()
                .chain(self.panel_recesses(&leaf, across, up))
                .collect(),
        }];
        if let Some([along, up]) = cutout {
            let middle = (across[0] + across[1]) / 2.0;
            let half = CUTOUT_GLASS_THICKNESS.min(self.leaf_thickness) / 2.0;
            parts.push(Part {
                name: "leaf-glass",
                along,
                across: [middle - half, middle + half],
                up,
                cuts: Vec::new(),
            });
        }
        if self.handle {
            // At the edge the leaf runs towards, which a hand takes hold of; into the wall at
            // the edge that closes the opening, the other one being in the pocket (#443).
            let toward = if sliding.pocket.is_some() {
                -leaf.closing
            } else {
                leaf.closing
            };
            let edge = if toward > 0.0 {
                leaf.along[1]
            } else {
                leaf.along[0]
            };
            let ends = [
                edge - toward * HANDLE_FROM_EDGE,
                edge - toward * (HANDLE_FROM_EDGE + HANDLE_LENGTH),
            ];
            let along = [ends[0].min(ends[1]), ends[0].max(ends[1])];
            let height = bottom + HANDLE_HEIGHT;
            for across in [
                [across[0] - HANDLE_DEPTH, across[0]],
                [across[1], across[1] + HANDLE_DEPTH],
            ] {
                parts.push(Part {
                    name: "handle",
                    along,
                    across,
                    up: [height - HANDLE_SIZE / 2.0, height + HANDLE_SIZE / 2.0],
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

    /// The lines of the floor plan of a sliding door with the cut plane at `cut_z` (absolute
    /// z): the outline of its closed leaf as contour where the plane cuts it, as view line
    /// below the plane, nothing above it; then, while the plane passes through the opening,
    /// the symbol (`Symbol`): the leaf where it has run to as dashes of 5 cm with 5 cm
    /// between them along its outline, and an arrow along the middle of the leaf from the
    /// middle of the closed one to that of the open one, its head of two lines in one. A leaf
    /// that runs into the wall shows the lines of its pocket in the wall (`Contour`) instead of
    /// the dashed leaf (#443), as far as they lie between the faces `cut_off` of the wall (#588).
    pub(super) fn sliding_plan_lines(
        &self,
        sliding: &SlidingLeaf,
        cut_z: f64,
        cut_off: [Option<f64>; 2],
    ) -> Vec<PlanLine> {
        let parts = self.sliding_parts(sliding);
        let Some(leaf) = parts
            .iter()
            .find(|part| matches!(part.name, "leaf" | "leaf-glass"))
        else {
            return Vec::new();
        };
        let mut lines = Vec::new();
        let kind = if leaf.up[1] <= cut_z {
            Some(PlanLineKind::View)
        } else if leaf.up[0] <= cut_z {
            Some(PlanLineKind::Contour)
        } else {
            None
        };
        if let Some(kind) = kind {
            lines.push(PlanLine {
                kind,
                points: self.closed_outline(leaf, 0.0),
            });
        }
        if !(self.floor + self.bottom <= cut_z && cut_z < self.floor + self.top) {
            return lines;
        }
        let way = match sliding.slide_to {
            WallSide::Left => -1.0,
            WallSide::Right => 1.0,
        };
        let shift = way * sliding.travel;
        // The lines of the pocket in the wall show where the leaf runs to (#443).
        let open = match &sliding.pocket {
            Some(pocket) => {
                let in_wall = pocket.plan_lines(|along, across| self.point(along, across));
                lines.extend(between_faces(in_wall, self.ends, cut_off));
                Vec::new()
            }
            None => self.closed_outline(leaf, shift),
        };
        let [dash, gap] = ARC_DASH;
        for edge in open.windows(2) {
            let [from, to] = [edge[0], edge[1]];
            let length = (to[0] - from[0]).hypot(to[1] - from[1]);
            let at_distance = |distance: f64| {
                [
                    from[0] + (to[0] - from[0]) * distance / length,
                    from[1] + (to[1] - from[1]) * distance / length,
                ]
            };
            let mut at = 0.0;
            while at < length - 1e-9 {
                lines.push(PlanLine {
                    kind: PlanLineKind::Symbol,
                    points: vec![at_distance(at), at_distance((at + dash).min(length))],
                });
                at += dash + gap;
            }
        }
        let middle = (leaf.across[0] + leaf.across[1]) / 2.0;
        let start = (leaf.along[0] + leaf.along[1]) / 2.0;
        let tip = start + shift;
        let [head, half] = ARROW_HEAD;
        lines.push(PlanLine {
            kind: PlanLineKind::Symbol,
            points: vec![self.point(start, middle), self.point(tip, middle)],
        });
        lines.push(PlanLine {
            kind: PlanLineKind::Symbol,
            points: vec![
                self.point(tip - way * head, middle + half),
                self.point(tip, middle),
                self.point(tip - way * head, middle - half),
            ],
        });
        lines
    }

    /// The outline of `part` moved `shift` along the chord, closed, counter-clockwise.
    fn closed_outline(&self, part: &Part, shift: f64) -> Vec<[f64; 2]> {
        let moved = Part {
            along: part.along.map(|along| along + shift),
            ..part.clone()
        };
        let mut points = self.outline(&moved);
        points.push(points[0]);
        points
    }
}
