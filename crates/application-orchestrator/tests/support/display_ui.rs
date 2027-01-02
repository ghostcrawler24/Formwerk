//! [`Ui`] is a UI that knows nothing but the answers of the orchestrator: every `DisplayChange`
//! put into the last whole state gives the state the orchestrator has (#666, #667).

use std::collections::{BTreeMap, HashMap};

use application_orchestrator::{
    ComponentPieces, ComponentRecord, DisplayChange, ProjectState, SceneBelow, SceneDisplay,
    ScenePlace, StoreyScene,
};

/// What the UI has: the state, and of each component drawn since the last whole one the data it
/// got last, and all pieces.
pub struct Ui {
    pub state: ProjectState,
    /// The revision of that whole state.
    since: u32,
    records: HashMap<String, ComponentRecord>,
    pieces: HashMap<String, ComponentPieces>,
}

impl Ui {
    pub fn of(state: ProjectState) -> Self {
        let mut ui = Self {
            since: state.scene_revision,
            state,
            records: HashMap::new(),
            pieces: HashMap::new(),
        };
        ui.know_state();
        ui
    }

    /// Knows exactly the components of the state, its floor plans first and in their order, then
    /// 3D.
    fn know_state(&mut self) {
        self.records.clear();
        self.pieces.clear();
        let state = self.state.clone();
        let views = state
            .view_scenes
            .iter()
            .flat_map(|view| std::iter::once(&view.scene).chain(&view.scene_below));
        let below = state.scenes_below.iter().map(|below| &below.scene);
        for scene in state.scenes.iter().chain(views).chain(below) {
            let mut records: BTreeMap<&str, ComponentRecord> = BTreeMap::new();
            for mesh in &scene.meshes {
                let record = records.entry(&mesh.entity_id).or_default();
                record.meshes.push(mesh.clone());
            }
            for wall in &scene.walls {
                records.entry(&wall.entity_id).or_default().wall = Some(wall.clone());
            }
            for slab in scene.slabs.iter().flatten() {
                records.entry(&slab.entity_id).or_default().slab = Some(slab.clone());
            }
            for opening in scene.openings.iter().flatten() {
                records.entry(&opening.entity_id).or_default().opening = Some(opening.clone());
            }
            for stair in scene.stairs.iter().flatten() {
                records.entry(&stair.entity_id).or_default().stair = Some(stair.clone());
            }
            for (id, record) in records {
                self.records.insert(id.to_string(), record);
            }
            for key in scene.plan_keys.iter().flatten() {
                let id = &key.entity_id;
                let pieces_key = key.pieces_key.clone().expect("the core sends the key");
                let pieces = ComponentPieces {
                    pieces_key: pieces_key.clone(),
                    cut_polygons: scene
                        .cut_polygons
                        .iter()
                        .filter(|polygon| polygon.entity_id == *id)
                        .cloned()
                        .collect(),
                    outlines: scene
                        .outlines
                        .iter()
                        .filter(|outline| outline.entity_id == *id)
                        .cloned()
                        .collect(),
                    lines: scene
                        .lines
                        .iter()
                        .filter(|line| line.entity_id == *id)
                        .cloned()
                        .collect(),
                };
                self.pieces.insert(pieces_key, pieces);
            }
        }
        let mut in_model: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for mesh in &state.all_storeys_scene.meshes {
            in_model
                .entry(&mesh.entity_id)
                .or_default()
                .push(mesh.clone());
        }
        for (id, meshes) in in_model {
            self.records.entry(id.to_string()).or_default().meshes = meshes;
        }
        for slab in &state.all_storeys_scene.plan_hidden_slabs {
            let record = self.records.entry(slab.entity_id.clone()).or_default();
            record.slab = Some(slab.clone());
        }
        for opening in &state.all_storeys_scene.plan_hidden_openings {
            let record = self.records.entry(opening.entity_id.clone()).or_default();
            record.opening = Some(opening.clone());
        }
    }

    pub fn take(&mut self, change: &DisplayChange) {
        assert_eq!(change.based_on, self.state.scene_revision);
        if change.known_since == self.state.scene_revision {
            self.know_state();
            self.since = change.known_since;
        }
        assert_eq!(change.known_since, self.since);
        for display in &change.scenes {
            let scene = self.scene(display);
            match &display.place {
                ScenePlace::Storey(id) => {
                    let mut scenes = self.state.scenes.iter_mut();
                    *scenes.find(|scene| scene.storey_id == *id).unwrap() = scene;
                }
                ScenePlace::View(id) => {
                    let mut views = self.state.view_scenes.iter_mut();
                    views.find(|view| view.view_id == *id).unwrap().scene = scene;
                }
                ScenePlace::BelowView(id) => {
                    let mut views = self.state.view_scenes.iter_mut();
                    views.find(|view| view.view_id == *id).unwrap().scene_below = Some(scene);
                }
                ScenePlace::BelowStorey(id) => {
                    let below = &mut self.state.scenes_below;
                    below.retain(|below| below.storey_id != *id);
                    below.push(SceneBelow {
                        storey_id: id.clone(),
                        scene,
                    });
                }
            }
        }
        for place in &change.gone {
            match place {
                ScenePlace::BelowStorey(id) => {
                    let below = &mut self.state.scenes_below;
                    below.retain(|below| below.storey_id != *id);
                }
                ScenePlace::BelowView(id) => {
                    let mut views = self.state.view_scenes.iter_mut();
                    views.find(|view| view.view_id == *id).unwrap().scene_below = None;
                }
                other => panic!("a setting closes no view: {other:?}"),
            }
        }
        let storeys: Vec<&str> = change
            .storeys
            .iter()
            .map(|entry| entry.id.as_str())
            .collect();
        self.state
            .scenes_below
            .sort_by_key(|below| storeys.iter().position(|id| *id == below.storey_id));
        if let Some(model) = &change.model {
            self.learn(&model.records);
            let record = |id: &String| &self.records[id];
            let scene = &mut self.state.all_storeys_scene;
            scene.parts = model.parts.clone();
            scene.surfaces = model.surfaces.clone();
            scene.meshes = model
                .shown
                .iter()
                .flat_map(|id| record(id).meshes.clone())
                .collect();
            scene.plan_hidden_slabs = model
                .plan_hidden_slabs
                .iter()
                .map(|id| record(id).slab.clone().unwrap())
                .collect();
            scene.plan_hidden_openings = model
                .plan_hidden_openings
                .iter()
                .map(|id| record(id).opening.clone().unwrap())
                .collect();
        }
        self.state.scene_revision = change.scene_revision;
        self.state.pending = change.pending.clone();
        self.state.geometry_hints = change.geometry_hints.clone();
        self.state.storeys = change.storeys.clone();
        self.state.views = change.views.clone();
        self.state.saved_views = change.saved_views.clone();
        self.state.renovation_filter = change.renovation_filter.clone();
    }

    fn learn(&mut self, records: &[ComponentRecord]) {
        for record in records {
            self.records
                .insert(record.entity_id.clone(), record.clone());
        }
    }

    fn scene(&mut self, display: &SceneDisplay) -> StoreyScene {
        self.learn(&display.records);
        for pieces in &display.pieces {
            self.pieces
                .insert(pieces.pieces_key.clone(), pieces.clone());
        }
        let planned = || {
            let keys = display.plan_keys.iter();
            keys.map(|key| key.entity_id.clone()).collect()
        };
        let records: Vec<&ComponentRecord> = display
            .shown
            .clone()
            .unwrap_or_else(planned)
            .iter()
            .map(|id| &self.records[id])
            .collect();
        let pieces: Vec<&ComponentPieces> = display
            .plan_keys
            .iter()
            .map(|key| &self.pieces[key.pieces_key.as_ref().unwrap()])
            .collect();
        let records = || records.iter().copied();
        let pieces = || pieces.iter().copied();
        StoreyScene {
            storey_id: display.storey_id.clone(),
            parts: display.parts.clone(),
            meshes: records().flat_map(|record| record.meshes.clone()).collect(),
            walls: records().filter_map(|record| record.wall.clone()).collect(),
            surfaces: display.surfaces.clone(),
            cut_polygons: pieces()
                .flat_map(|pieces| pieces.cut_polygons.clone())
                .collect(),
            outlines: pieces()
                .flat_map(|pieces| pieces.outlines.clone())
                .collect(),
            hatch_patterns: display.hatch_patterns.clone(),
            pens: display.pens.clone(),
            lines: pieces().flat_map(|pieces| pieces.lines.clone()).collect(),
            line_types: display.line_types.clone(),
            pen_set_id: display.pen_set_id.clone(),
            slabs: Some(records().filter_map(|record| record.slab.clone()).collect()),
            appearances: display.appearances.clone(),
            openings: Some(
                records()
                    .filter_map(|record| record.opening.clone())
                    .collect(),
            ),
            stairs: Some(
                records()
                    .filter_map(|record| record.stair.clone())
                    .collect(),
            ),
            plan_keys: Some(display.plan_keys.clone()),
        }
    }
}
