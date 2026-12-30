//! Generator of large projects for measuring (#492): walls, slabs and openings in the ratio of
//! the model project (420 walls, 81 slabs, 480 windows and 260 doors on three Storeys),
//! without any chance, so that two runs write the same files.
//!
//! One building is made through the changes of the Project Kernel in a temporary project; it is
//! then repeated as JSON records with new IDs and moved in plan. So the records have the format
//! the kernel writes today, and the time grows with the number of elements, not with its square
//! as one checked change per element would.
//!
//! The building is 10 × 8 m: four walls round it (L corners), a partition across it and one
//! from there to the right wall (T joints), a slab under them along their outer faces, and two
//! places for an opening in each wall. A project has one building per slab, on three Storeys.

use std::collections::BTreeMap;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use project_kernel::{
    ChangeStatus, NewDoor, NewWall, NewWindow, OpeningAnchor, ParameterSetting, ProjectChange,
    SlabFromWalls, StoreyEntry, WallChain, WallConnections, WallEdge, WallSide, apply_change,
    create_project, load_project,
};
use serde_json::{Map, Value, json};

/// The fewest elements the ratio of the model project can be kept with.
pub const MIN_ELEMENTS: usize = 100;

/// Walls, slabs and openings of the model project.
const MODEL_WALLS: usize = 420;
const MODEL_SLABS: usize = 81;
const MODEL_OPENINGS: usize = 740;

const STOREY_HEIGHT: f64 = 3.0;
const STOREY_NAMES: [&str; 3] = ["Erdgeschoss", "1. Obergeschoss", "2. Obergeschoss"];

/// Distance from one building to the next in x and in y (metres).
const SPACING: [f64; 2] = [12.0, 10.0];

/// The walls of the building as start and end in plan: the ring round it first, then the
/// partition from the bottom to the top wall and the one from there to the right wall.
const WALLS: [[[f64; 2]; 2]; 6] = [
    [[0.0, 0.0], [10.0, 0.0]],
    [[10.0, 0.0], [10.0, 8.0]],
    [[10.0, 8.0], [0.0, 8.0]],
    [[0.0, 8.0], [0.0, 0.0]],
    [[6.0, 0.0], [6.0, 8.0]],
    [[6.0, 4.0], [10.0, 4.0]],
];

/// The two places of the openings of each wall: distance of the centre from the start of the
/// axis, and whether a door stands there (else a window). Clear of each other and of the walls
/// that butt against the wall.
const OPENINGS: [[(f64, bool); 2]; 6] = [
    [(2.5, true), (8.0, false)],
    [(2.0, false), (6.0, false)],
    [(2.0, false), (7.0, false)],
    [(2.0, false), (6.0, false)],
    [(2.0, true), (6.0, true)],
    [(1.0, true), (3.0, true)],
];

const WINDOW_WIDTH: f64 = 0.9;
/// Wide enough for the clear width a door should have.
const DOOR_WIDTH: f64 = 1.0;

/// How many elements of each kind a generated project has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Composition {
    pub walls: usize,
    pub slabs: usize,
    pub windows: usize,
    pub doors: usize,
}

/// Writes a project of `elements` walls, slabs and openings (windows and doors together) into
/// `folder`, which is created if it does not exist. A folder with any entry is rejected and
/// stays unchanged, as with „Neues Projekt“.
pub fn generate(folder: &Path, elements: usize) -> Result<Composition, Box<dyn Error>> {
    if elements < MIN_ELEMENTS {
        return Err(format!("at least {MIN_ELEMENTS} elements, not {elements}").into());
    }
    let template = Template::build()?;

    fs::create_dir_all(folder)?;
    create_project(folder)?;

    let total = MODEL_WALLS + MODEL_SLABS + MODEL_OPENINGS;
    let share = |part: usize| (elements * part + total / 2) / total;
    let walls = share(MODEL_WALLS);
    let slabs = share(MODEL_SLABS);
    let openings = elements - walls - slabs;

    let mut composition = Composition {
        walls,
        slabs,
        ..Composition::default()
    };
    // The building `index` gets the walls from `before(index)` to `before(index + 1)`.
    let before = |index: usize| index * walls / slabs;
    let storey_of = |building: usize| building * STOREY_NAMES.len() / slabs;
    let columns = (slabs.div_ceil(STOREY_NAMES.len()) as f64).sqrt().ceil() as usize;
    let mut on_storey = [0; STOREY_NAMES.len()];
    for building in 0..slabs {
        let storey = storey_of(building);
        let place = on_storey[storey];
        on_storey[storey] += 1;
        let offset = [
            (place % columns) as f64 * SPACING[0],
            (place / columns) as f64 * SPACING[1],
        ];
        let first = before(building);
        let count = before(building + 1) - first;
        let wall_id = |wall: usize| format!("wall-{:03}", first + wall + 1);
        let storey_id = &template.storeys[storey];

        let mut slab = template.slab.clone();
        slab["id"] = json!(format!("slab-{:03}", building + 1));
        slab["references"]["baseStorey"] = json!(storey_id);
        for vertex in array_mut(&mut slab["placement"]["outline"]) {
            move_point(&mut vertex["point"], offset);
        }
        write_object(folder, &slab, None)?;

        for (wall, record) in template.walls.iter().take(count).enumerate() {
            let mut record = record.clone();
            record["id"] = json!(wall_id(wall));
            record["references"]["baseStorey"] = json!(storey_id);
            connect_as_copy(&mut record["references"], |partner| {
                let partner = template.wall_index(partner)?;
                (partner < count).then(|| wall_id(partner))
            });
            for point in array_mut(&mut record["placement"]["axis"]) {
                move_point(point, offset);
                point[2] = json!(storey as f64 * STOREY_HEIGHT);
            }
            write_object(folder, &record, None)?;

            // Spread the openings evenly over all walls: one or two in each.
            let index = first + wall;
            let here = (index + 1) * openings / walls - index * openings / walls;
            for record in template.openings[wall].iter().take(here) {
                let mut record = record.clone();
                let is_door = record["type"] == "door";
                let number = if is_door {
                    &mut composition.doors
                } else {
                    &mut composition.windows
                };
                *number += 1;
                let prefix = if is_door { "door" } else { "window" };
                record["id"] = json!(format!("{prefix}-{number:03}"));
                record["references"]["hostRef"] = json!(wall_id(wall));
                write_object(folder, &record, Some(&wall_id(wall)))?;
            }
        }
    }

    // The ID depends on the folder name; a fixed one keeps two runs alike.
    write_record(
        &folder.join("project.json"),
        &json!({
            "id": format!("project-generiert-{elements}"),
            "recordSchemaVersion": template.project["recordSchemaVersion"],
            "type": template.project["type"],
            "name": format!("Generiert {elements}"),
        }),
    )?;
    fs::write(folder.join("storeys.json"), &template.storeys_text)?;
    for (path, text) in &template.views {
        let path = folder.join(path);
        if let Some(view_folder) = path.parent() {
            fs::create_dir_all(view_folder)?;
        }
        fs::write(path, text)?;
    }

    let mut counters = template.counters.clone();
    for (prefix, number) in [
        ("door", composition.doors),
        ("slab", composition.slabs),
        ("wall", composition.walls),
        ("window", composition.windows),
    ] {
        counters["counters"][prefix] = json!(number);
    }
    write_record(&folder.join("id-counters.json"), &counters)?;
    Ok(composition)
}

/// The records of one building on the first Storey, as the kernel wrote them.
struct Template {
    project: Value,
    storeys_text: String,
    /// IDs of the three Storeys.
    storeys: Vec<String>,
    /// Path and text of the floor plan View of each Storey.
    views: Vec<(PathBuf, String)>,
    counters: Value,
    /// The walls in the order of [`WALLS`].
    walls: Vec<Value>,
    slab: Value,
    /// The openings of each wall in the order of [`OPENINGS`].
    openings: Vec<Vec<Value>>,
}

impl Template {
    /// Builds the building in a temporary project, which is removed again.
    fn build() -> Result<Self, Box<dyn Error>> {
        static BUILT: AtomicUsize = AtomicUsize::new(0);
        let folder: PathBuf = std::env::temp_dir().join(format!(
            "formwerk-generator-{}-{}",
            std::process::id(),
            BUILT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&folder)?;
        let template = Self::build_in(&folder);
        fs::remove_dir_all(&folder)?;
        template
    }

    fn build_in(folder: &Path) -> Result<Self, Box<dyn Error>> {
        create_project(folder)?;
        let ground = "storey-ground";
        change(
            folder,
            ProjectChange::ChangeStoreys(
                STOREY_NAMES
                    .iter()
                    .enumerate()
                    .map(|(level, name)| StoreyEntry {
                        id: (level == 0).then(|| ground.to_string()),
                        name: (*name).to_string(),
                        elevation: level as f64 * STOREY_HEIGHT,
                        height: STOREY_HEIGHT,
                    })
                    .collect(),
            ),
        )?;

        let wall = |[start, end]: [[f64; 2]; 2], thickness, connections| NewWall {
            base_storey: ground.to_string(),
            start,
            end,
            parameters: vec![
                ParameterSetting::number("height", 2.75),
                ParameterSetting::number("thickness", thickness),
            ],
            connections,
        };
        let ring = change(
            folder,
            ProjectChange::CreateWalls {
                walls: WALLS[..4]
                    .iter()
                    .map(|&axis| wall(axis, 0.3, WallConnections::default()))
                    .collect(),
                chain: WallChain::Closed,
            },
        )?;
        let tee = |start: &str, end: &str| WallConnections {
            start_on_body: vec![start.to_string()],
            end_on_body: vec![end.to_string()],
            ..WallConnections::default()
        };
        let across = change(
            folder,
            ProjectChange::CreateWall(wall(WALLS[4], 0.15, tee(&ring[0], &ring[2]))),
        )?;
        let side = change(
            folder,
            ProjectChange::CreateWall(wall(WALLS[5], 0.15, tee(&across[0], &ring[1]))),
        )?;
        let wall_ids: Vec<String> = [ring, across, side].concat();

        let slab_id = change(
            folder,
            ProjectChange::CreateSlabFromWalls(SlabFromWalls {
                base_storey: ground.to_string(),
                point: [3.0, 4.0],
                edge: WallEdge::Outside,
                slab_id: None,
                parameters: vec![ParameterSetting::number("thickness", 0.25)],
            }),
        )?
        .remove(0);

        let width = |width| vec![ParameterSetting::number("width", width)];
        let mut opening_ids = Vec::new();
        for (host_ref, places) in wall_ids.iter().zip(OPENINGS) {
            let mut ids = Vec::new();
            for (distance, is_door) in places {
                let new = if is_door {
                    ProjectChange::CreateDoor(NewDoor {
                        host_ref: host_ref.clone(),
                        distance,
                        anchor: OpeningAnchor::Center,
                        hinge_side: WallSide::Left,
                        swing_side: WallSide::Left,
                        parameters: width(DOOR_WIDTH),
                    })
                } else {
                    // The walls of the ring run counter-clockwise: outside is on their right.
                    ProjectChange::CreateWindow(NewWindow {
                        host_ref: host_ref.clone(),
                        distance,
                        anchor: OpeningAnchor::Center,
                        exterior_side: WallSide::Right,
                        parameters: width(WINDOW_WIDTH),
                    })
                };
                ids.push(change(folder, new)?.remove(0));
            }
            opening_ids.push(ids);
        }

        let snapshot = load_project(folder)?;
        let records: BTreeMap<&str, &Value> = snapshot
            .objects()
            .iter()
            .filter_map(|object| {
                let json = snapshot.record(object.record_path())?.json()?;
                Some((object.id(), json))
            })
            .collect();
        let record = |id: &String| records[id.as_str()].clone();
        let json = |path: &str| -> Result<Value, Box<dyn Error>> {
            Ok(serde_json::from_str(&fs::read_to_string(
                folder.join(path),
            )?)?)
        };
        Ok(Self {
            project: json("project.json")?,
            storeys_text: fs::read_to_string(folder.join("storeys.json"))?,
            storeys: snapshot
                .storeys()
                .iter()
                .map(|storey| storey.id().to_string())
                .collect(),
            views: snapshot
                .views()
                .iter()
                .filter_map(|view| {
                    let record = snapshot.record(view.record_path())?;
                    Some((view.record_path().to_path_buf(), record.text().to_string()))
                })
                .collect(),
            counters: json("id-counters.json")?,
            walls: wall_ids.iter().map(record).collect(),
            slab: record(&slab_id),
            openings: opening_ids
                .iter()
                .map(|ids| ids.iter().map(record).collect())
                .collect(),
        })
    }

    /// The position in [`WALLS`] of the wall `id` of the building.
    fn wall_index(&self, id: &str) -> Option<usize> {
        self.walls.iter().position(|wall| wall["id"] == id)
    }
}

/// Applies `change` to the template and returns the new IDs; a blocked change is an error.
fn change(folder: &Path, change: ProjectChange) -> Result<Vec<String>, Box<dyn Error>> {
    let outcome = apply_change(folder, &change)?;
    if outcome.status() != ChangeStatus::Accepted {
        return Err(format!("the template is blocked: {:?}", outcome.report()).into());
    }
    Ok(outcome.new_entity_ids().to_vec())
}

/// Gives the connections under `references` of a copied wall the walls of its building: each
/// wall `renamed` gives an ID for, without the others.
fn connect_as_copy(references: &mut Value, renamed: impl Fn(&str) -> Option<String>) {
    let Some(connections) = references
        .get_mut("connections")
        .and_then(Value::as_object_mut)
    else {
        return;
    };
    let mut kept = Map::new();
    for (end, entries) in std::mem::take(connections) {
        let Value::Array(entries) = entries else {
            continue;
        };
        let entries: Vec<Value> = entries
            .into_iter()
            .filter_map(|mut entry| {
                let id = renamed(entry["wallRef"].as_str()?)?;
                entry["wallRef"] = json!(id);
                Some(entry)
            })
            .collect();
        if !entries.is_empty() {
            kept.insert(end, Value::Array(entries));
        }
    }
    *connections = kept;
}

fn array_mut(value: &mut Value) -> &mut Vec<Value> {
    value
        .as_array_mut()
        .expect("the kernel writes a list of points")
}

/// Moves the point `[x, y, …]` by `offset`, rounded to 1e-9 m as the kernel writes it.
fn move_point(point: &mut Value, offset: [f64; 2]) {
    for (axis, offset) in offset.into_iter().enumerate() {
        let moved = point[axis].as_f64().unwrap_or(0.0) + offset;
        point[axis] = json!((moved * 1e9).round() / 1e9);
    }
}

/// Writes the record of a 3D Object into its folder, an opening into that of its `host`.
fn write_object(folder: &Path, record: &Value, host: Option<&str>) -> Result<(), Box<dyn Error>> {
    let id = record["id"].as_str().expect("a record has an ID");
    let path = match host {
        Some(host) => folder.join("objects").join(host).join(format!("{id}.json")),
        None => folder.join("objects").join(id).join("object.json"),
    };
    // Walls and slabs come before their openings, so their folders exist by then.
    if host.is_none() {
        fs::create_dir_all(path.parent().expect("a record lies in a folder"))?;
    }
    write_record(&path, record)
}

/// Writes `record` in the format of a Project Record: JSON with two spaces and a final line
/// break.
fn write_record(path: &Path, record: &Value) -> Result<(), Box<dyn Error>> {
    let mut text = serde_json::to_string_pretty(record)?;
    text.push('\n');
    fs::write(path, text)?;
    Ok(())
}
