//! Writes a project of a given size into a folder, to measure and demonstrate with (#492):
//!
//! ```text
//! cargo run --release -p project-kernel --example generate_project -- 1000 <folder>
//! ```

use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use project_kernel::{ValidationSeverity, load_project, validate_project};

mod generator;

const HELP: &str = "\
Aufruf: generate_project <Anzahl> <Ordner>

Schreibt ein Projekt mit <Anzahl> Elementen (mindestens 100) in <Ordner>, der leer oder
neu sein muss. Gezählt werden Wände, Decken und Öffnungen (Fenster und Türen zusammen),
im Verhältnis 420 : 81 : 740 auf drei Geschossen. Ohne Zufall: gleiche Anzahl, gleiche
Dateien. Danach lädt und prüft das Programm das Projekt und nennt die Dauer.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let parsed = match arguments.as_slice() {
        [elements, folder] => elements
            .parse::<usize>()
            .ok()
            .map(|elements| (elements, PathBuf::from(folder))),
        _ => None,
    };
    let Some((elements, folder)) = parsed else {
        eprintln!("{HELP}");
        return ExitCode::FAILURE;
    };

    let started = Instant::now();
    let composition = match generator::generate(&folder, elements) {
        Ok(composition) => composition,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "{elements} Elemente: {} Wände, {} Decken, {} Fenster, {} Türen",
        composition.walls, composition.slabs, composition.windows, composition.doors
    );
    println!("Erzeugt in {:.1} s", started.elapsed().as_secs_f64());

    let started = Instant::now();
    let report = match load_project(&folder) {
        Ok(snapshot) => validate_project(&snapshot),
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let errors = report
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .count();
    println!(
        "Geladen und geprüft in {:.1} s: {errors} Validation Errors, {} Warnings",
        started.elapsed().as_secs_f64(),
        report.diagnostics().len() - errors
    );
    if errors == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
