//! What another Darstellung changes in the scenes (#666, ADR 0024): the answer to another Pen
//! Set, Umbau-Filter or other setting of a view. Per floor plan it has the tables, the colours and
//! the keys of what is shown. The data of a component goes along only if the UI does not have it:
//! since the last whole state every component that ever went out is known on both sides, so
//! switching a filter there and back sends none.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::mesh_cache::ProjectScenes;
use super::types::{
    AllStoreysScene, SceneAppearance, SceneCutPolygon, SceneHatchPattern, SceneLine, SceneLineType,
    SceneMesh, SceneOpening, SceneOutline, ScenePart, ScenePen, ScenePlanKey, SceneSlab,
    SceneStair, SceneSurface, SceneWall, StoreyScene,
};

/// Which floor plan of a `ProjectState` a scene is.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", tag = "kind", content = "id")]
pub enum ScenePlace {
    /// That of the Storey with this ID, in `scenes`.
    Storey(String),
    /// What shows through the floor plan of the Storey with this ID, in `scenesBelow`.
    BelowStorey(String),
    /// That of the open Saved View with this ID, in `viewScenes`.
    View(String),
    /// What shows through that one, its `sceneBelow`.
    BelowView(String),
}

/// A floor plan as it is drawn now: a `StoreyScene` whose components are named by keys. Its lists
/// are those of the components shown, in their order.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct SceneDisplay {
    pub place: ScenePlace,
    /// ID of the Storey drawn, as [`StoreyScene::storey_id`].
    pub storey_id: String,
    /// The components the floor plan draws, in their order: `piecesKey` names their cut polygons,
    /// outlines and lines.
    pub plan_keys: Vec<ScenePlanKey>,
    /// The IDs of all components shown, in their order, if some of them have no floor plan because
    /// the engine rejects them; left out, those of `planKeys` are all.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub shown: Option<Vec<String>>,
    /// As [`StoreyScene::parts`].
    pub parts: Vec<ScenePart>,
    pub surfaces: Vec<SceneSurface>,
    pub hatch_patterns: Vec<SceneHatchPattern>,
    pub pens: Vec<ScenePen>,
    pub line_types: Vec<SceneLineType>,
    pub pen_set_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub appearances: Option<Vec<SceneAppearance>>,
    /// The data of components shown that the UI does not have, or has otherwise.
    pub records: Vec<ComponentRecord>,
    /// The pieces `planKeys` names that the UI does not have.
    pub pieces: Vec<ComponentPieces>,
}

/// What a scene says of one component beside its floor plan.
#[derive(Debug, Clone, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ComponentRecord {
    /// ID of the component's 3D Object.
    pub entity_id: String,
    /// Its meshes, one per layer in their order; none if the engine rejects it.
    pub meshes: Vec<SceneMesh>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub wall: Option<SceneWall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub slab: Option<SceneSlab>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub opening: Option<SceneOpening>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub stair: Option<SceneStair>,
}

/// The pieces of the floor plan of one component, as a `StoreyScene` has them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ComponentPieces {
    /// See [`ScenePlanKey::pieces_key`].
    pub pieces_key: String,
    pub cut_polygons: Vec<SceneCutPolygon>,
    pub outlines: Vec<SceneOutline>,
    pub lines: Vec<SceneLine>,
}

/// The 3D scene of all Storeys as it is shown now: an `AllStoreysScene` whose components are named
/// by ID.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct ModelDisplay {
    /// The IDs of the components with meshes, in their order.
    pub shown: Vec<String>,
    /// As [`AllStoreysScene::parts`].
    pub parts: Vec<ScenePart>,
    pub surfaces: Vec<SceneSurface>,
    /// The IDs of `planHiddenSlabs`.
    pub plan_hidden_slabs: Vec<String>,
    /// The IDs of `planHiddenOpenings`.
    pub plan_hidden_openings: Vec<String>,
    /// The data of these components that the UI does not have, or has otherwise.
    pub records: Vec<ComponentRecord>,
}

/// The floor plans and the 3D scene that are drawn otherwise than before.
#[derive(Default)]
pub(crate) struct ChangedScenes {
    pub(crate) scenes: Vec<SceneDisplay>,
    /// The floor plans that are no longer there.
    pub(crate) gone: Vec<ScenePlace>,
    /// `None` if 3D is as before.
    pub(crate) model: Option<ModelDisplay>,
}

/// What the UI knows of the components since the last whole state: of each the data that went out
/// last, and all pieces. The UI keeps the same from the same answers (`DisplayChange.ts`).
pub(crate) struct KnownComponents {
    /// The revision of that state.
    since: u32,
    records: HashMap<String, ComponentRecord>,
    pieces: HashSet<String>,
}

impl KnownComponents {
    /// Those of a whole state with `scenes`, in the order the UI goes through them.
    pub(crate) fn of(scenes: &ProjectScenes) -> Self {
        let mut known = Self {
            since: scenes.revision,
            records: HashMap::new(),
            pieces: HashSet::new(),
        };
        for (_, scene) in placed(scenes) {
            known.new_records(records_of(scene));
            known.pieces.extend(
                plan_keys_of(scene)
                    .iter()
                    .filter_map(|key| key.pieces_key.clone()),
            );
        }
        known.new_records_of_model(&scenes.all_storeys);
        known
    }

    /// The `sceneRevision` of the whole state it began with.
    pub(crate) fn since(&self) -> u32 {
        self.since
    }

    /// What of the scenes `after` is drawn otherwise than in `before`, which the UI has. All it
    /// names is known from now on.
    pub(crate) fn change(
        &mut self,
        before: &ProjectScenes,
        after: &ProjectScenes,
    ) -> ChangedScenes {
        if std::ptr::eq(before, after) {
            return ChangedScenes::default();
        }
        let mut was: HashMap<ScenePlace, &StoreyScene> = placed(before).collect();
        let scenes = placed(after)
            .filter_map(|(place, scene)| {
                let as_before = was
                    .remove(&place)
                    .is_some_and(|before| drawn_the_same(before, scene));
                (!as_before).then(|| self.scene(place, scene))
            })
            .collect();
        let mut gone: Vec<ScenePlace> = was.into_keys().collect();
        gone.sort_by(|a, b| a.id().cmp(b.id()));
        let model =
            (before.all_storeys != after.all_storeys).then(|| self.model(&after.all_storeys));
        ChangedScenes {
            scenes,
            gone,
            model,
        }
    }

    fn scene(&mut self, place: ScenePlace, scene: &StoreyScene) -> SceneDisplay {
        // No field is forgotten here: one the UI does not get would stay as it was.
        let StoreyScene {
            storey_id,
            parts,
            meshes: _,
            walls: _,
            surfaces,
            cut_polygons: _,
            outlines: _,
            hatch_patterns,
            pens,
            lines: _,
            line_types,
            pen_set_id,
            slabs: _,
            appearances,
            openings: _,
            stairs: _,
            plan_keys: _,
        } = scene;
        SceneDisplay {
            place,
            storey_id: storey_id.clone(),
            plan_keys: plan_keys_of(scene).to_vec(),
            shown: shown_in(scene),
            parts: parts.clone(),
            surfaces: surfaces.clone(),
            hatch_patterns: hatch_patterns.clone(),
            pens: pens.clone(),
            line_types: line_types.clone(),
            pen_set_id: pen_set_id.clone(),
            appearances: appearances.clone(),
            records: self.new_records(records_of(scene)),
            pieces: self.new_pieces(scene),
        }
    }

    fn model(&mut self, model: &AllStoreysScene) -> ModelDisplay {
        let mut shown: Vec<String> = Vec::new();
        for mesh in &model.meshes {
            if shown.last() != Some(&mesh.entity_id) {
                shown.push(mesh.entity_id.clone());
            }
        }
        ModelDisplay {
            shown,
            parts: model.parts.clone(),
            surfaces: model.surfaces.clone(),
            plan_hidden_slabs: ids(&model.plan_hidden_slabs, |slab| &slab.entity_id),
            plan_hidden_openings: ids(&model.plan_hidden_openings, |opening| &opening.entity_id),
            records: self.new_records_of_model(model),
        }
    }

    /// Those of `records` that are not known like this, which they are from now on.
    fn new_records(&mut self, records: Vec<ComponentRecord>) -> Vec<ComponentRecord> {
        records
            .into_iter()
            .filter(|record| {
                let known = self.records.get(&record.entity_id) == Some(record);
                if !known {
                    self.records
                        .insert(record.entity_id.clone(), record.clone());
                }
                !known
            })
            .collect()
    }

    /// The data 3D has of its components, each with what is known of it beside: 3D itself says
    /// only of a slab or an opening that no floor plan shows more than the meshes.
    fn new_records_of_model(&mut self, model: &AllStoreysScene) -> Vec<ComponentRecord> {
        let mut records = Records::default();
        for mesh in &model.meshes {
            records.of(&mesh.entity_id).meshes.push(mesh.clone());
        }
        for slab in &model.plan_hidden_slabs {
            records.of(&slab.entity_id).slab = Some(slab.clone());
        }
        for opening in &model.plan_hidden_openings {
            records.of(&opening.entity_id).opening = Some(opening.clone());
        }
        let mut records = records.in_order;
        for record in &mut records {
            if let Some(known) = self.records.get(&record.entity_id) {
                record.wall = known.wall.clone();
                record.stair = known.stair.clone();
                record.slab = record.slab.take().or_else(|| known.slab.clone());
                record.opening = record.opening.take().or_else(|| known.opening.clone());
            }
        }
        self.new_records(records)
    }

    /// The pieces of `scene` that are not known, which they are from now on.
    fn new_pieces(&mut self, scene: &StoreyScene) -> Vec<ComponentPieces> {
        let mut new: Vec<ComponentPieces> = Vec::new();
        let mut index_of: HashMap<&str, usize> = HashMap::new();
        for key in plan_keys_of(scene) {
            if let Some(pieces_key) = &key.pieces_key
                && self.pieces.insert(pieces_key.clone())
            {
                index_of.insert(&key.entity_id, new.len());
                new.push(ComponentPieces {
                    pieces_key: pieces_key.clone(),
                    cut_polygons: Vec::new(),
                    outlines: Vec::new(),
                    lines: Vec::new(),
                });
            }
        }
        if new.is_empty() {
            return new;
        }
        for polygon in &scene.cut_polygons {
            if let Some(&index) = index_of.get(polygon.entity_id.as_str()) {
                new[index].cut_polygons.push(polygon.clone());
            }
        }
        for outline in &scene.outlines {
            if let Some(&index) = index_of.get(outline.entity_id.as_str()) {
                new[index].outlines.push(outline.clone());
            }
        }
        for line in &scene.lines {
            if let Some(&index) = index_of.get(line.entity_id.as_str()) {
                new[index].lines.push(line.clone());
            }
        }
        new
    }
}

impl ScenePlace {
    fn id(&self) -> &str {
        match self {
            Self::Storey(id) | Self::BelowStorey(id) | Self::View(id) | Self::BelowView(id) => id,
        }
    }
}

impl ProjectScenes {
    /// The floor plan `place`; `None` if it has no scene of its own.
    pub(crate) fn at(&self, place: &ScenePlace) -> Option<&StoreyScene> {
        placed(self)
            .find(|(other, _)| other == place)
            .map(|(_, scene)| scene)
    }
}

/// The records of components while they are put together, in the order they are first named.
#[derive(Default)]
struct Records {
    in_order: Vec<ComponentRecord>,
    index_of: HashMap<String, usize>,
}

impl Records {
    fn of(&mut self, entity_id: &str) -> &mut ComponentRecord {
        let index = match self.index_of.get(entity_id) {
            Some(&index) => index,
            None => {
                self.in_order.push(ComponentRecord {
                    entity_id: entity_id.to_string(),
                    ..ComponentRecord::default()
                });
                let index = self.in_order.len() - 1;
                self.index_of.insert(entity_id.to_string(), index);
                index
            }
        };
        &mut self.in_order[index]
    }
}

/// Every floor plan of `scenes` with its place, in the order the UI goes through them too.
fn placed(scenes: &ProjectScenes) -> impl Iterator<Item = (ScenePlace, &StoreyScene)> {
    let storeys = scenes
        .per_storey
        .iter()
        .map(|scene| (ScenePlace::Storey(scene.storey_id.clone()), scene));
    let views = scenes.per_view.iter().flat_map(|view| {
        let below = view
            .scene_below
            .iter()
            .map(move |scene| (ScenePlace::BelowView(view.view_id.clone()), scene));
        std::iter::once((ScenePlace::View(view.view_id.clone()), &view.scene)).chain(below)
    });
    let below = scenes.below.iter().map(|below| {
        let place = ScenePlace::BelowStorey(below.storey_id.clone());
        (place, &below.scene)
    });
    storeys.chain(views).chain(below)
}

fn plan_keys_of(scene: &StoreyScene) -> &[ScenePlanKey] {
    scene.plan_keys.as_deref().unwrap_or_default()
}

/// Whether `before` and `after`, the same floor plan before and after a change of its
/// Darstellung, are the same; the pieces are if their keys are.
fn drawn_the_same(before: &StoreyScene, after: &StoreyScene) -> bool {
    let StoreyScene {
        storey_id,
        parts,
        meshes,
        walls,
        surfaces,
        cut_polygons: _,
        outlines: _,
        hatch_patterns,
        pens,
        lines: _,
        line_types,
        pen_set_id,
        slabs,
        appearances,
        openings,
        stairs,
        plan_keys,
    } = before;
    *plan_keys == after.plan_keys
        && *pen_set_id == after.pen_set_id
        && *appearances == after.appearances
        && *pens == after.pens
        && *hatch_patterns == after.hatch_patterns
        && *line_types == after.line_types
        && *storey_id == after.storey_id
        && *parts == after.parts
        && *walls == after.walls
        && *slabs == after.slabs
        && *openings == after.openings
        && *stairs == after.stairs
        && *surfaces == after.surfaces
        && *meshes == after.meshes
}

/// The data `scene` has of each of its components beside the floor plan.
fn records_of(scene: &StoreyScene) -> Vec<ComponentRecord> {
    let mut records = Records::default();
    for mesh in &scene.meshes {
        records.of(&mesh.entity_id).meshes.push(mesh.clone());
    }
    for wall in &scene.walls {
        records.of(&wall.entity_id).wall = Some(wall.clone());
    }
    for slab in scene.slabs.iter().flatten() {
        records.of(&slab.entity_id).slab = Some(slab.clone());
    }
    for opening in scene.openings.iter().flatten() {
        records.of(&opening.entity_id).opening = Some(opening.clone());
    }
    for stair in scene.stairs.iter().flatten() {
        records.of(&stair.entity_id).stair = Some(stair.clone());
    }
    records.in_order
}

/// The IDs of the components of `scene` in an order all its lists have, if some of them have no
/// floor plan or it is pending; `None` if those of its Plan Keys are all. One without stands
/// behind the one before it in the list that names it: the lists of two kinds have no order
/// between them.
fn shown_in(scene: &StoreyScene) -> Option<Vec<String>> {
    let mut shown: Vec<String> = ids(plan_keys_of(scene), |key| &key.entity_id);
    let planned = shown.len();
    let mut seen: HashSet<String> = shown.iter().cloned().collect();
    let slabs = scene.slabs.as_deref().unwrap_or_default();
    let openings = scene.openings.as_deref().unwrap_or_default();
    let stairs = scene.stairs.as_deref().unwrap_or_default();
    for list in [
        ids(&scene.walls, |wall| &wall.entity_id),
        ids(slabs, |slab| &slab.entity_id),
        ids(openings, |opening| &opening.entity_id),
        ids(stairs, |stair| &stair.entity_id),
    ] {
        let mut before: Option<String> = None;
        for id in list {
            if seen.insert(id.clone()) {
                let index = before
                    .and_then(|before| shown.iter().position(|shown| *shown == before))
                    .map_or(0, |index| index + 1);
                shown.insert(index, id.clone());
            }
            before = Some(id);
        }
    }
    (shown.len() > planned).then_some(shown)
}

fn ids<T>(items: &[T], id: impl Fn(&T) -> &String) -> Vec<String> {
    items.iter().map(|item| id(item).clone()).collect()
}
