//! Measurement command of the geometry crate (not a test): how fast does display geometry
//! for three.js come out of OpenCascade?
//!
//! ```text
//! cargo run --release -p geometry --example measure [-- <number of walls>]
//! ```
//!
//! Times one wall (`wall-001` of `fixtures/minimal-valid-project`, read through the
//! Project Kernel; the first wall the process meshes) and N generated walls (default
//! 1000), split into solid, triangulation and conversion into flat sequences. Writes the
//! display mesh of `wall-001` as three.js `BufferGeometry` JSON next to the executable,
//! inside the ignored `target/` directory, and prints its path.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use geometry::{
    DisplayMesh, GeometryEngine, GeometryError, OpenCascadeEngine, StepTimings, StraightWall,
    wall_meshes,
};
use project_kernel::load_project;

const DEFAULT_WALL_COUNT: usize = 1000;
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
    print_timings(
        "  per wall",
        StepTimings {
            solid: all_walls.solid.div_f64(wall_count as f64),
            triangulation: all_walls.triangulation.div_f64(wall_count as f64),
            conversion: all_walls.conversion.div_f64(wall_count as f64),
        },
    );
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
fn wall_count() -> Result<usize, String> {
    match std::env::args().nth(1) {
        None => Ok(DEFAULT_WALL_COUNT),
        Some(argument) => argument
            .parse()
            .ok()
            .filter(|&count| count > 0)
            .ok_or_else(|| {
                format!(
                    "expected a positive number of walls, got `{argument}`\n\
                     usage: cargo run --release -p geometry --example measure [-- <number of walls>]"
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
    for result in wall_meshes(&engine, &snapshot) {
        match result {
            Ok(mesh) if mesh.entity_id == MEASURED_WALL => {
                let timings = engine.timings.borrow()[MEASURED_WALL];
                return Ok((mesh, timings));
            }
            Ok(_) => {}
            Err(error) => errors.push(error.to_string()),
        }
    }
    Err(format!(
        "{MEASURED_WALL} of {} did not become a display mesh: {errors:?}",
        project.display()
    ))
}

/// Summed step timings and wall-clock time for meshing `count` generated walls.
fn mesh_generated_walls(count: usize) -> Result<(StepTimings, Duration), String> {
    let walls = generated_walls(count);
    let mut sum = StepTimings::default();
    let started = Instant::now();
    for wall in &walls {
        let (_, timings) = OpenCascadeEngine
            .wall_mesh_timed(wall)
            .map_err(|error| error.to_string())?;
        sum.solid += timings.solid;
        sum.triangulation += timings.triangulation;
        sum.conversion += timings.conversion;
    }
    Ok((sum, started.elapsed()))
}

/// Walls of 4 m × 0.24 m × 2.8 m on a square grid with 6 m spacing, each turned by the
/// golden angle against the previous one. The grid grows with the square root of the
/// count, so the walls stay within `OpenCascadeEngine::MAX_EXTENT` for any count that
/// fits in memory.
fn generated_walls(count: usize) -> Vec<StraightWall> {
    const SPACING: f64 = 6.0;
    const LENGTH: f64 = 4.0;
    let golden_angle = std::f64::consts::PI * (3.0 - 5.0_f64.sqrt());
    let columns = (count as f64).sqrt().ceil() as usize;
    (0..count)
        .map(|number| {
            let start = [
                (number % columns) as f64 * SPACING,
                (number / columns) as f64 * SPACING,
                0.0,
            ];
            let (sin, cos) = (number as f64 * golden_angle).sin_cos();
            StraightWall {
                entity_id: format!("generated-{number}"),
                axis_start: start,
                axis_end: [start[0] + LENGTH * cos, start[1] + LENGTH * sin, 0.0],
                thickness: 0.24,
                height: 2.8,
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

/// [`OpenCascadeEngine`] that keeps the step timings of every wall it meshes, so that
/// `wall_meshes` can drive it.
#[derive(Default)]
struct TimingEngine {
    timings: RefCell<HashMap<String, StepTimings>>,
}

impl GeometryEngine for TimingEngine {
    fn wall_mesh(&self, wall: &StraightWall) -> Result<DisplayMesh, GeometryError> {
        let (mesh, timings) = OpenCascadeEngine.wall_mesh_timed(wall)?;
        self.timings
            .borrow_mut()
            .insert(wall.entity_id.clone(), timings);
        Ok(mesh)
    }
}

fn print_timings(label: &str, timings: StepTimings) {
    let sum = timings.solid + timings.triangulation + timings.conversion;
    print_row(
        label,
        [
            timings.solid,
            timings.triangulation,
            timings.conversion,
            sum,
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
