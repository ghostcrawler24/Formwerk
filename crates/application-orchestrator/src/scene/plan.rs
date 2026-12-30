//! The floor plan of a Storey: the pieces its components give at the cut plane, with the
//! tables of the Hatch Patterns, pens and Line Types they are drawn with.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use project_kernel::{
    CutFill, HatchPattern, LineType, Pen, ProjectSnapshot, RENOVATION_PLAN_COLORS,
    derive_cut_fills, derive_hatch_patterns, derive_line_types, derive_pens,
    renovation_plan_status,
};
use serde::Serialize;

use super::mesh_store::MeshStore;
use super::plan_cache::PlanCache;
use super::plan_geometry::PlanGeometry;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    HatchKind, HatchScale, LineTypeKind, LineTypeScale, SceneCutPolygon, SceneDash,
    SceneHatchPattern, SceneLine, SceneLineType, SceneOutline, ScenePen, ScenePlanKey,
    SceneRenovationColor,
};
use crate::profile::Profiler;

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
    pub(super) plan_keys: Vec<ScenePlanKey>,
    /// The triangles of each component, by its Plan-Geometrie-Schlüssel (#662).
    pub(super) geometry: Vec<(String, Arc<PlanGeometry>)>,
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
/// Set. It notes what it is asked, since the pieces of a component depend on the answers
/// ([`PlanAttributes::answers_to`]).
pub struct PlanAttributes {
    cut_fills: Vec<Arc<CutFill>>,
    hatch_patterns: Vec<HatchPattern>,
    pens: Vec<Pen>,
    line_types: Vec<Arc<LineType>>,
    answers: RefCell<Vec<Answer>>,
}

/// What the [`PlanAttributes`] answered to a question about one CAD Attribute.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Answer {
    /// The cut fill of the Building Material `material`, whatever its Hatch Pattern.
    CutFill {
        material: String,
        fill: Option<Arc<CutFill>>,
    },
    /// Whether there is a Hatch Pattern `id`: how it looks is no part of the pieces.
    HatchPattern { id: String, exists: bool },
    /// The Line Type `id`.
    LineType {
        id: String,
        line_type: Option<Arc<LineType>>,
    },
}

impl PlanAttributes {
    /// Those of `snapshot`, with the pens of the Pen Set `pen_set_id`, of the first without
    /// one.
    pub(super) fn of(snapshot: &ProjectSnapshot, pen_set_id: Option<&str>) -> Self {
        Self {
            cut_fills: shared(derive_cut_fills(snapshot)),
            hatch_patterns: derive_hatch_patterns(snapshot),
            pens: derive_pens(snapshot, pen_set_id),
            line_types: shared(derive_line_types(snapshot)),
            answers: RefCell::default(),
        }
    }

    /// The floor plan of `components` with the cut plane at the height `cut_z`: their
    /// pieces in their order, kept in `cache` or made now, the Hatch Patterns, pens and Line
    /// Types the pieces name, and the Plan Key of each component. `renovation_colors` are the
    /// colours by the Renovation Status, if the Pen Set draws with them. Triangles that `known`
    /// holds are not cut again (`profiler` counts those that are).
    pub(super) fn plan(
        &self,
        components: &[&dyn ComponentSource],
        cut_z: f64,
        renovation_colors: Option<&[SceneRenovationColor]>,
        cache: &mut PlanCache,
        known: &MeshStore,
        profiler: &Profiler,
    ) -> StoreyPlan {
        let mut cut_polygons = Vec::new();
        let mut outlines = Vec::new();
        let mut lines = Vec::new();
        let mut plan_keys = Vec::new();
        let mut geometry = Vec::new();
        // The colour of each component by its Renovation Status, if there are any.
        let colors: HashMap<&str, &str> = renovation_colors
            .unwrap_or_default()
            .iter()
            .flat_map(|color| {
                let ids = color.entity_ids.iter();
                ids.map(|id| (id.as_str(), color.color.as_str()))
            })
            .collect();
        for component in components {
            let kept = cache.plan_of(*component, cut_z, self, known, profiler);
            let entity_id = component.entity_id();
            let color = colors.get(entity_id).copied();
            plan_keys.push(ScenePlanKey {
                entity_id: entity_id.to_string(),
                plan_key: kept.plan_key(&self.tables_of(kept.pieces()), color),
                geometry_key: Some(kept.geometry_key().to_string()),
            });
            geometry.push((kept.geometry_key().to_string(), Arc::clone(kept.geometry())));
            let PlanPieces {
                cut_polygons: polygons,
                outlines: contours,
                lines: strokes,
                areas: _,
            } = kept.pieces();
            cut_polygons.extend_from_slice(polygons);
            outlines.extend_from_slice(contours);
            lines.extend_from_slice(strokes);
        }

        let pieces = PlanPieces {
            cut_polygons,
            outlines,
            lines,
            areas: Vec::new(),
        };
        let PlanTables {
            hatch_patterns,
            pens,
            line_types,
        } = self.tables_of(&pieces);
        StoreyPlan {
            cut_polygons: pieces.cut_polygons,
            outlines: pieces.outlines,
            hatch_patterns,
            pens,
            lines: pieces.lines,
            line_types,
            plan_keys,
            geometry,
        }
    }

    /// The Hatch Patterns and Line Types `pieces` name, each once, in the order of first use,
    /// and the pens they name, by number.
    fn tables_of(&self, pieces: &PlanPieces) -> PlanTables {
        let PlanPieces {
            cut_polygons,
            outlines,
            lines,
            areas: _,
        } = pieces;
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
        PlanTables {
            hatch_patterns: first_uses(
                cut_polygons
                    .iter()
                    .map(|polygon| polygon.hatch_pattern_id.as_str()),
            )
            .filter_map(|id| {
                builtin_hatch_pattern(id).or_else(|| self.find_hatch_pattern(id).map(Into::into))
            })
            .collect(),
            pens,
            line_types: first_uses(lines.iter().filter_map(|line| line.line_type.as_deref()))
                .filter_map(|id| {
                    builtin_line_type(id).or_else(|| {
                        let line_type = self.find_line_type(id)?;
                        Some(SceneLineType::from(line_type.as_ref()))
                    })
                })
                .collect(),
        }
    }

    /// The readable Line Type `id`, if any; `None` draws solid.
    pub fn line_type(&self, id: Option<&str>) -> Option<&LineType> {
        let id = id?;
        let line_type = self.find_line_type(id);
        self.note(Answer::LineType {
            id: id.to_string(),
            line_type: line_type.cloned(),
        });
        line_type.map(Arc::as_ref)
    }

    /// The cut fill of the Building Material `material`, if it has one with a Hatch Pattern
    /// that exists.
    pub fn cut_fill(&self, material: &str) -> Option<&CutFill> {
        let fill = self.find_cut_fill(material);
        self.note(Answer::CutFill {
            material: material.to_string(),
            fill: fill.cloned(),
        });
        fill.map(Arc::as_ref)
            .filter(|fill| self.has_hatch_pattern(fill.hatch_pattern()))
    }

    /// Whether there is a readable Hatch Pattern `id`.
    pub(super) fn has_hatch_pattern(&self, id: &str) -> bool {
        let exists = self.find_hatch_pattern(id).is_some();
        self.note(Answer::HatchPattern {
            id: id.to_string(),
            exists,
        });
        exists
    }

    /// What `ask` makes, with every question it asked and its answer, each once.
    pub(super) fn answers_to<T>(&self, ask: impl FnOnce(&Self) -> T) -> (T, Vec<Answer>) {
        self.answers.take();
        let made = ask(self);
        (made, self.answers.take())
    }

    /// Whether the question of `answer` still has that answer.
    pub(super) fn still_gives(&self, answer: &Answer) -> bool {
        match answer {
            Answer::CutFill { material, fill } => self.find_cut_fill(material) == fill.as_ref(),
            Answer::HatchPattern { id, exists } => self.find_hatch_pattern(id).is_some() == *exists,
            Answer::LineType { id, line_type } => self.find_line_type(id) == line_type.as_ref(),
        }
    }

    fn note(&self, answer: Answer) {
        let mut answers = self.answers.borrow_mut();
        if !answers.contains(&answer) {
            answers.push(answer);
        }
    }

    fn find_cut_fill(&self, material: &str) -> Option<&Arc<CutFill>> {
        self.cut_fills
            .iter()
            .find(|fill| fill.material() == material)
    }

    fn find_hatch_pattern(&self, id: &str) -> Option<&HatchPattern> {
        self.hatch_patterns
            .iter()
            .find(|pattern| pattern.id() == id)
    }

    fn find_line_type(&self, id: &str) -> Option<&Arc<LineType>> {
        self.line_types
            .iter()
            .find(|line_type| line_type.id() == id)
    }
}

fn shared<T>(entries: Vec<T>) -> Vec<Arc<T>> {
    entries.into_iter().map(Arc::new).collect()
}

/// The entries of the CAD Attributes that pieces of the floor plan name, as they are drawn.
#[derive(Serialize)]
pub(super) struct PlanTables {
    hatch_patterns: Vec<SceneHatchPattern>,
    pens: Vec<ScenePen>,
    line_types: Vec<SceneLineType>,
}
