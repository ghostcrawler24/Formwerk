use std::path::PathBuf;
use std::process::Command;

#[test]
fn validate_command_succeeds_for_the_minimal_fixture() {
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("validate")
        .arg(minimal_fixture_path())
        .output()
        .expect("validate command should run");

    assert!(
        output.status.success(),
        "expected validate command to succeed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Validation succeeded.\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

#[test]
fn validate_command_reports_invalid_fixture_errors() {
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("validate")
        .arg(fixture_path("invalid-object-type"))
        .output()
        .expect("validate command should run");

    assert!(
        !output.status.success(),
        "expected validate command to fail\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Validation failed.\nobjects/wall-001/object.json: error: Project Entity wall-001: object type roof is not part of the MVP object type set\n"
    );
}

#[test]
fn validate_command_reports_invalid_hosted_subblock_errors_deterministically() {
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("validate")
        .arg(fixture_path("invalid-hosted-subblock"))
        .output()
        .expect("validate command should run");

    assert!(
        !output.status.success(),
        "expected validate command to fail\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Validation failed.\nobjects/slab-001/door-slab-001.json: error: Project Entity door-slab-001: door subblock door-slab-001 requires a wall host, got slab host slab-001\nobjects/wall-001/window-missing-host.json: error: Project Entity window-missing-host: subblock window-missing-host references missing host Block wall-missing\nobjects/wall-001/window-outside-wall.json: warning: Project Entity window-outside-wall: window opening window-outside-wall extends beyond host wall length 4\nobjects/wall-001/window-outside-wall.json: warning: Project Entity window-outside-wall: window opening window-outside-wall extends beyond host wall height 2.8\n"
    );
}

#[test]
fn validate_command_reports_missing_asset_references_deterministically() {
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("validate")
        .arg(fixture_path("invalid-missing-asset-reference"))
        .output()
        .expect("validate command should run");

    assert!(
        !output.status.success(),
        "expected validate command to fail\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "");
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Validation failed.\nobjects/generic-chair-001/object.json: error: Project Entity generic-chair-001: genericObject generic-chair-001 references missing Asset asset-missing\n"
    );
}

#[test]
fn validate_command_reports_warnings_deterministically_without_failing() {
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("validate")
        .arg(fixture_path("stale-documentation-warning"))
        .output()
        .expect("validate command should run");

    assert!(
        output.status.success(),
        "expected validate command to succeed with warnings\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Validation succeeded with warnings.\nviews/view-ground-plan/annotations/annotation-stale-wall-note.json: warning: Project Entity annotation-stale-wall-note: annotation annotation-stale-wall-note is stale: related 3D Object wall-001 changed\nviews/view-ground-plan/overrides/override-stale-wall-graphics.json: warning: Project Entity override-stale-wall-graphics: view override override-stale-wall-graphics is stale: related 3D Object wall-001 changed\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

#[test]
fn summarize_command_reports_deterministic_entity_changes() {
    let output = Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg("summarize")
        .arg(fixture_path("minimal-valid-project"))
        .arg(fixture_path("valid-wall-hosted-opening"))
        .output()
        .expect("summarize command should run");

    assert!(
        output.status.success(),
        "expected summarize command to succeed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "Change Summary\n- Updated 3D Object wall-001\n  status: valid\n  parameter: name: \"Reference Wall\" -> \"Wall With Hosted Openings\"\n  records: objects/wall-001/object.json -> objects/wall-001/object.json\n- Created 3D Object door-001 hosted by wall-001\n  status: valid\n  warning: objects/wall-001/door-001.json: door door-001 has a clear width of 0.78 m, below the minimum of 0.8 m\n  records: <none> -> objects/wall-001/door-001.json\n- Created 3D Object window-001 hosted by wall-001\n  status: valid\n  records: <none> -> objects/wall-001/window-001.json\n"
    );
    assert_eq!(String::from_utf8_lossy(&output.stderr), "");
}

fn minimal_fixture_path() -> PathBuf {
    fixture_path("minimal-valid-project")
}

fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
}
