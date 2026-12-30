//! The floor plan of a Storey: the pieces its components give at the cut plane, with the
//! tables of the Hatch Patterns, pens and Line Types they are drawn with.

use std::collections::HashSet;

use project_kernel::{
    ProjectSnapshot, RENOVATION_PLAN_COLORS, derive_cut_fills, derive_hatch_patterns,
    derive_line_types, derive_pens, renovation_plan_status,
};

use super::source::ComponentSource;
use super::types::{
    HatchKind, HatchScale, LineTypeKind, LineTypeScale, SceneCutPolygon, SceneDash,
    SceneHatchPattern, SceneLine, SceneLineType, SceneOutline, ScenePen, SceneRenovationColor,
};

/// ID of the Line Type of lines above the cut plane (#606), which the scene brings along: no
/// CAD Attribute of the project, so that a project needs none for it. The table of the scene
/// describes it like any other.
pub(super) const HIDDEN_LINE_TYPE: &str = "builtin:hidden";

/// ID of the Hatch Pattern that fills an area with its pen, brought along like
/// [`HIDDEN_LINE_TYPE`].
pub(super) const SOLID_FILL: &str = "builtin:solid";

/// The Line Type `id` the scene brings along: dashes of 1 mm on paper, 0.5 mm apart.
fn builtin_line_type(id: &str) -> Option<SceneLineType> {
    (id == HIDDEN_LINE_TYPE).then(|| SceneLineType {
        id: id.to_string(),
        kind: LineTypeKind::Dashed,
        dashes: vec![SceneDash {
            dash: 1.0,
            gap: 0.5,
        }],
        scale: LineTypeScale::Paper,
    })
}

/// The Hatch Pattern `id` the scene brings along.
fn builtin_hatch_pattern(id: &str) -> Option<SceneHatchPattern> {
    (id == SOLID_FILL).then(|| SceneHatchPattern {
        id: id.to_string(),
        kind: HatchKind::Solid,
        lines: Vec::new(),
        scale: HatchScale::Model,
        opacity: 100.0,
    })
}

/// The floor plan of a Storey's components with the tables it is drawn with.
pub(super) struct StoreyPlan {
    pub(super) cut_polygons: Vec<SceneCutPolygon>,
    pub(super) outlines: Vec<SceneOutline>,
    pub(super) hatch_patterns: Vec<SceneHatchPattern>,
    pub(super) pens: Vec<ScenePen>,
    pub(super) lines: Vec<SceneLine>,
    pub(super) line_types: Vec<SceneLineType>,
}

/// The colour of each Renovation Status with the components among `components` that have it
/// (#327), new, demolish and existing in this order, each also with no component; a
/// component without the field is new.
pub(super) fn renovation_colors(
    snapshot: &ProjectSnapshot,
    components: &[&dyn ComponentSource],
) -> Vec<SceneRenovationColor> {
    RENOVATION_PLAN_COLORS
        .iter()
        .map(|(status, color)| SceneRenovationColor {
            status: status.to_string(),
            color: color.to_string(),
            entity_ids: components
                .iter()
                .map(|component| component.entity_id())
                .filter(|id| renovation_plan_status(snapshot, id) == *status)
                .map(str::to_string)
                .collect(),
        })
        .collect()
}

/// The IDs `used`, each once, in the order of first use.
fn first_uses<'a>(used: impl Iterator<Item = &'a str>) -> impl Iterator<Item = &'a str> {
    let mut seen = HashSet::new();
    used.filter(move |id| seen.insert(*id))
}

/// The CAD Attributes of a project the floor plan is drawn with, with the pens of one Pen
/// Set.
pub struct PlanAttributes {
    cut_fills: Vec<project_kernel::CutFill>,
    hatch_patterns: Vec<project_kernel::HatchPattern>,
    pens: Vec<project_kernel::Pen>,
    line_types: Vec<project_kernel::LineType>,
}

impl PlanAttributes {
    /// Those of `snapshot`, with the pens of the Pen Set `pen_set_id`, of the first without
    /// one.
    pub(super) fn of(snapshot: &ProjectSnapshot, pen_set_id: Option<&str>) -> Self {
        Self {
            cut_fills: derive_cut_fills(snapshot),
            hatch_patterns: derive_hatch_patterns(snapshot),
            pens: derive_pens(snapshot, pen_set_id),
            line_types: derive_line_types(snapshot),
        }
    }

    /// The floor plan of `components` with the cut plane at the height `cut_z`: their
    /// pieces in their order, and the Hatch Patterns, pens and Line Types the pieces name.
    pub(super) fn plan(&self, components: &[&dyn ComponentSource], cut_z: f64) -> StoreyPlan {
        let mut cut_polygons = Vec::new();
        let mut outlines = Vec::new();
        let mut lines = Vec::new();
        for component in components {
            let pieces = component.plan_pieces(cut_z, self);
            cut_polygons.extend(pieces.cut_polygons);
            outlines.extend(pieces.outlines);
            lines.extend(pieces.lines);
        }

        let hatch_patterns = first_uses(
            cut_polygons
                .iter()
                .map(|polygon| polygon.hatch_pattern_id.as_str()),
        )
        .filter_map(|id| {
            builtin_hatch_pattern(id).or_else(|| self.hatch_pattern(id).map(Into::into))
        })
        .collect();
        let used_pens: HashSet<u32> = cut_polygons
            .iter()
            .flat_map(|polygon| [Some(polygon.foreground_pen), polygon.background_pen])
            .flatten()
            .chain(outlines.iter().map(|outline| outline.pen))
            .chain(lines.iter().map(|line| line.pen))
            .collect();
        let mut pens: Vec<ScenePen> = self
            .pens
            .iter()
            .filter(|pen| used_pens.contains(&pen.number()))
            .map(|pen| ScenePen {
                number: pen.number(),
                color: pen.color().to_string(),
                width: pen.width(),
            })
            .collect();
        pens.sort_by_key(|pen| pen.number);
        pens.dedup_by_key(|pen| pen.number);

        let line_types = self.line_types_of(&lines);
        StoreyPlan {
            cut_polygons,
            outlines,
            hatch_patterns,
            pens,
            lines,
            line_types,
        }
    }

    /// The readable Line Type `id`, if any; `None` draws solid.
    pub fn line_type(&self, id: Option<&str>) -> Option<&project_kernel::LineType> {
        let id = id?;
        self.line_types
            .iter()
            .find(|line_type| line_type.id() == id)
    }

    /// The Line Types `lines` name, each once, in the order of first use.
    fn line_types_of(&self, lines: &[SceneLine]) -> Vec<SceneLineType> {
        first_uses(lines.iter().filter_map(|line| line.line_type.as_deref()))
            .filter_map(|id| {
                builtin_line_type(id).or_else(|| self.line_type(Some(id)).map(Into::into))
            })
            .collect()
    }

    /// The cut fill of the Building Material `material`, if it has one with a Hatch Pattern
    /// that exists.
    pub fn cut_fill(&self, material: &str) -> Option<&project_kernel::CutFill> {
        self.cut_fills
            .iter()
            .find(|fill| fill.material() == material)
            .filter(|fill| self.hatch_pattern(fill.hatch_pattern()).is_some())
    }

    pub(super) fn hatch_pattern(&self, id: &str) -> Option<&project_kernel::HatchPattern> {
        self.hatch_patterns
            .iter()
            .find(|pattern| pattern.id() == id)
    }
}
