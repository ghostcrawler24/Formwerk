use std::path::Path;
use std::process::{Command, Output};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn run(command: &str, paths: &[&Path]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cad-agent-kernel"))
        .arg(command)
        .args(paths)
        .output()
        .expect("CLI should run")
}

fn assert_output(output: Output, exit_code: i32, stdout: &str, stderr: &str) {
    assert_eq!(output.status.code(), Some(exit_code), "{output:?}");
    assert_eq!(String::from_utf8(output.stdout).unwrap(), stdout);
    assert_eq!(String::from_utf8(output.stderr).unwrap(), stderr);
}

#[test]
fn non_directory_input_exits_two_with_only_a_loading_error_on_stderr() {
    let fixture = ProjectFixture::new();
    let file = fixture.path().join("project.json");
    assert_output(
        run("validate", &[&file]),
        2,
        "",
        &format!(
            "Validation could not run: {} is not a project directory\n",
            file.display()
        ),
    );
    for paths in [
        [file.as_path(), fixture.path()],
        [fixture.path(), file.as_path()],
    ] {
        assert_output(
            run("summarize", &paths),
            2,
            "",
            &format!(
                "Change summary could not run: {} is not a project directory\n",
                file.display()
            ),
        );
    }
}

#[test]
fn invalid_utf8_exits_two_as_a_read_failure_instead_of_a_json_validation_result() {
    let valid = ProjectFixture::new();
    let unreadable = ProjectFixture::new();
    unreadable.write("objects/wall-001/object.json", [0xff]);
    let file = unreadable.path().join("objects/wall-001/object.json");
    assert_output(
        run("validate", &[unreadable.path()]),
        2,
        "",
        &format!(
            "Validation could not run: could not read {}: stream did not contain valid UTF-8\n",
            file.display()
        ),
    );
    for paths in [
        [unreadable.path(), valid.path()],
        [valid.path(), unreadable.path()],
    ] {
        assert_output(
            run("summarize", &paths),
            2,
            "",
            &format!(
                "Change summary could not run: could not read {}: stream did not contain valid UTF-8\n",
                file.display()
            ),
        );
    }
}

#[test]
fn malformed_json_exits_one_for_validation_but_still_allows_a_summary_with_exit_zero() {
    let valid = ProjectFixture::new();
    let malformed = ProjectFixture::new();
    malformed.write(
        "objects/wall-001/object.json",
        "{\"id\":\"wall-001\", broken\n",
    );
    assert_output(
        run("validate", &[malformed.path()]),
        1,
        "",
        "Validation failed.\nobjects/wall-001/object.json: error: Project Record must contain valid JSON\n",
    );
    assert_output(
        run("summarize", &[valid.path(), malformed.path()]),
        0,
        "Change Summary\n- Deleted 3D Object wall-001\n  status: valid\n  records: objects/wall-001/object.json -> <none>\n",
        "",
    );
}
