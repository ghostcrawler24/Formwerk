//! The floor plan of a Storey: the pieces its components give at the cut plane, with the
//! tables of the Hatch Patterns, pens and Line Types they are drawn with.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

use project_kernel::{
    Appearance, ComponentKind, CutFill, DisplayStyle, HatchPattern, LineType, ModelViewSettings,
    Pen, PlanDisplay, ProjectSnapshot, derive_cut_fills, derive_hatch_patterns, derive_line_types,
    derive_pens,
};
use serde::Serialize;
use serde_json::Value;

use super::mesh_store::MeshStore;
use super::plan_cache::PlanCache;
use super::plan_geometry::PlanGeometry;
use super::source::{ComponentSource, PlanPieces};
use super::types::{
    HatchKind, HatchScale, LineTypeKind, LineTypeScale, SceneCutPolygon, SceneDash,
    SceneHatchPattern, SceneLine, SceneLineType, SceneOutline, ScenePen, ScenePlanKey,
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

/// The IDs `used`, each once, in the order of first use.
fn first_uses<'a>(used: impl Iterator<Item = &'a str>) -> impl Iterator<Item = &'a str> {
    let mut seen = HashSet::new();
    used.filter(move |id| seen.insert(*id))
}

/// The CAD Attributes of a project the floor plan is drawn with, with the pens of one Pen
/// Set, and what the view of the plan shows. It notes what it is asked, since the pieces of a
/// component depend on the answers ([`PlanAttributes::answers_to`]).
pub struct PlanAttributes {
    /// By the ID of the Building Material.
    cut_fills: HashMap<String, Arc<CutFill>>,
    /// By ID, like the Line Types.
    hatch_patterns: HashMap<String, HatchPattern>,
    /// By number.
    pens: HashMap<u32, Pen>,
    line_types: HashMap<String, Arc<LineType>>,
    /// What the Modellansichtsoptionen of the plan set (#588).
    options: ModelViewSettings,
    /// The style of the plan (#593).
    style: DisplayStyle,
    /// The IDs of the windows and doors whose hole the plan does not show (#587).
    closed_openings: BTreeSet<String>,
    answers: RefCell<Vec<Answer>>,
}

/// What the [`PlanAttributes`] answered to a question about one CAD Attribute or about what the
/// view of the plan shows. Two views of one component share its pieces only as long as they
/// answer the same.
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
    /// Whether an Assembly shows its core layers only (#588).
    CoreOnly(bool),
    /// How detailed the components of `kind` are drawn (#589).
    PlanDisplay {
        kind: ComponentKind,
        display: PlanDisplay,
    },
    /// Whether the wall is whole where the window or door `id` is (#587).
    ClosedOpening { id: String, closed: bool },
}

/// Which cut areas of a component its floor plan draws; without some of them it has another form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CutAreas {
    All,
    /// Without hatches: only a dot like that at the Antritt of a stair (#606), which is none.
    Symbols,
    /// Lines only (#593).
    None,
}

impl CutAreas {
    /// Leaves in `cut_polygons` what is drawn. The outlines stay: they are what a click hits.
    pub(super) fn keep_in(self, cut_polygons: &mut Vec<SceneCutPolygon>) {
        match self {
            Self::All => {}
            Self::Symbols => cut_polygons.retain(|polygon| polygon.hatch_pattern_id == SOLID_FILL),
            Self::None => cut_polygons.clear(),
        }
    }
}

/// What a view draws the pieces of a component with instead of what they name themselves (#666):
/// another pen or Line Type is no other form. A colour or a fill the scene names beside them.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct PieceLook<'a> {
    /// In the place of the pens of the outlines, the lines and the foreground of the hatch.
    pen: Option<u32>,
    /// The ID of the Line Type of the lines, one the project has.
    line_type: Option<&'a str>,
}

impl PieceLook<'_> {
    /// Whether it draws all pieces with what they name.
    pub(super) fn leaves_as_is(&self) -> bool {
        self.pen.is_none() && self.line_type.is_none()
    }

    /// Draws `pieces` so; of their lines the first `line_count` are no symbols, which keep their
    /// Line Type.
    pub(super) fn draw(&self, pieces: &mut PlanPieces, line_count: usize) {
        if let Some(line_type) = self.line_type {
            for line in &mut pieces.lines[..line_count] {
                line.line_type = Some(line_type.to_string());
            }
        }
        if let Some(pen) = self.pen {
            for polygon in &mut pieces.cut_polygons {
                polygon.foreground_pen = pen;
            }
            for outline in &mut pieces.outlines {
                outline.pen = pen;
            }
            for line in &mut pieces.lines {
                line.pen = pen;
            }
        }
    }
}

impl PlanAttributes {
    /// Those of `snapshot`, with the pens of `pen_set`, the fields of a Pen Set; none without one.
    pub(super) fn of(snapshot: &ProjectSnapshot, pen_set: Option<&Value>) -> Self {
        let pens = pen_set.map(derive_pens).unwrap_or_default();
        let fills = derive_cut_fills(snapshot).into_iter().map(Arc::new);
        let line_types = derive_line_types(snapshot).into_iter().map(Arc::new);
        Self {
            cut_fills: first_by(fills, |fill| fill.material().to_string()),
            hatch_patterns: first_by(derive_hatch_patterns(snapshot), |pattern| {
                pattern.id().to_string()
            }),
            pens: first_by(pens, Pen::number),
            line_types: first_by(line_types, |line_type| line_type.id().to_string()),
            options: ModelViewSettings::default(),
            style: DisplayStyle::default(),
            closed_openings: BTreeSet::new(),
            answers: RefCell::default(),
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
        let closed = self.closed_openings.contains(id);
        self.note(Answer::ClosedOpening {
            id: id.to_string(),
            closed,
        });
        closed
    }

    /// Whether an Assembly shows its core layers only (#588).
    pub fn core_only(&self) -> bool {
        self.note(Answer::CoreOnly(self.options.core_only));
        self.options.core_only
    }

    /// How detailed the components of `kind` are drawn, one of the stages its Component Module
    /// names (#589).
    pub fn plan_display(&self, kind: &ComponentKind) -> PlanDisplay {
        let display = self.options.plan_display(kind);
        self.note(Answer::PlanDisplay {
            kind: kind.clone(),
            display,
        });
        display
    }

    /// Whether `cache` has the pieces of all `components` that [`Self::plan`] draws; those it has
    /// stay in it.
    pub(super) fn has_plan_in(
        &self,
        cache: &mut PlanCache,
        components: &[&dyn ComponentSource],
        cut_z: f64,
        appearances: &BTreeMap<String, Appearance>,
    ) -> bool {
        let mut all = true;
        for component in components {
            let cut_areas = self.cut_areas(appearances.get(component.entity_id()));
            all &= cache.has(*component, cut_z, cut_areas, self);
        }
        all
    }

    /// The floor plan of `components` with the cut plane at the height `cut_z`: their
    /// pieces in their order, kept in `cache` or made now, drawn with the pen and, if the project
    /// has it, the Line Type `appearances` give their component, the Hatch Patterns, pens and
    /// Line Types the pieces name, and the Plan Key of each component. Triangles that `known`
    /// holds are not cut again (`profiler` counts those that are).
    pub(super) fn plan(
        &self,
        components: &[&dyn ComponentSource],
        cut_z: f64,
        appearances: &BTreeMap<String, Appearance>,
        cache: &mut PlanCache,
        known: &MeshStore,
        profiler: &Profiler,
    ) -> StoreyPlan {
        let mut drawn = PlanPieces::default();
        let mut plan_keys = Vec::new();
        let mut geometry = Vec::new();
        for component in components {
            let entity_id = component.entity_id();
            let appearance = appearances.get(entity_id);
            let cut_areas = self.cut_areas(appearance);
            let kept = cache.plan_of(*component, cut_z, cut_areas, self, known, profiler);
            let drawn_pieces = kept.drawn_with(entity_id, &self.piece_look(appearance));
            let pieces = drawn_pieces.pieces.as_ref();
            plan_keys.push(ScenePlanKey {
                entity_id: entity_id.to_string(),
                plan_key: drawn_pieces.plan_key(
                    &self.tables_of(pieces),
                    appearance.and_then(|look| look.color.as_deref()),
                    appearance.and_then(|look| look.fill.as_deref()),
                ),
                pieces_key: Some(drawn_pieces.pieces_key()),
                geometry_key: Some(kept.geometry_key().to_string()),
            });
            geometry.push((kept.geometry_key().to_string(), Arc::clone(kept.geometry())));
            drawn.cut_polygons.extend_from_slice(&pieces.cut_polygons);
            drawn.outlines.extend_from_slice(&pieces.outlines);
            drawn.lines.extend_from_slice(&pieces.lines);
        }

        let PlanTables {
            hatch_patterns,
            pens,
            line_types,
        } = self.tables_of(&drawn);
        StoreyPlan {
            cut_polygons: drawn.cut_polygons,
            outlines: drawn.outlines,
            hatch_patterns,
            pens,
            lines: drawn.lines,
            line_types,
            plan_keys,
            geometry,
        }
    }

    /// The cut areas the plan draws of a component whose look is `appearance`. The fill of an
    /// Override-Regel (#590) is no hatch, so its areas stay without hatches.
    fn cut_areas(&self, appearance: Option<&Appearance>) -> CutAreas {
        if self.style == DisplayStyle::Wireframe {
            CutAreas::None
        } else if self.options.hatches || appearance.is_some_and(|look| look.fill.is_some()) {
            CutAreas::All
        } else {
            CutAreas::Symbols
        }
    }

    /// What the plan draws the pieces of a component with whose look is `appearance`.
    fn piece_look<'a>(&self, appearance: Option<&'a Appearance>) -> PieceLook<'a> {
        PieceLook {
            pen: appearance.and_then(|look| look.pen),
            line_type: appearance
                .and_then(|look| look.line_type.as_deref())
                .filter(|id| self.find_line_type(id).is_some()),
        }
    }

    /// The Hatch Patterns and Line Types `pieces` name, each once, in the order of first use,
    /// and the pens they name, by number.
    fn tables_of(&self, pieces: &PlanPieces) -> PlanTables {
        let PlanPieces {
            cut_polygons,
            outlines,
            lines,
            symbols: _,
            areas: _,
        } = pieces;
        let used_pens: HashSet<u32> = cut_polygons
            .iter()
            .flat_map(|polygon| [Some(polygon.foreground_pen), polygon.background_pen])
            .flatten()
            .chain(outlines.iter().map(|outline| outline.pen))
            .chain(lines.iter().map(|line| line.pen))
            .collect();
        let mut pens: Vec<ScenePen> = used_pens
            .iter()
            .filter_map(|number| self.pens.get(number))
            .map(|pen| ScenePen {
                number: pen.number(),
                color: pen.color().to_string(),
                width: pen.width(),
            })
            .collect();
        pens.sort_by_key(|pen| pen.number);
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
            Answer::CoreOnly(core_only) => self.options.core_only == *core_only,
            Answer::PlanDisplay { kind, display } => self.options.plan_display(kind) == *display,
            Answer::ClosedOpening { id, closed } => self.closed_openings.contains(id) == *closed,
        }
    }

    fn note(&self, answer: Answer) {
        let mut answers = self.answers.borrow_mut();
        if !answers.contains(&answer) {
            answers.push(answer);
        }
    }

    fn find_cut_fill(&self, material: &str) -> Option<&Arc<CutFill>> {
        self.cut_fills.get(material)
    }

    fn find_hatch_pattern(&self, id: &str) -> Option<&HatchPattern> {
        self.hatch_patterns.get(id)
    }

    fn find_line_type(&self, id: &str) -> Option<&Arc<LineType>> {
        self.line_types.get(id)
    }
}

/// `entries` by their key; of two with the same one the first counts.
fn first_by<K: Eq + Hash, T>(
    entries: impl IntoIterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> HashMap<K, T> {
    let mut by_key = HashMap::new();
    for entry in entries {
        by_key.entry(key(&entry)).or_insert(entry);
    }
    by_key
}

/// The entries of the CAD Attributes that pieces of the floor plan name, as they are drawn.
#[derive(Serialize)]
pub(super) struct PlanTables {
    hatch_patterns: Vec<SceneHatchPattern>,
    pens: Vec<ScenePen>,
    line_types: Vec<SceneLineType>,
}
