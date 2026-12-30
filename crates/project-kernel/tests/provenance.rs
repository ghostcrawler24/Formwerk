//! Provenance Log der KI (#227) at Seam A (ADR 0001): the kernel reads the lines of the
//! files under `provenance/ai/` as typed entries (order and result) instead of only
//! counting them; a line that is no valid entry is a Validation Warning at the Provenance
//! Log. The count of lines stays for every Provenance Log. The AI writes its entries with
//! [`write_ai_provenance`], a file per order, without an Undo Step.

use std::path::Path;

use project_kernel::{
    ChangeOperation, ProjectKernelError, ProvenanceDecision, ProvenanceEntry, ProvenanceMode,
    ProvenancePatch, ProvenanceResult, ProvenanceResultEntry, ProvenanceTokens, ValidationSeverity,
    ValidationStatus, load_project, validate_project, write_ai_provenance,
};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// One valid line, as the orchestrator writes it.
const LINE: &str = r#"{"time":"2026-10-24T14:03:22Z","provider":"claude","model":"claude-opus-5-5","mode":"approval","request":"Lege eine Wand an, parallel zu #wall-001","result":{"entries":[{"entityId":"wall-002","operation":"created","decision":"accepted","title":"Wand anlegen"},{"entityId":"wall-003","operation":"created","decision":"rejected","title":"Wand anlegen"},{"operation":null,"decision":"blocked","title":"Wand verschieben","message":"Das Fenster window-001 ist für die KI gesperrt"}]},"repairAttempts":1,"tokens":{"input":1200,"output":340}}"#;

fn warnings(fixture: &ProjectFixture) -> Vec<(Option<String>, String)> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Warning)
        .map(|diagnostic| {
            (
                diagnostic
                    .path()
                    .map(|path| path.to_string_lossy().replace('\\', "/")),
                diagnostic.message().to_string(),
            )
        })
        .collect()
}

#[test]
fn a_valid_line_is_read_with_its_order_and_result() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "provenance/ai/20261024-140322-a1b2c3.jsonl",
        format!("{LINE}\n"),
    );

    let snapshot = load_project(fixture.path()).unwrap();

    let logs = snapshot.provenance_logs();
    assert_eq!(logs.len(), 1);
    assert_eq!(
        logs[0].record_path(),
        Path::new("provenance/ai/20261024-140322-a1b2c3.jsonl")
    );
    assert_eq!(logs[0].entry_count(), 1, "the count of lines stays");
    assert_eq!(logs[0].invalid_lines(), []);
    assert_eq!(
        logs[0].entries(),
        [ProvenanceEntry {
            time: "2026-10-24T14:03:22Z".to_string(),
            provider: "claude".to_string(),
            model: Some("claude-opus-5-5".to_string()),
            mode: ProvenanceMode::Approval,
            request: "Lege eine Wand an, parallel zu #wall-001".to_string(),
            result: ProvenanceResult {
                entries: vec![
                    ProvenanceResultEntry {
                        entity_id: Some("wall-002".to_string()),
                        operation: Some(ChangeOperation::Created),
                        decision: ProvenanceDecision::Accepted,
                        title: "Wand anlegen".to_string(),
                        message: None,
                        patch: None,
                    },
                    ProvenanceResultEntry {
                        entity_id: Some("wall-003".to_string()),
                        operation: Some(ChangeOperation::Created),
                        decision: ProvenanceDecision::Rejected,
                        title: "Wand anlegen".to_string(),
                        message: None,
                        patch: None,
                    },
                    ProvenanceResultEntry {
                        entity_id: None,
                        operation: None,
                        decision: ProvenanceDecision::Blocked,
                        title: "Wand verschieben".to_string(),
                        message: Some("Das Fenster window-001 ist für die KI gesperrt".to_string()),
                        patch: None,
                    },
                ],
            },
            repair_attempts: 1,
            tokens: ProvenanceTokens {
                input: 1200,
                output: 340
            },
        }]
    );
    assert_eq!(warnings(&fixture), []);
}

/// An AI Patch (#513) keeps its file and its operations; a line of an earlier version has none.
#[test]
fn a_patch_of_the_ai_is_read_with_its_file_and_operations() {
    let fixture = ProjectFixture::new();
    let patch = r#""title":"Patch an cad/layers.json","patch":{"path":"cad/layers.json","operations":[{"op":"replace","path":"/entries/0/name","value":"Mauer"}]}}"#;
    let line = LINE.replacen(r#""title":"Wand anlegen"}"#, patch, 1);
    fixture.write(
        "provenance/ai/20261024-140322-a1b2c3.jsonl",
        format!("{line}\n"),
    );

    let snapshot = load_project(fixture.path()).unwrap();

    let entries = &snapshot.provenance_logs()[0].entries()[0].result.entries;
    assert_eq!(
        entries[0].patch,
        Some(ProvenancePatch {
            path: "cad/layers.json".to_string(),
            operations: serde_json::json!([
                { "op": "replace", "path": "/entries/0/name", "value": "Mauer" }
            ]),
        })
    );
    assert_eq!(entries[1].patch, None);
    assert_eq!(warnings(&fixture), []);
}

#[test]
fn a_broken_line_is_a_warning_at_the_log_and_the_other_lines_are_still_read() {
    let fixture = ProjectFixture::new();
    fixture.write(
        "provenance/ai/20261024-140322-a1b2c3.jsonl",
        format!("{LINE}\n\nnot JSON\n{{\"time\":\"2026-10-24T14:03:22Z\"}}\n"),
    );

    let snapshot = load_project(fixture.path()).unwrap();
    let log = &snapshot.provenance_logs()[0];

    assert_eq!(log.entry_count(), 3, "every nonblank line is counted");
    assert_eq!(log.entries().len(), 1);
    assert_eq!(
        log.invalid_lines()
            .iter()
            .map(|line| line.line)
            .collect::<Vec<_>>(),
        [3, 4],
        "lines are numbered from 1, blank ones included"
    );
    let report = validate_project(&snapshot);
    assert_eq!(report.status(), ValidationStatus::Valid, "a warning only");
    let warnings = warnings(&fixture);
    assert_eq!(warnings.len(), 2);
    assert_eq!(
        warnings[0].0.as_deref(),
        Some("provenance/ai/20261024-140322-a1b2c3.jsonl")
    );
    assert!(
        warnings[0]
            .1
            .starts_with("Provenance Log line 3 is not a valid AI entry"),
        "{}",
        warnings[0].1
    );
    assert!(
        warnings[1].1.starts_with("Provenance Log line 4 "),
        "{}",
        warnings[1].1
    );
}

#[test]
fn other_provenance_logs_stay_untyped_and_free_of_warnings() {
    let fixture = ProjectFixture::new();
    fixture.write("provenance.jsonl", "not JSON\n{\"id\":\"run\"}\n");
    fixture.write("provenance/nested/runs.jsonl", "also not JSON\n");

    let snapshot = load_project(fixture.path()).unwrap();

    for log in snapshot.provenance_logs() {
        assert_eq!(log.entries(), []);
        assert_eq!(log.invalid_lines(), []);
    }
    assert_eq!(warnings(&fixture), []);
}

fn entry(request: &str) -> ProvenanceEntry {
    ProvenanceEntry {
        time: "2026-10-24T14:03:22Z".to_string(),
        provider: "fake".to_string(),
        model: None,
        mode: ProvenanceMode::FullAccess,
        request: request.to_string(),
        result: ProvenanceResult {
            entries: Vec::new(),
        },
        repair_attempts: 0,
        tokens: ProvenanceTokens::default(),
    }
}

#[test]
fn a_written_entry_is_one_line_in_a_new_file_that_the_kernel_reads_back() {
    let fixture = ProjectFixture::new();
    let counters_before = std::fs::read(fixture.path().join("id-counters.json")).ok();
    let written = entry("Zeile 1\nZeile 2");

    let path = write_ai_provenance(fixture.path(), "20261024-140322-a1b2c3", &written).unwrap();

    assert_eq!(
        path,
        Path::new("provenance/ai/20261024-140322-a1b2c3.jsonl")
    );
    let text = std::fs::read_to_string(fixture.path().join(&path)).unwrap();
    assert_eq!(
        text.lines().count(),
        1,
        "a line break in the request is escaped"
    );
    assert!(text.ends_with('\n'));
    assert!(
        !text.contains("\"model\""),
        "no model: the field is left out"
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(snapshot.provenance_logs()[0].entries(), [written]);
    assert_eq!(
        std::fs::read(fixture.path().join("id-counters.json")).ok(),
        counters_before
    );
}

#[test]
fn an_entry_never_replaces_an_existing_file() {
    let fixture = ProjectFixture::new();
    write_ai_provenance(fixture.path(), "same", &entry("erste")).unwrap();

    let error = write_ai_provenance(fixture.path(), "same", &entry("zweite")).unwrap_err();

    assert!(
        matches!(error, ProjectKernelError::InvalidChange { .. }),
        "{error:?}"
    );
    let snapshot = load_project(fixture.path()).unwrap();
    assert_eq!(snapshot.provenance_logs()[0].entries()[0].request, "erste");
}
