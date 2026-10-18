use std::fs;
use std::io::ErrorKind;
use std::path::Path;

mod change_application;
mod change_summary;
mod creation;
mod derivation;
mod numerical_interpretation;
mod representation;
mod validation;
mod writing;

pub use change_application::{ChangeOutcome, ChangeStatus, NewWall, ProjectChange, apply_change};
pub use change_summary::{
    ChangeEntry, ChangeOperation, ChangeRecordPaths, ChangeSummary, WarningReference,
    summarize_project_change,
};
pub use creation::create_project;
pub use derivation::{
    BoundingBox, DerivedOutputKind, DerivedOutputMetadata, DerivedProjectOutputs,
    GeneratedViewGeometry, ObjectBoundingGeometry, QuantitySummary, WallParameters,
    derive_project_outputs, derive_wall_parameters,
};
pub use representation::{
    AnnotationObject, Asset, EntityKind, Object3d, ProjectIndex, ProjectIndexEntry,
    ProjectKernelError, ProjectMetadata, ProjectRecord, ProjectSnapshot, ProvenanceLog, Storey,
    View, ViewOverride, load_project,
};
pub use validation::{
    ValidationDiagnostic, ValidationReport, ValidationSeverity, ValidationStatus, validate_project,
};

pub fn validate_project_path(
    source: impl AsRef<Path>,
) -> Result<ValidationReport, ProjectKernelError> {
    let snapshot = load_project(source)?;
    Ok(validate_project(&snapshot))
}

/// Required Project Records (`project.json`, `storeys.json`) that the folder `source`
/// lacks, in the order [`validate_project`] reports them. A folder that lacks any of them
/// is no Formwerk project. Only these paths are looked up, so the question is cheap for
/// any folder; whether the records are valid is up to validation.
pub fn missing_required_records(
    source: impl AsRef<Path>,
) -> Result<Vec<&'static str>, ProjectKernelError> {
    let root = source.as_ref();
    let metadata = fs::metadata(root).map_err(|source| ProjectKernelError::ReadPath {
        path: root.to_path_buf(),
        source,
    })?;
    if !metadata.is_dir() {
        return Err(ProjectKernelError::NotDirectory {
            path: root.to_path_buf(),
        });
    }

    let mut missing = Vec::new();
    for relative_path in validation::REQUIRED_PROJECT_RECORDS {
        let path = root.join(relative_path);
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => missing.push(relative_path),
            Err(error) if error.kind() == ErrorKind::NotFound => missing.push(relative_path),
            Err(source) => return Err(ProjectKernelError::ReadPath { path, source }),
        }
    }
    Ok(missing)
}

pub fn format_project_record_path(path: &Path) -> String {
    let components = path
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .filter(|component| !component.is_empty())
        .collect::<Vec<_>>();

    if components.is_empty() {
        ".".to_string()
    } else {
        components.join("/")
    }
}
