//! The floor plan of a Storey: the pieces its components give at the cut plane, with the
//! tables of the Hatch Patterns, pens and Line Types they are drawn with.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use project_kernel::{
    Appearance, ComponentKind, DisplayStyle, ModelViewSettings, PlanDisplay, ProjectSnapshot,
    derive_cut_fills, derive_hatch_patterns, derive_line_types, derive_pens,
};
use serde_json::Value;

use super::source::ComponentSource;
use super::types::{
    SceneCutPolygon, SceneHatchPattern, SceneLine, SceneLineType, SceneOutline, ScenePen,
};

/// The floor plan of a Storey's components with the tables it is drawn with.
pub(super) struct StoreyPlan {
    pub(super) cut_polygons: Vec<SceneCutPolygon>,
    pub(super) outlines: Vec<SceneOutline>,
    pub(super) hatch_patterns: Vec<SceneHatchPattern>,
    pub(super) pens: Vec<ScenePen>,
    pub(super) lines: Vec<SceneLine>,
    pub(super) line_types: Vec<SceneLineType>,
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
    /// What the Modellansichtsoptionen of the plan set (#588).
    options: ModelViewSettings,
    /// The style of the plan (#593).
    style: DisplayStyle,
    /// The IDs of the windows and doors whose hole the plan does not show (#587).
    closed_openings: BTreeSet<String>,
}

impl PlanAttributes {
    /// Those of `snapshot`, with the pens of `pen_set`, the fields of a Pen Set; none without one.
    pub(super) fn of(snapshot: &ProjectSnapshot, pen_set: Option<&Value>) -> Self {
        Self {
            cut_fills: derive_cut_fills(snapshot),
            hatch_patterns: derive_hatch_patterns(snapshot),
            pens: pen_set.map(derive_pens).unwrap_or_default(),
            line_types: derive_line_types(snapshot),
            options: ModelViewSettings::default(),
            style: DisplayStyle::default(),
            closed_openings: BTreeSet::new(),
        }
    }

    /// The attributes drawing with `options`.
    pub(super) fn with_options(self, options: ModelViewSettings) -> Self {
        Self { options, ..self }
    }

    /// The attributes drawing in `style`.
    pub(super) fn with_style(self, style: DisplayStyle) -> Self {
        Self { style, ..self }
    }

    /// The attributes drawing the walls whole where the windows and doors `closed_openings` are.
    pub(super) fn with_closed_openings(self, closed_openings: BTreeSet<String>) -> Self {
        Self {
            closed_openings,
            ..self
        }
    }

    /// Whether the plan shows the wall whole where the window or door `id` is, because its
    /// Umbau-Filter hides it (#587).
    pub fn closes_opening(&self, id: &str) -> bool {
        self.closed_openings.contains(id)
    }

    /// Whether an Assembly shows its core layers only (#588).
    pub fn core_only(&self) -> bool {
        self.options.core_only
    }

    /// How detailed the components of `kind` are drawn, one of the stages its Component Module
    /// names (#589).
    pub fn plan_display(&self, kind: &ComponentKind) -> PlanDisplay {
        self.options.plan_display(kind)
    }

    /// The floor plan of `components` with the cut plane at the height `cut_z`: their
    /// pieces in their order, drawn with the pen and Line Type `appearances` give their
    /// component, and the Hatch Patterns, pens and Line Types the pieces name.
    pub(super) fn plan(
        &self,
        components: &[&dyn ComponentSource],
        cut_z: f64,
        appearances: &BTreeMap<String, Appearance>,
    ) -> StoreyPlan {
        let mut cut_polygons = Vec::new();
        let mut outlines = Vec::new();
        let mut lines = Vec::new();
        for component in components {
            let pieces = component.plan_pieces(cut_z, self);
            cut_polygons.extend(pieces.cut_polygons);
            outlines.extend(pieces.outlines);
            lines.extend(pieces.lines);
        }
        // The outlines stay: they are what a click hits. So does the fill of an Override-Regel
        // (#590), which is no hatch.
        if !self.options.hatches {
            cut_polygons.retain(|polygon: &SceneCutPolygon| {
                appearances
                    .get(&polygon.entity_id)
                    .is_some_and(|appearance| appearance.fill.is_some())
            });
        }
        // Lines only (#593), so without the fill of a rule too.
        if self.style == DisplayStyle::Wireframe {
            cut_polygons.clear();
        }
        self.draw_with(appearances, &mut cut_polygons, &mut outlines, &mut lines);

        let hatch_patterns = first_uses(
            cut_polygons
                .iter()
                .map(|polygon| polygon.hatch_pattern_id.as_str()),
        )
        .filter_map(|id| self.hatch_pattern(id))
        .map(SceneHatchPattern::from)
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

    /// Gives the pieces the pen and the Line Type of their component's look: the pen to the
    /// outlines, the lines and the foreground of the hatch, the Line Type, if the project has
    /// it, to the lines.
    fn draw_with(
        &self,
        appearances: &BTreeMap<String, Appearance>,
        cut_polygons: &mut [SceneCutPolygon],
        outlines: &mut [SceneOutline],
        lines: &mut [SceneLine],
    ) {
        let pen = |id: &str| appearances.get(id).and_then(|appearance| appearance.pen);
        for polygon in cut_polygons {
            if let Some(pen) = pen(&polygon.entity_id) {
                polygon.foreground_pen = pen;
            }
        }
        for outline in outlines {
            if let Some(pen) = pen(&outline.entity_id) {
                outline.pen = pen;
            }
        }
        for line in lines {
            let Some(appearance) = appearances.get(&line.entity_id) else {
                continue;
            };
            if let Some(pen) = appearance.pen {
                line.pen = pen;
            }
            if let Some(line_type) = self.line_type(appearance.line_type.as_deref()) {
                line.line_type = Some(line_type.id().to_string());
            }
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
            .filter_map(|id| self.line_type(Some(id)))
            .map(SceneLineType::from)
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
