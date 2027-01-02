//! Plan Key and the floor plan kept in memory (#624) at Seam B (ADR 0001): every scene names the
//! floor plan of each of its components by a key, the same for the same pieces and the way they
//! are drawn, and the pieces kept from the states before give the scenes that made anew give.
//! Like `merge.rs`, this test program hides the machine's Git configuration and sets the author
//! in each repository.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{
    CadAttributeEdit, CadAttributeKind, CompareBase, ComponentMesh, ComponentSource, GeometryHint,
    LineKind, NewSavedView, NewSlab, NewWall, NewWindow, OpeningAnchor, Orchestrator, OutlinePoint,
    ParameterSetting, ParameterValue, PlanAttributes, PlanPieces, ProjectState, SavedViewSetting,
    SceneLine, StoreyEntry, StoreyScene, WalkingLineEdit, WalkingLineOperation, WallConnections,
    WallEnd, WallEndRef, WallSide,
};
use geometry::GeometryEngine;
use project_kernel::ProjectSnapshot;
use serde::Serialize;
use serde_json::{Value, json};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, WholeState, assert_accepted,
    hide_machine_git_configuration, orchestrator_with, set_test_author, wall_from,
};

/// The supplied Umbau-Filter „Neu und Bestand“.
const NEW_AND_EXISTING: &str = "renovation-filter-002";

/// The Plan Keys of `scene` by the component. None has two.
fn keys_of(scene: &StoreyScene) -> BTreeMap<String, String> {
    let list = scene.plan_keys.as_ref().expect("the core sends the keys");
    let keys: BTreeMap<String, String> = list
        .iter()
        .map(|key| (key.entity_id.clone(), key.plan_key.clone()))
        .collect();
    assert_eq!(keys.len(), list.len(), "a component has one key");
    keys
}

/// Those of the first Storey of `state`.
fn keys(state: &ProjectState) -> BTreeMap<String, String> {
    keys_of(&state.scenes[0])
}

/// The IDs with another value in `after` than in `before`, or in only one of them.
fn changed(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> BTreeSet<String> {
    before
        .keys()
        .chain(after.keys())
        .filter(|id| before.get(*id) != after.get(*id))
        .cloned()
        .collect()
}

fn ids(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| id.to_string()).collect()
}

/// Everything `scene` says about the floor plan of each component: its pieces, the entries of
/// the tables they name and its appearance, as the UI gets them.
fn parts_of(scene: &StoreyScene) -> BTreeMap<String, String> {
    fn of<T: Serialize>(items: &[T], keep: impl Fn(&Value) -> bool) -> Vec<Value> {
        items
            .iter()
            .map(|item| serde_json::to_value(item).unwrap())
            .filter(|item| keep(item))
            .collect()
    }
    keys_of(scene)
        .into_keys()
        .map(|id| {
            let own = |item: &Value| item["entityId"] == id.as_str();
            let cut_polygons = of(&scene.cut_polygons, own);
            let outlines = of(&scene.outlines, own);
            let lines = of(&scene.lines, own);
            let named = |fields: &[&str]| -> BTreeSet<String> {
                cut_polygons
                    .iter()
                    .chain(&outlines)
                    .chain(&lines)
                    .flat_map(|piece| fields.iter().map(|field| piece[*field].to_string()))
                    .collect()
            };
            let pens = named(&["foregroundPen", "backgroundPen", "pen"]);
            let hatch_patterns = named(&["hatchPatternId"]);
            let line_types = named(&["lineType"]);
            let appearances = scene.appearances.as_deref().unwrap_or_default();
            let parts = json!([
                of(&scene.pens, |pen| pens.contains(&pen["number"].to_string())),
                of(&scene.hatch_patterns, |pattern| hatch_patterns
                    .contains(&pattern["id"].to_string())),
                of(&scene.line_types, |line_type| line_types
                    .contains(&line_type["id"].to_string())),
                of(appearances, own),
                cut_polygons,
                outlines,
                lines,
            ]);
            (id, parts.to_string())
        })
        .collect()
}

/// What each Plan Key met so far stands for.
#[derive(Default)]
struct Seen(HashMap<String, (String, String)>);

impl Seen {
    /// Every key of `scene` stands for the parts it stood for before, and these parts have no
    /// other key; every piece belongs to a component with a key.
    #[track_caller]
    fn check(&mut self, scene: &StoreyScene, at: &str) {
        let keys = keys_of(scene);
        for piece in (scene.cut_polygons.iter().map(|polygon| &polygon.entity_id))
            .chain(scene.outlines.iter().map(|outline| &outline.entity_id))
            .chain(scene.lines.iter().map(|line| &line.entity_id))
        {
            assert!(keys.contains_key(piece), "{at}: {piece} has a key");
        }
        for (id, parts) in parts_of(scene) {
            let key = &keys[&id];
            assert!(
                key.len() == 32
                    && key
                        .bytes()
                        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')),
                "{at}: {key}"
            );
            let known = self
                .0
                .entry(key.clone())
                .or_insert_with(|| (id.clone(), parts.clone()));
            assert_eq!(*known, (id, parts), "{at}: {key}");
        }
        let different: BTreeSet<&(String, String)> = self.0.values().collect();
        assert_eq!(different.len(), self.0.len(), "{at}: two keys for the same");
    }
}

/// A new project open in an orchestrator, its folder with an author for commits.
fn new_project(user_data: &UserDataFolder) -> (Orchestrator, ProjectFixture) {
    hide_machine_git_configuration();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    (orchestrator, folder)
}

/// Draws the floor plan of the Storey `storey_id` with the entry `id` of `kind` and gives the state
/// after it; `None` for the standard.
fn draw(
    orchestrator: &mut Orchestrator,
    storey_id: &str,
    kind: CadAttributeKind,
    id: Option<&str>,
) -> ProjectState {
    let views = orchestrator.project_state().unwrap().views;
    let view = views
        .iter()
        .find(|view| view.storey_id.as_deref() == Some(storey_id));
    let setting = SavedViewSetting::Combination {
        kind,
        id: id.map(str::to_string),
    };
    orchestrator
        .show_view(view.map_or(storey_id, |view| view.id.as_str()), &[setting])
        .unwrap()
}

fn number(key: &str, value: f64) -> ParameterSetting {
    ParameterSetting::number(key, value)
}

fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn switch(key: &str, on: bool) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Switch(on)),
    }
}

fn wall(orchestrator: &mut Orchestrator, start: [f64; 2], end: [f64; 2]) -> ProjectState {
    let created = orchestrator.create_wall(&wall_from(start, end)).unwrap();
    assert_accepted(&created);
    created.state
}

/// Gives the component `id` the values `settings` and gives the state after it.
fn set(orchestrator: &mut Orchestrator, id: &str, settings: &[ParameterSetting]) -> ProjectState {
    let changed = orchestrator
        .change_object_parameters(&[id.to_string()], settings)
        .unwrap();
    assert_accepted(&changed);
    changed.state
}

/// Creates a slab of concrete, 5 × 4 m from (`x`, -0.5), its top 0.1 m above the Storey, so the
/// walls on it stand in it (#316).
fn slab(orchestrator: &mut Orchestrator, x: f64) {
    let outline = [[x, -0.5], [x + 5.0, -0.5], [x + 5.0, 3.5], [x, 3.5]]
        .map(|point| OutlinePoint {
            point,
            bulge: 0.0,
            edge_angle: None,
        })
        .to_vec();
    let created = orchestrator
        .create_slab(&NewSlab {
            base_storey: "storey-ground".to_string(),
            outline,
            parameters: vec![
                number("thickness", 0.25),
                text("materialRef", "material-001"),
                number("baseOffset", 0.1),
            ],
        })
        .unwrap();
    assert_accepted(&created);
}

/// wall-001 and wall-002 meet at (4, 0) and stand in slab-001, window-001 sits in wall-001;
/// wall-003 stands alone.
fn corner(orchestrator: &mut Orchestrator) -> ProjectState {
    slab(orchestrator, -0.5);
    wall(orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let created = orchestrator
        .create_wall(&NewWall {
            connections: WallConnections {
                start: vec![WallEndRef {
                    wall_id: "wall-001".to_string(),
                    end: WallEnd::End,
                }],
                ..WallConnections::default()
            },
            ..wall_from([4.0, 0.0], [4.0, 3.0])
        })
        .unwrap();
    assert_accepted(&created);
    let window = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Right,
            parameters: vec![
                number("width", 1.0),
                number("height", 1.25),
                number("sillHeight", 0.9),
            ],
        })
        .unwrap();
    assert_accepted(&window);
    wall(orchestrator, [40.0, 0.0], [44.0, 0.0])
}

#[test]
fn moving_a_wall_changes_the_keys_of_the_components_whose_floor_plan_changes_and_no_other() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let before = corner(&mut orchestrator);
    assert_eq!(
        keys(&before).into_keys().collect::<BTreeSet<_>>(),
        ids(&["slab-001", "wall-001", "wall-002", "wall-003", "window-001"])
    );

    let moved = orchestrator
        .move_objects(&["wall-002".to_string()], [-0.5, 0.0])
        .unwrap();

    assert_accepted(&moved);
    // The corner of wall-001 moves with it. The slab they stand in has another body, but its
    // outline in the plan is the same, and so is the window.
    let expected = ids(&["wall-001", "wall-002"]);
    assert_eq!(changed(&keys(&before), &keys(&moved.state)), expected);
    let parts = |state: &ProjectState| parts_of(&state.scenes[0]);
    assert_eq!(changed(&parts(&before), &parts(&moved.state)), expected);
    let undone = orchestrator.undo().unwrap();
    assert_eq!(
        keys(&undone.state),
        keys(&before),
        "Rückgängig brings them back"
    );
}

#[test]
fn a_component_above_the_cut_plane_has_a_key_and_two_alike_have_two() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let before = keys(&orchestrator.project_state().unwrap());
    assert_ne!(before["wall-001"], before["wall-002"]);

    let state = set(&mut orchestrator, "wall-001", &[number("baseOffset", 2.0)]);

    assert_eq!(changed(&before, &keys(&state)), ids(&["wall-001"]));
    Seen::default().check(&state.scenes[0], "above");
}

#[test]
fn another_pen_set_changes_the_keys_of_the_components_drawn_with_pens_that_differ() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]);
    // Pen 9 is white in every supplied Pen Set, pen 1 is blue in „Entwurf“ (pen-set-003).
    let standard = orchestrator.project_state().unwrap();

    let draft = draw(
        &mut orchestrator,
        "storey-ground",
        CadAttributeKind::PenSet,
        Some("pen-set-003"),
    );
    assert_eq!(
        changed(&keys(&standard), &keys(&draft)),
        ids(&["wall-001", "wall-002"])
    );
    // „Umbau“ draws in the colours of the Renovation Status.
    let renovation = draw(
        &mut orchestrator,
        "storey-ground",
        CadAttributeKind::PenSet,
        Some("pen-set-004"),
    );
    assert_eq!(
        changed(&keys(&standard), &keys(&renovation)),
        ids(&["wall-001", "wall-002"])
    );
    let demolished = set(
        &mut orchestrator,
        "wall-001",
        &[text("renovationStatus", "demolish")],
    );
    assert_eq!(
        changed(&keys(&renovation), &keys(&demolished)),
        ids(&["wall-001"])
    );
    // The filter hides wall-001; what it leaves is drawn as before.
    let filtered = draw(
        &mut orchestrator,
        "storey-ground",
        CadAttributeKind::RenovationFilter,
        Some(NEW_AND_EXISTING),
    );
    assert_eq!(
        keys(&filtered),
        BTreeMap::from([(
            "wall-002".to_string(),
            keys(&demolished)["wall-002"].clone()
        )])
    );
    draw(
        &mut orchestrator,
        "storey-ground",
        CadAttributeKind::RenovationFilter,
        None,
    );
    // Without the colours the status shows nowhere: the keys of the start.
    let back = draw(
        &mut orchestrator,
        "storey-ground",
        CadAttributeKind::PenSet,
        None,
    );
    assert_eq!(keys(&back), keys(&standard));
}

#[test]
fn a_hatch_pattern_changes_the_keys_of_the_components_that_use_it() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-multilayer-joints");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let before = orchestrator.open_project(project.path()).unwrap();
    let scene = &before.scenes[0];
    let pattern = scene.hatch_patterns[0].id.clone();
    let users: BTreeSet<String> = scene
        .cut_polygons
        .iter()
        .filter(|polygon| polygon.hatch_pattern_id == pattern)
        .map(|polygon| polygon.entity_id.clone())
        .collect();
    assert!(!users.is_empty());

    let changed_pattern = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: pattern,
            settings: vec![number("opacity", 40.0)],
        }])
        .unwrap();

    assert_accepted(&changed_pattern);
    assert_eq!(
        changed(&keys(&before), &keys(&changed_pattern.state)),
        users
    );
}

/// The walls of an X of two T joints: wall-002 from above and wall-003 from below end on the
/// body of wall-001, which is of a weaker Building Material.
fn crossing(orchestrator: &mut Orchestrator) -> ProjectState {
    let mut state = None;
    for (start, material) in [
        ([0.0, 20.0], "material-white-plaster"),
        ([3.0, 23.0], "material-masonry"),
        ([3.0, 17.0], "material-masonry"),
    ] {
        let through = start[0] == 0.0;
        let new = NewWall {
            start,
            end: if through { [6.0, 20.0] } else { [3.0, 20.0] },
            parameters: vec![
                number("height", 2.8),
                number("thickness", 0.2),
                text("materialRef", material),
            ],
            connections: WallConnections {
                end_on_body: if through {
                    Vec::new()
                } else {
                    vec!["wall-001".to_string()]
                },
                ..WallConnections::default()
            },
            ..wall_from([0.0, 0.0], [0.0, 0.0])
        };
        let created = orchestrator.create_wall(&new).unwrap();
        assert_accepted(&created);
        state = Some(created.state);
    }
    state.unwrap()
}

#[test]
fn a_wall_follows_the_wall_it_crosses_in_the_body_of_a_third() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-multilayer-joints");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    let before = crossing(&mut orchestrator);

    // wall-003 no longer stands against wall-002, whose record and whose partner stay.
    let after = set(
        &mut orchestrator,
        "wall-003",
        &[text("materialRef", "material-white-plaster")],
    );

    assert!(
        changed(&keys(&before), &keys(&after)).is_superset(&ids(&["wall-002", "wall-003"])),
        "wall-002 reaches further"
    );
    let mesh_key = |state: &ProjectState| {
        let meshes = &state.scenes[0].meshes;
        let mesh = meshes.iter().find(|mesh| mesh.entity_id == "wall-002");
        mesh.expect("wall-002 is shown").mesh_key.clone()
    };
    assert_ne!(mesh_key(&before), mesh_key(&after), "in 3D too");
    let fresh = orchestrator_with(FakeEngine::new(), &UserDataFolder::new())
        .open_project(project.path())
        .unwrap();
    assert_eq!(after.scenes, fresh.scenes);
}

/// The Fixtures that open, with every Component Kind.
const FIXTURES: [&str; 15] = [
    "ai-example-projects/kreuzung",
    "ai-example-projects/raum",
    "ai-example-projects/raum-mit-decke",
    "ai-example-projects/raum-mit-oeffnungen",
    "ai-tasks/project",
    "minimal-valid-project",
    "missing-storey-reference",
    "old-freeform",
    "valid-freeform",
    "valid-generic-object-asset-reference",
    "valid-multilayer-joints",
    "valid-stair",
    "valid-thickness-rules",
    "valid-two-storeys",
    "valid-wall-hosted-opening",
];

#[test]
fn the_same_key_means_the_same_floor_plan_in_every_fixture_and_pen_set() {
    let user_data = UserDataFolder::new();
    let mut by_fixture = BTreeMap::new();
    for name in FIXTURES {
        let project = support::fixture_project(name);
        let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
        let mut state = orchestrator
            .open_project(project.path())
            .unwrap_or_else(|error| panic!("{name}: {error:?}"));
        let mut seen = Seen::default();
        let sets: Vec<String> = state.pen_sets.iter().map(|set| set.id.clone()).collect();
        for set in std::iter::once(None).chain(sets.into_iter().map(Some)) {
            let storeys: Vec<String> = state
                .scenes
                .iter()
                .map(|scene| scene.storey_id.clone())
                .collect();
            for storey in storeys {
                state = draw(
                    &mut orchestrator,
                    &storey,
                    CadAttributeKind::PenSet,
                    set.as_deref(),
                );
            }
            for scene in &state.scenes {
                seen.check(scene, &format!("{name}, {set:?}"));
            }
        }
        by_fixture.insert(name, seen.0.len());
    }
    let with_keys = by_fixture.values().filter(|count| **count > 0).count();
    assert!(with_keys >= 10, "{by_fixture:?}");
}

/// A fixed row of numbers that looks like chance (xorshift).
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % count as u64) as usize
    }

    fn one<'i, T>(&mut self, items: &'i [T]) -> &'i T {
        &items[self.below(items.len())]
    }
}

/// The pieces kept through a long row of changes give what a new session gives, and no key ever
/// stands for something else.
fn follow_changes(name: &str, seed: u64, rounds: usize) {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project(name);
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let mut state = orchestrator.open_project(project.path()).unwrap();
    let attributes = orchestrator.cad_attributes().unwrap();
    let entries = |kind: CadAttributeKind| -> Vec<String> {
        attributes
            .iter()
            .filter(|list| list.kind == kind)
            .flat_map(|list| list.entries.iter().map(|entry| entry.id.clone()))
            .collect()
    };
    let materials = entries(CadAttributeKind::BuildingMaterial);
    let patterns = entries(CadAttributeKind::HatchPattern);
    let layers = entries(CadAttributeKind::Layer);
    // Not every fixture has these two.
    let known = entries(CadAttributeKind::PenSet);
    let pen_sets: Vec<Option<&str>> = std::iter::once(None)
        .chain(
            ["pen-set-003", "pen-set-004"]
                .into_iter()
                .filter(|id| known.iter().any(|known| known == id))
                .map(Some),
        )
        .collect();
    let mut dice = Dice(seed);
    let mut seen = Seen::default();
    let mut accepted = 0;
    let mut pen_set: Option<&str> = None;
    for round in 0..rounds {
        let shown: Vec<String> = keys(&state).into_keys().collect();
        let choice = dice.below(14);
        let id = shown
            .get(dice.below(shown.len().max(1)))
            .cloned()
            .unwrap_or_default();
        let one = [id.clone()];
        let at = format!("{name}, round {round}: {choice} on {id}");
        let values = [0.12, 0.2, 0.3, 0.45];
        let edit = |id: &String, setting: ParameterSetting| CadAttributeEdit::Change {
            id: id.clone(),
            settings: vec![setting],
        };
        let result = match choice {
            0..=2 => {
                let offset = [*dice.one(&[-0.5, 0.0, 0.3]), *dice.one(&[-0.4, 0.0, 0.6])];
                orchestrator.move_objects(&one, offset)
            }
            3 => {
                let value = [number("thickness", *dice.one(&values))];
                orchestrator.change_object_parameters(&one, &value)
            }
            4 if !materials.is_empty() => {
                let value = [text("materialRef", dice.one(&materials))];
                orchestrator.change_object_parameters(&one, &value)
            }
            5 => {
                let value = [number("height", *dice.one(&[0.8, 1.6, 2.8]))];
                orchestrator.change_object_parameters(&one, &value)
            }
            6 => {
                let value = [number("sillHeight", *dice.one(&[0.4, 0.9, 1.3]))];
                orchestrator.change_object_parameters(&one, &value)
            }
            7 if !materials.is_empty() => {
                let value = *dice.one(&[100.0, 500.0, 900.0]);
                let edit = edit(dice.one(&materials), number("priority", value));
                orchestrator.change_cad_attributes(&[edit])
            }
            8 if !patterns.is_empty() && !materials.is_empty() => {
                let pattern = text("cutHatchRef", dice.one(&patterns));
                let edit = edit(dice.one(&materials), pattern);
                orchestrator.change_cad_attributes(&[edit])
            }
            9 if !layers.is_empty() => {
                let group = *dice.one(&[1.0, 2.0]);
                let edit = edit(dice.one(&layers), number("intersectionGroup", group));
                orchestrator.change_cad_attributes(&[edit])
            }
            10 => {
                let storeys: Vec<StoreyEntry> = state
                    .storeys
                    .iter()
                    .map(|storey| StoreyEntry {
                        id: Some(storey.id.clone()),
                        name: storey.name.clone(),
                        elevation: storey.elevation,
                        height: *dice.one(&[2.8, 3.2]),
                    })
                    .collect();
                orchestrator.change_storeys(&storeys)
            }
            11 if round % 3 == 0 => orchestrator.delete_objects(&one),
            12 => orchestrator.redo(),
            _ => orchestrator.undo(),
        };
        // A change that does not fit the component is refused and changes nothing.
        if let Ok(result) = result {
            accepted += usize::from(result.message.is_none());
        }
        if round % 5 == 4 {
            pen_set = *dice.one(&pen_sets);
            for scene in &state.scenes {
                draw(
                    &mut orchestrator,
                    &scene.storey_id,
                    CadAttributeKind::PenSet,
                    pen_set,
                );
            }
        }
        state = orchestrator.project_state().unwrap();
        for scene in &state.scenes {
            seen.check(scene, &at);
        }
        let mut again = orchestrator_with(FakeEngine::new(), &user_data);
        let mut fresh = again.open_project(project.path()).unwrap();
        for scene in &state.scenes {
            fresh = draw(
                &mut again,
                &scene.storey_id,
                CadAttributeKind::PenSet,
                pen_set,
            );
        }
        assert_eq!(state.scenes, fresh.scenes, "{at}");
    }
    assert!(accepted * 3 > rounds, "{name}: only {accepted} of {rounds}");
}

#[test]
fn through_a_row_of_changes_the_kept_floor_plan_is_that_of_a_new_session() {
    for (name, seed) in [
        ("ai-example-projects/kreuzung", 0x9e37_79b9_7f4a_7c15),
        ("ai-example-projects/raum-mit-oeffnungen", 0x2545_f491_4f6c),
        ("ai-tasks/project", 0x1234_5678_9abc),
        ("valid-multilayer-joints", 0xdead_beef_cafe),
        ("valid-two-storeys", 0x0bad_f00d_1111),
    ] {
        follow_changes(name, seed, 30);
    }
}

/// A component beside the walls that records when the scene asks for its floor plan.
struct Counted {
    cache_key: String,
    /// Whether it also asks what the view shows: the core only, and the wall whole where
    /// window-001 is.
    by_view: bool,
    asked: Arc<Mutex<Vec<(String, f64)>>>,
}

impl ComponentSource for Counted {
    fn entity_id(&self) -> &str {
        "counted-001"
    }

    fn base_storey(&self) -> &str {
        "storey-ground"
    }

    fn cache_key(&self) -> &str {
        &self.cache_key
    }

    fn bodies(&self, _engine: &dyn GeometryEngine) -> Result<Vec<ComponentMesh>, GeometryHint> {
        Ok(Vec::new())
    }

    fn plan_pieces(&self, cut_z: f64, attributes: &PlanAttributes) -> PlanPieces {
        self.asked
            .lock()
            .unwrap()
            .push((self.cache_key.clone(), cut_z));
        if self.by_view {
            attributes.core_only();
            attributes.closes_opening("window-001");
        }
        let line_type = attributes.line_type(Some("line-type-002"));
        PlanPieces {
            lines: vec![SceneLine {
                entity_id: self.entity_id().to_string(),
                points: vec![[0.0, 0.0], [cut_z, 0.0]],
                pen: 1,
                kind: LineKind::Contour,
                layer: None,
                line_type: line_type.map(|line_type| line_type.id().to_string()),
            }],
            ..PlanPieces::default()
        }
    }
}

#[test]
fn the_floor_plan_is_made_again_only_for_another_cache_key_height_or_attribute_and_then_forgotten()
{
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let current = Arc::new(Mutex::new("a".to_string()));
    let source = {
        let (asked, current) = (Arc::clone(&asked), Arc::clone(&current));
        move |_: &ProjectSnapshot| -> Vec<Box<dyn ComponentSource>> {
            vec![Box::new(Counted {
                cache_key: current.lock().unwrap().clone(),
                by_view: false,
                asked: Arc::clone(&asked),
            })]
        }
    };
    orchestrator.add_component_sources(source);
    let state = orchestrator.create_project(folder.path()).unwrap();
    assert_eq!(
        state.scenes[0].lines[0].line_type.as_deref(),
        Some("line-type-002")
    );
    let asked_now = || std::mem::take(&mut *asked.lock().unwrap());
    assert_eq!(asked_now(), [("a".to_string(), 1.1)]);

    // Another component, another Pen Set and a Line Type it does not use leave its pieces.
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    draw(
        &mut orchestrator,
        "storey-ground",
        CadAttributeKind::PenSet,
        Some("pen-set-003"),
    );
    let change_line_type = |orchestrator: &mut Orchestrator, id: &str| {
        let changed = orchestrator
            .change_cad_attributes(&[CadAttributeEdit::Change {
                id: id.to_string(),
                settings: vec![text("name", "Anders")],
            }])
            .unwrap();
        assert_accepted(&changed);
    };
    change_line_type(&mut orchestrator, "line-type-003");
    assert_eq!(asked_now(), []);

    // One it asked for is another now.
    let scaled = orchestrator
        .change_cad_attributes(&[CadAttributeEdit::Change {
            id: "line-type-002".to_string(),
            settings: vec![text("scale", "model")],
        }])
        .unwrap();
    assert_accepted(&scaled);
    assert_eq!(asked_now(), [("a".to_string(), 1.1)]);

    let raised = orchestrator
        .change_storeys(&[StoreyEntry {
            id: Some("storey-ground".to_string()),
            name: "Erdgeschoss".to_string(),
            elevation: 0.5,
            height: 3.0,
        }])
        .unwrap();
    assert_accepted(&raised);
    assert_eq!(asked_now(), [("a".to_string(), 1.6)]);

    // A key no component has any more is forgotten with the state after it.
    for key in ["b", "a"] {
        *current.lock().unwrap() = key.to_string();
        wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
        assert_eq!(asked_now(), [(key.to_string(), 1.6)]);
    }
}

/// The supplied Umbau-Filter „Abbruch und Bestand“ and Modellansichtsoptionen „Übersicht“.
const DEMOLITION_AND_EXISTING: &str = "renovation-filter-003";
const OVERVIEW: &str = "model-view-options-002";
const VIEWS: [&str; 2] = ["saved-view-001", "saved-view-002"];

/// The existing composite wall-001 with the new window-001, and the two Saved Views [`VIEWS`] of
/// the floor plan, both open.
fn two_views(orchestrator: &mut Orchestrator) -> ProjectState {
    let composite = NewWall {
        parameters: vec![
            number("height", 2.8),
            text("structure", "assembly"),
            text("assemblyRef", "assembly-001"),
            text("renovationStatus", "existing"),
        ],
        ..wall_from([0.0, 0.0], [4.0, 0.0])
    };
    assert_accepted(&orchestrator.create_wall(&composite).unwrap());
    let window = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 2.0,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Left,
            parameters: vec![text("renovationStatus", "new")],
        })
        .unwrap();
    assert_accepted(&window);
    for id in VIEWS {
        let created = orchestrator
            .create_saved_view(&NewSavedView {
                view_id: "view-001".to_string(),
                name: id.to_string(),
                scale: 50.0,
                region: None,
                combinations: Vec::new(),
                override_rules: Vec::new(),
                own_of: None,
                display_style: Default::default(),
            })
            .unwrap();
        assert_accepted(&created);
    }
    for id in VIEWS {
        orchestrator.open_saved_view(id).unwrap();
    }
    orchestrator.project_state().unwrap()
}

/// The Plan Keys of the two open Saved Views of `state`.
fn view_keys(state: &ProjectState) -> [BTreeMap<String, String>; 2] {
    let [first, second] = &state.view_scenes[..] else {
        panic!("two scenes: {:?}", state.view_scenes);
    };
    [keys_of(&first.scene), keys_of(&second.scene)]
}

#[test]
fn views_with_another_umbau_filter_core_view_or_plan_display_have_floor_plans_of_their_own() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let state = two_views(&mut orchestrator);
    let standard = keys(&state);
    assert_eq!(standard.len(), 2);
    assert_eq!(view_keys(&state), [standard.clone(), standard.clone()]);
    let mut seen = Seen::default();

    let filter = (CadAttributeKind::RenovationFilter, DEMOLITION_AND_EXISTING);
    let options = (CadAttributeKind::ModelViewOptions, OVERVIEW);
    let full = [
        switch("hatches", true),
        text("assemblies", "full"),
        text("window.display", "detailed"),
    ];
    let with = |index: usize, setting: ParameterSetting| {
        let mut settings = full.clone();
        settings[index] = setting;
        settings
    };
    for (what, (kind, id), settings, others) in [
        // Without the window the wall is whole.
        (
            "filter",
            filter,
            full.clone(),
            &["wall-001", "window-001"][..],
        ),
        (
            "hatches",
            options,
            with(0, switch("hatches", false)),
            &["wall-001"],
        ),
        (
            "core",
            options,
            with(1, text("assemblies", "core")),
            &["wall-001"],
        ),
        (
            "display",
            options,
            with(2, text("window.display", "simplified")),
            &["window-001"],
        ),
    ] {
        let edit = CadAttributeEdit::Change {
            id: OVERVIEW.to_string(),
            settings: settings.to_vec(),
        };
        assert_accepted(&orchestrator.change_cad_attributes(&[edit]).unwrap());

        let state = draw(&mut orchestrator, VIEWS[1], kind, Some(id));
        let [first, second] = view_keys(&state);
        assert_eq!(first, standard, "{what}: the other view stays");
        assert_eq!(keys(&state), standard, "{what}: and so does the floor plan");
        assert_eq!(changed(&standard, &second), ids(others), "{what}");
        for scene in state
            .scenes
            .iter()
            .chain(state.view_scenes.iter().map(|view| &view.scene))
        {
            seen.check(scene, what);
        }

        // The same choice gives the same floor plan by the same key.
        let state = draw(&mut orchestrator, VIEWS[0], kind, Some(id));
        assert_eq!(view_keys(&state), [second.clone(), second], "{what}");
        assert_eq!(
            state.view_scenes[0].scene, state.view_scenes[1].scene,
            "{what}"
        );
        for view in VIEWS {
            draw(&mut orchestrator, view, kind, None);
        }
        let state = orchestrator.project_state().unwrap();
        assert_eq!(
            view_keys(&state),
            [standard.clone(), standard.clone()],
            "{what}"
        );
    }
}

#[test]
fn a_floor_plan_is_kept_once_for_each_way_the_open_views_draw_it() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let source = {
        let asked = Arc::clone(&asked);
        move |_: &ProjectSnapshot| -> Vec<Box<dyn ComponentSource>> {
            vec![Box::new(Counted {
                cache_key: "a".to_string(),
                by_view: true,
                asked: Arc::clone(&asked),
            })]
        }
    };
    orchestrator.add_component_sources(source);
    two_views(&mut orchestrator);
    let asked_now = || std::mem::take(&mut *asked.lock().unwrap()).len();
    assert_eq!(asked_now(), 1, "the floor plan and both views share it");

    let filter = CadAttributeKind::RenovationFilter;
    let options = CadAttributeKind::ModelViewOptions;
    let [first, second] = VIEWS;
    for (view, kind, id, count, why) in [
        (
            first,
            filter,
            Some(DEMOLITION_AND_EXISTING),
            1,
            "a hole closed",
        ),
        (second, options, Some(OVERVIEW), 1, "the core only"),
        (second, options, None, 0, "that of the floor plan"),
        (
            second,
            options,
            Some(OVERVIEW),
            0,
            "kept while the others show another form (#666)",
        ),
        (second, options, None, 0, "that of the floor plan"),
        (
            second,
            filter,
            Some(DEMOLITION_AND_EXISTING),
            0,
            "that of the other view",
        ),
        (first, filter, None, 0, "that of the floor plan"),
        (
            first,
            filter,
            Some(DEMOLITION_AND_EXISTING),
            0,
            "that of the other view",
        ),
        (first, filter, None, 0, "that of the floor plan"),
        (second, filter, None, 0, "that of the floor plan"),
        (
            second,
            filter,
            Some(DEMOLITION_AND_EXISTING),
            0,
            "kept, although no view shows it any more (#666)",
        ),
    ] {
        draw(&mut orchestrator, view, kind, id);
        assert_eq!(asked_now(), count, "{view}, {kind:?} {id:?}: {why}");
    }
}

#[test]
fn comparison_branch_and_the_preview_of_the_ai_have_the_keys_of_the_project() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, _folder) = new_project(&user_data);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    let committed = keys(&wall(&mut orchestrator, [0.0, 3.0], [4.0, 3.0]));
    orchestrator.model_commit("Zwei Wände", "").unwrap();
    orchestrator.create_branch("variante", None).unwrap();
    let moved = orchestrator
        .move_objects(&["wall-001".to_string()], [0.0, -1.0])
        .unwrap();
    let of_variant = keys(&moved.state);
    orchestrator.model_commit("Verschoben", "").unwrap();
    let other = orchestrator
        .branch_scene("main", "storey-ground", None)
        .unwrap();
    assert_eq!(keys_of(&other), committed);
    orchestrator
        .compare_scene(
            "storey-ground",
            &CompareBase::LastCommit,
            Some("main"),
            None,
        )
        .unwrap();
    assert_eq!(
        keys(&orchestrator.project_state().unwrap()),
        of_variant,
        "the views on other states take nothing from the open project"
    );

    let script = r#"[
        { "toolCalls": [
            { "name": "propose_change", "arguments": { "change": {
                "type": "deleteObjects", "entityIds": ["wall-002"] } } }
        ] },
        { "text": "Vorschlag fertig." }
    ]"#;
    orchestrator.add_ai_provider(
        "fake",
        "Fake",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    let orchestrator = Mutex::new(orchestrator);
    let order = AiOrder {
        max_rounds: None,
        text: "Ohne wall-002".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let orchestrator = orchestrator.into_inner().unwrap();
    let preview = orchestrator.ai_open_set().expect("the set is open").preview;
    assert_eq!(
        keys_of(&preview.scenes[0]),
        BTreeMap::from([("wall-002".to_string(), of_variant["wall-002"].clone())]),
        "only what the set changes, under the key it has in the project"
    );
}

/// A corner window measured from the slab below it is as high in the partner wall, although that
/// wall does not name the slab.
#[test]
fn the_wall_of_the_second_leg_follows_the_slab_the_corner_window_is_measured_from() {
    let user_data = UserDataFolder::new();
    let (mut orchestrator, folder) = new_project(&user_data);
    slab(&mut orchestrator, -1.2);
    wall(&mut orchestrator, [0.0, 0.0], [4.0, 0.0]);
    wall(&mut orchestrator, [4.0, 0.0], [4.0, 3.0]);
    let walls = ["wall-001".to_string(), "wall-002".to_string()];
    assert_accepted(&orchestrator.join_corners(&walls).unwrap());
    let window = orchestrator
        .create_window(&NewWindow {
            host_ref: "wall-001".to_string(),
            distance: 3.5,
            anchor: OpeningAnchor::Center,
            exterior_side: WallSide::Right,
            parameters: vec![
                number("width", 1.0),
                number("height", 1.0),
                text("heightReference", "slabTop"),
                number("sillHeight", 0.9),
                switch("corner", true),
                number("corner.legWidth", 0.8),
            ],
        })
        .unwrap();
    assert_accepted(&window);

    // From 1.0 m to 1.2 m above the Storey: the cut plane at 1.1 m no longer meets the window.
    let after = set(&mut orchestrator, "slab-001", &[number("baseOffset", 0.3)]);

    let changed = changed(&keys(&window.state), &keys(&after));
    assert!(
        changed.is_superset(&ids(&["wall-001", "wall-002"])),
        "{changed:?}"
    );
    let fresh = orchestrator_with(FakeEngine::new(), &UserDataFolder::new())
        .open_project(folder.path())
        .unwrap();
    assert_eq!(after.scenes, fresh.scenes);
}

/// A stair (#606) is drawn from its Walking Line, its two Storeys, the pens and the cut plane, so
/// its key changes with each of them and with nothing else.
#[test]
fn the_key_of_a_stair_follows_its_walking_line_and_the_storey_it_leads_to() {
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("valid-stair");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    let mut seen = Seen::default();
    let mut before = keys(&orchestrator.open_project(project.path()).unwrap());
    let mut follow = |state: &ProjectState, expected: &[&str], at: &str| {
        let after = keys(state);
        assert_eq!(changed(&before, &after), ids(expected), "{at}");
        before = after;
        for scene in &state.scenes {
            seen.check(scene, at);
        }
        // The pieces kept are those a new session makes.
        let fresh = orchestrator_with(FakeEngine::new(), &UserDataFolder::new())
            .open_project(project.path())
            .unwrap();
        assert_eq!(state.scenes, fresh.scenes, "{at}");
    };

    let beside = wall(&mut orchestrator, [0.0, 9.0], [4.0, 9.0]);
    follow(&beside, &["wall-001"], "a wall beside it");

    let bent = orchestrator
        .edit_walking_line(&WalkingLineEdit {
            stair_id: "stair-001".to_string(),
            operation: WalkingLineOperation::MovePoint {
                index: 1,
                to: [5.4, 2.0],
            },
        })
        .unwrap();
    assert_accepted(&bent);
    follow(&bent.state, &["stair-001"], "a longer Walking Line");

    let storeys = |upper: f64| {
        [("storey-ground", 0.0), ("storey-upper", upper)].map(|(id, elevation)| StoreyEntry {
            id: Some(id.to_string()),
            name: id.to_string(),
            elevation,
            height: upper,
        })
    };
    // More risers, although its own record stays as it is.
    let raised = orchestrator.change_storeys(&storeys(3.2)).unwrap();
    assert_accepted(&raised);
    follow(&raised.state, &["stair-001"], "a higher upper Storey");

    let numbered = set(
        &mut orchestrator,
        "stair-001",
        &[switch("plan.numbers", true)],
    );
    follow(&numbered, &["stair-001"], "with the numbers of its steps");

    let thicker = set(
        &mut orchestrator,
        "stair-001",
        &[number("waist.thickness", 0.2)],
    );
    follow(
        &thicker,
        &[],
        "a thicker waist, which the plan does not show",
    );
}
