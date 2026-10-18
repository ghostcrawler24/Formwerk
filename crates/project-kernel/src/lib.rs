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
