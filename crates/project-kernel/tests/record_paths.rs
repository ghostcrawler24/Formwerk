//! Project Record paths look the same on every operating system: relative to the
//! project folder and joined with `/`, never with the Windows separator `\`.

use std::path::Path;

use project_kernel::{
    ChangeSummary, ProjectSnapshot, ValidationReport, ValidationSeverity, load_project,
    summarize_project_change, validate_project,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const WINDOW: &str = "objects/wall-001/window-001.json";
const VIEW: &str = "views/view-ground-plan/view.json";
const ANNOTATION: &str = "views/view-ground-plan/annotations/annotation-stale-wall-note.json";
const OVERRIDE: &str = "views/view-ground-plan/overrides/override-stale-wall-graphics.json";

#[test]
fn nested_project_record_paths_are_relative_and_joined_with_forward_slashes() {
    let NestedProject {
        snapshot,
        report,
        summary,
    } = load_nested_project();

    assert_eq!(
        snapshot
            .records()
            .iter()
            .map(|record| text(record.relative_path()))
            .collect::<Vec<_>>(),
        [
            "cad/layers.json",
            "objects/wall-001/object.json",
            WINDOW,
            "project.json",
            "storeys.json",
            ANNOTATION,
            OVERRIDE,
            VIEW,
        ]
    );
    let index_path = |id| text(snapshot.index().entity(id).unwrap().record_path());
    assert_eq!(index_path("window-001"), WINDOW);
    assert_eq!(index_path("view-ground-plan"), VIEW);
    assert_eq!(index_path("annotation-stale-wall-note"), ANNOTATION);
    assert_eq!(index_path("override-stale-wall-graphics"), OVERRIDE);
    assert_eq!(
        report
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Warning)
            .map(|diagnostic| text(diagnostic.path().unwrap()))
            .collect::<Vec<_>>(),
        [ANNOTATION, OVERRIDE]
    );
    let change_entry = |id| {
        summary
            .entries()
            .iter()
            .find(|entry| entry.entity_id() == id)
            .unwrap_or_else(|| panic!("expected Change Entry for {id}, got {summary:?}"))
    };
    assert_eq!(
        change_entry("window-001").record_paths().after().map(text),
        Some(WINDOW)
    );
    assert_eq!(
        change_entry("annotation-stale-wall-note")
            .warning_references()
            .iter()
            .map(|warning| text(warning.record_path()))
            .collect::<Vec<_>>(),
        [ANNOTATION]
    );
}

#[test]
fn no_handed_out_project_record_path_or_message_contains_a_backslash() {
    let NestedProject {
        snapshot,
        report,
        summary,
    } = load_nested_project();

    let mut handed_out: Vec<&Path> = Vec::new();
    handed_out.extend(
        snapshot
            .project_metadata()
            .map(|metadata| metadata.record_path()),
    );
    handed_out.extend(snapshot.storeys().iter().map(|storey| storey.record_path()));
    handed_out.extend(snapshot.objects().iter().map(|object| object.record_path()));
    handed_out.extend(snapshot.views().iter().map(|view| view.record_path()));
    handed_out.extend(
        snapshot
            .annotation_objects()
            .iter()
            .map(|annotation| annotation.record_path()),
    );
    handed_out.extend(
        snapshot
            .view_overrides()
            .iter()
            .map(|view_override| view_override.record_path()),
    );
    handed_out.extend(snapshot.index().entities().map(|entry| entry.record_path()));
    handed_out.extend(
        report
            .diagnostics()
            .iter()
            .filter_map(|diagnostic| diagnostic.path()),
    );
    for entry in summary.entries() {
        handed_out.extend(entry.record_paths().before());
        handed_out.extend(entry.record_paths().after());
        handed_out.extend(
            entry
                .warning_references()
                .iter()
                .map(|warning| warning.record_path()),
        );
    }
    let with_backslash = handed_out
        .into_iter()
        .filter(|path| text(path).contains('\\'))
        .collect::<Vec<_>>();
    assert!(with_backslash.is_empty(), "{with_backslash:?}");
    let messages_with_backslash = report
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.message())
        .filter(|message| message.contains('\\'))
        .collect::<Vec<_>>();
    assert!(
        messages_with_backslash.is_empty(),
        "{messages_with_backslash:?}"
    );
}

/// The nested project, its Validation Report and its Change Summary against the
/// minimal project.
struct NestedProject {
    snapshot: ProjectSnapshot,
    report: ValidationReport,
    summary: ChangeSummary,
}

/// Adds a hosted window and a View with an Annotation Object and a View Override
/// (both carry a Validation Warning) in nested folders to the minimal project.
fn load_nested_project() -> NestedProject {
    let before = ProjectFixture::new();
    let after = ProjectFixture::new();
    for (path, text) in [
        (
            WINDOW,
            include_str!(
                "../../../fixtures/valid-wall-hosted-opening/objects/wall-001/window-001.json"
            ),
        ),
        (
            VIEW,
            include_str!(
                "../../../fixtures/stale-documentation-warning/views/view-ground-plan/view.json"
            ),
        ),
        (
            ANNOTATION,
            include_str!(
                "../../../fixtures/stale-documentation-warning/views/view-ground-plan/annotations/annotation-stale-wall-note.json"
            ),
        ),
        (
            OVERRIDE,
            include_str!(
                "../../../fixtures/stale-documentation-warning/views/view-ground-plan/overrides/override-stale-wall-graphics.json"
            ),
        ),
    ] {
        after.write(path, text);
    }
    let before = load_project(before.path()).expect("minimal project should load");
    let snapshot = load_project(after.path()).expect("nested project should load");
    let report = validate_project(&snapshot);
    let summary = summarize_project_change(&before, &snapshot);
    NestedProject {
        snapshot,
        report,
        summary,
    }
}

fn text(path: &Path) -> &str {
    path.to_str().expect("Project Record paths are UTF-8")
}
