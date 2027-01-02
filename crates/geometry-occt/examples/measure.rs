//! Measurement command of `geometry-occt` (not a test): how fast does display geometry
//! for three.js come out of OpenCascade?
//!
//! ```text
//! cargo run --release -p geometry-occt --example measure [-- <number of walls>]
//! ```
//!
//! Times one wall (`wall-001` of `fixtures/minimal-valid-project`, read through the
//! Project Kernel; the first wall the process meshes) and N generated walls (default
//! 1000), split into solid, triangulation and conversion into flat sequences. Writes the
//! display mesh of `wall-001` as three.js `BufferGeometry` JSON next to the executable,
//! inside the ignored `target/` directory, and prints its path.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use geometry::{DisplayMesh, GeometryEngine, GeometryError, Solid, WallBody, wall_meshes};
use geometry_occt::{OpenCascadeEngine, StepTimings};
use project_kernel::{DerivedModel, load_project};

const DEFAULT_WALL_COUNT: u32 = 1000;
const MEASURED_WALL: &str = "wall-001";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let wall_count = wall_count()?;
    if cfg!(debug_assertions) {
        println!("Debug build: times are not representative, run with --release.\n");
    }

    let (mesh, one_wall) = mesh_fixture_wall()?;
    let (all_walls, wall_clock) = mesh_generated_walls(wall_count)?;

    println!(
        "Display meshes through OpenCascadeEngine (linear deflection {} m)\n",
        OpenCascadeEngine::LINEAR_DEFLECTION
    );
    print_row("", ["solid", "triangulation", "conversion", "sum"]);
    print_timings(&format!("1 wall ({MEASURED_WALL}, first)"), one_wall);
    print_timings(&format!("{wall_count} generated walls"), all_walls);
    print_timings("  per wall", all_walls / wall_count);
    println!(
        "{wall_count} generated walls, wall clock including teardown: {}",
        milliseconds(wall_clock)
    );

    let path = write_buffer_geometry(&mesh)?;
    println!(
        "\nthree.js BufferGeometry of {MEASURED_WALL} ({} vertices, {} triangles):\n{}",
        mesh.positions.len() / 3,
        mesh.indices.len() / 3,
        path.display()
    );
    println!(
        "Open it in the three.js editor (https://threejs.org/editor/, File > Import). \
         Coordinates are project coordinates with Z up: rotate by -90 degrees about X to \
         stand the wall up."
    );
    Ok(())
}

/// Number of generated walls from the only optional argument.
fn wall_count() -> Result<u32, String> {
    match std::env::args().nth(1) {
        None => Ok(DEFAULT_WALL_COUNT),
        Some(argument) => argument
            .parse()
            .ok()
            .filter(|&count| count > 0)
            .ok_or_else(|| {
                format!(
                    "expected a positive number of walls, got `{argument}`\n\
                     usage: cargo run --release -p geometry-occt --example measure [-- <number of walls>]"
                )
            }),
    }
}

/// Display mesh and step timings of `wall-001`, read from the fixture project through the
/// Project Kernel and meshed through `wall_meshes`.
fn mesh_fixture_wall() -> Result<(DisplayMesh, StepTimings), String> {
    let project =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/minimal-valid-project");
    let snapshot = load_project(&project)
        .map_err(|error| format!("could not load {}: {error}", project.display()))?;
    let engine = TimingEngine::default();
    let mut errors = Vec::new();
    for result in wall_meshes(&engine, &DerivedModel::of(&snapshot)) {
        match (result, engine.measured_wall.get()) {
            (Ok(mesh), Some(timings)) if mesh.entity_id == MEASURED_WALL => {
                return Ok((mesh, timings));
            }
            (Ok(_), _) => {}
            (Err(error), _) => errors.push(error.to_string()),
        }
    }
    Err(format!(
        "{MEASURED_WALL} of {} did not become a display mesh: {errors:?}",
        project.display()
    ))
}

/// Summed step timings and wall-clock time for meshing `count` generated walls.
fn mesh_generated_walls(count: u32) -> Result<(StepTimings, Duration), String> {
    let walls = generated_walls(count);
    let mut sum = StepTimings::default();
    let started = Instant::now();
    for wall in &walls {
        for solid in wall.layer_solids().map_err(|error| error.to_string())? {
            let (_, timings) = OpenCascadeEngine
                .tessellate_timed(&solid, &wall.entity_id)
                .map_err(|error| error.to_string())?;
            sum += timings;
        }
    }
    Ok((sum, started.elapsed()))
}

/// Walls of 4 m × 0.24 m × 2.8 m on a square grid with 6 m spacing, each turned by the
/// golden angle against the previous one. The grid grows with the square root of the
/// count, so the walls stay within `OpenCascadeEngine::MAX_EXTENT` for any count that
/// fits in memory.
fn generated_walls(count: u32) -> Vec<WallBody> {
    const SPACING: f64 = 6.0;
    const LENGTH: f64 = 4.0;
    let golden_angle = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let columns = f64::from(count).sqrt().ceil() as u32;
    (0..count)
        .map(|number| {
            let start = [
                f64::from(number % columns) * SPACING,
                f64::from(number / columns) * SPACING,
                0.0,
            ];
            let (sin, cos) = (f64::from(number) * golden_angle).sin_cos();
            WallBody {
                openings: Vec::new(),
                entity_id: format!("generated-{number}"),
                axis_start: start,
                axis_end: [start[0] + LENGTH * cos, start[1] + LENGTH * sin, 0.0],
                arc_angle: 0.0,
                layer_thicknesses: vec![0.24],
                layer_materials: vec![None],
                layer_priorities: Vec::new(),
                height: 2.8,
                reference_offset: 0.12,
                corners: Vec::new(),
                tees: Vec::new(),
                layer_kinds: Vec::new(),
                inclination: 0.0,
            }
        })
        .collect()
}

/// Writes the display mesh as `<entity id>.json` next to the executable.
fn write_buffer_geometry(mesh: &DisplayMesh) -> Result<PathBuf, String> {
    let executable = std::env::current_exe()
        .map_err(|error| format!("could not locate the executable: {error}"))?;
    let path = executable.with_file_name(format!("{}.json", mesh.entity_id));
    let json = serde_json::to_string_pretty(&mesh.to_buffer_geometry_json())
        .map_err(|error| format!("could not serialise {}: {error}", mesh.entity_id))?;
    std::fs::write(&path, json)
        .map_err(|error| format!("could not write {}: {error}", path.display()))?;
    Ok(path)
}

/// [`OpenCascadeEngine`] for `wall_meshes` that keeps the step timings of
/// [`MEASURED_WALL`] once it has become a display mesh.
#[derive(Default)]
struct TimingEngine {
    measured_wall: Cell<Option<StepTimings>>,
}

impl GeometryEngine for TimingEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let (mesh, timings) = OpenCascadeEngine.tessellate_timed(solid, entity_id)?;
        if entity_id == MEASURED_WALL {
            self.measured_wall.set(Some(timings));
        }
        Ok(mesh)
    }

    fn geometry_version(&self) -> u32 {
        OpenCascadeEngine.geometry_version()
    }
}

fn print_timings(label: &str, timings: StepTimings) {
    print_row(
        label,
        [
            timings.solid,
            timings.triangulation,
            timings.conversion,
            timings.total(),
        ]
        .map(milliseconds),
    );
}

fn print_row<T: std::fmt::Display>(label: &str, cells: [T; 4]) {
    let [solid, triangulation, conversion, sum] = cells;
    println!("{label:<28}{solid:>14}{triangulation:>16}{conversion:>14}{sum:>14}");
}

fn milliseconds(duration: Duration) -> String {
    format!("{:.3} ms", duration.as_secs_f64() * 1e3)
}
