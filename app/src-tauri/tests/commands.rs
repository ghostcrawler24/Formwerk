//! The commands that only forward to the orchestrator come from the macro in
//! `src/commands.rs`, one line each. Called through the IPC as the UI calls them, with the
//! backend thread as state of the app, they put a job into its queue, run the operation of the
//! orchestrator there and answer its result, an error as the `ErrorMessage` of the UI; the
//! caller waits for none of it (#501). The queue itself, and everything beyond, is tested at
//! the orchestrator's seam (ADR 0001, Seam B). `meshes` is written by hand and answers raw bytes,
//! beside the queue (#619).

use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use application_orchestrator::{BackendThread, FoundMeshes, Orchestrator};
use formwerk_desktop::{TestOverrides, commands};
use geometry_occt::OpenCascadeEngine;
use serde_json::{Value, json};
use tauri::ipc::{CallbackFn, InvokeBody, InvokeResponse, InvokeResponseBody};
use tauri::test::{INVOKE_KEY, MockRuntime, mock_builder, mock_context, noop_assets};
use tauri::webview::InvokeRequest;
use tauri::{Manager, WebviewWindow, WebviewWindowBuilder};
use version_control_git::GitVersionControl;

/// A temporary folder with an empty project folder and a user-local data folder, removed on
/// drop.
struct Folders {
    temporary: PathBuf,
}

impl Folders {
    fn new() -> Self {
        static NEXT_ID: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let temporary = std::env::temp_dir().join(format!(
            "formwerk-desktop-commands-{}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(temporary.join("Haus")).expect("the project folder should be created");
        Self { temporary }
    }

    fn project(&self) -> PathBuf {
        self.temporary.join("Haus")
    }

    fn user_data(&self) -> PathBuf {
        self.temporary.join("user-data")
    }
}

impl Drop for Folders {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.temporary);
    }
}

/// Longer than any command of these tests takes.
const LIMIT: Duration = Duration::from_secs(20);

/// An app with the backend thread as its state, as `run` manages it, and the window whose
/// webview calls the commands.
struct TestApp {
    app: tauri::App<MockRuntime>,
    window: WebviewWindow<MockRuntime>,
}

/// The answer of a command as the UI gets it: the value, or the error of the promise.
type Answer = Result<Value, Value>;

impl TestApp {
    fn new(folders: &Folders) -> Self {
        Self::with(folders, TestOverrides::default())
    }

    fn with(folders: &Folders, overrides: TestOverrides) -> Self {
        let mut context = mock_context(noop_assets());
        let configuration: Value =
            serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        context.config_mut().plugins.0.insert(
            "updater".to_string(),
            configuration["plugins"]["updater"].clone(),
        );
        let app = mock_builder()
            .plugin(tauri_plugin_updater::Builder::new().build())
            .invoke_handler(commands::with_meshes(tauri::generate_handler![
                commands::recent_projects,
                commands::create_project,
                commands::project_state,
                commands::close_project,
                commands::change_cad_attributes,
                commands::create_wall,
                commands::check_for_update,
            ]))
            .build(context)
            .expect("the app should be built");
        app.manage(BackendThread::start(Orchestrator::new(
            Box::new(OpenCascadeEngine),
            Box::new(GitVersionControl),
            folders.user_data(),
        )));
        app.manage(overrides);
        let window = WebviewWindowBuilder::new(&app, "main", Default::default())
            .build()
            .expect("the window should be built");
        Self { app, window }
    }

    /// Calls `command` as the webview does, on this thread as the main thread of the app;
    /// `answered` gets its name and answer.
    fn send(&self, command: &str, arguments: Value, answered: &Sender<(String, Answer)>) {
        let answered = answered.clone();
        self.invoke(command, arguments, move |command, response| {
            let answer = match response {
                InvokeResponse::Ok(InvokeResponseBody::Json(json)) => {
                    Ok(serde_json::from_str(&json).expect("the answer is JSON"))
                }
                InvokeResponse::Ok(InvokeResponseBody::Raw(_)) => panic!("no JSON"),
                InvokeResponse::Err(error) => Err(error.0),
            };
            let _ = answered.send((command, answer));
        });
    }

    /// Calls `meshes` for `keys` and waits for its raw bytes.
    fn meshes(&self, keys: &[&str]) -> Vec<u8> {
        let (answered, answer) = channel();
        self.invoke("meshes", json!({ "keys": keys }), move |_, response| {
            let InvokeResponse::Ok(InvokeResponseBody::Raw(bytes)) = response else {
                panic!("the answer is raw bytes");
            };
            let _ = answered.send(bytes);
        });
        answer
            .recv_timeout(LIMIT / 2)
            .expect("the command answers without waiting for the queue")
    }

    /// Calls `command` as the webview does; `respond` gets its name and what goes back.
    fn invoke(
        &self,
        command: &str,
        arguments: Value,
        respond: impl FnOnce(String, InvokeResponse) + Send + 'static,
    ) {
        let url = if cfg!(any(windows, target_os = "android")) {
            "http://tauri.localhost"
        } else {
            "tauri://localhost"
        };
        let request = InvokeRequest {
            cmd: command.to_string(),
            callback: CallbackFn(0),
            error: CallbackFn(1),
            url: url.parse().unwrap(),
            body: InvokeBody::Json(arguments),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        };
        let webview: &tauri::Webview<MockRuntime> = self.window.as_ref();
        webview.clone().on_message(
            request,
            Box::new(move |_, command, response, _, _| respond(command, response)),
        );
    }

    /// Calls `command` and waits for its answer.
    fn call(&self, command: &str, arguments: Value) -> Answer {
        let (answered, answers) = channel();
        self.send(command, arguments, &answered);
        next(&answers).1
    }

    /// Keeps the backend thread busy until what it gives is dropped.
    fn hold_the_backend(&self) -> Sender<()> {
        let (release, held) = channel::<()>();
        self.app.state::<BackendThread>().run(
            move |_| {
                let _ = held.recv_timeout(LIMIT);
            },
            |_| {},
        );
        release
    }
}

fn next(answers: &Receiver<(String, Answer)>) -> (String, Answer) {
    answers.recv_timeout(LIMIT).expect("the command answers")
}

#[test]
fn a_command_from_the_macro_hands_back_the_error_of_the_orchestrator_as_error_message() {
    let folders = Folders::new();
    let app = TestApp::new(&folders);

    assert_eq!(
        app.call("project_state", json!({})),
        Err(json!({ "message": "Es ist kein Projekt geöffnet." }))
    );
}

#[test]
fn commands_run_and_answer_in_the_order_they_are_called_and_the_caller_waits_for_none() {
    let folders = Folders::new();
    let app = TestApp::new(&folders);
    let (answered, answers) = channel();

    // The first job takes long. Each call comes back all the same: this thread stands for the
    // main thread, which the window needs.
    let release = app.hold_the_backend();
    app.send(
        "create_project",
        json!({ "folder": folders.project() }),
        &answered,
    );
    app.send(
        "change_cad_attributes",
        json!({ "edits": [], "stepName": null }),
        &answered,
    );
    app.send("recent_projects", json!({}), &answered);
    app.send("close_project", json!({}), &answered);
    app.send("project_state", json!({}), &answered);
    assert!(answers.try_recv().is_err(), "no command ran yet");
    drop(release);

    let (command, created) = next(&answers);
    assert_eq!(command, "create_project");
    assert_eq!(created.unwrap()["name"], "Haus");
    let (command, changed) = next(&answers);
    assert_eq!(command, "change_cad_attributes");
    assert!(changed.is_ok(), "{changed:?}");
    let (command, recent) = next(&answers);
    assert_eq!(command, "recent_projects");
    assert_eq!(recent.unwrap()[0]["name"], "Haus");
    assert_eq!(
        next(&answers),
        ("close_project".to_string(), Ok(Value::Null))
    );
    let (command, after_closing) = next(&answers);
    assert_eq!(command, "project_state");
    assert!(after_closing.is_err());
}

/// Opening a large project keeps the backend thread busy for long (#614). A debug build asks
/// only the source of the test variable, here a server that answers its one request.
#[test]
fn the_check_for_an_update_answers_while_the_backend_is_busy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let _ = stream.read(&mut [0u8; 4096]);
        // No version newer than any: nothing to offer.
        stream
            .write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .unwrap();
    });
    let folders = Folders::new();
    let app = TestApp::with(
        &folders,
        TestOverrides {
            update_source: Some(format!("http://{address}/latest.json")),
            ..TestOverrides::default()
        },
    );
    let (answered, answers) = channel();

    let release = app.hold_the_backend();
    app.send("recent_projects", json!({}), &answered);
    app.send("check_for_update", json!({}), &answered);

    assert_eq!(
        next(&answers),
        ("check_for_update".to_string(), Ok(Value::Null))
    );
    drop(release);
    assert_eq!(next(&answers).0, "recent_projects");
}

#[test]
fn a_command_that_comes_after_the_app_began_to_close_is_refused() {
    let folders = Folders::new();
    let app = TestApp::new(&folders);

    drop(app.app.state::<BackendThread>().finish());

    let refused = app
        .call("create_project", json!({ "folder": folders.project() }))
        .unwrap_err();
    assert_eq!(
        refused["message"],
        "Die Aktion wurde durch einen internen Fehler abgebrochen."
    );
    assert_eq!(fs::read_dir(folders.project()).unwrap().count(), 0);
}

#[test]
fn meshes_answers_the_bytes_of_the_mesh_store_while_a_long_command_runs() {
    let folders = Folders::new();
    let app = TestApp::new(&folders);
    let folder = json!({ "folder": folders.project() });
    app.call("create_project", folder).unwrap();
    let wall = json!({
        "baseStorey": "storey-ground",
        "start": [0.0, 0.0],
        "end": [4.0, 0.0],
        "parameters": [
            { "key": "height", "value": 2.8 },
            { "key": "thickness", "value": 0.24 },
        ],
        "connections": { "start": [], "end": [] },
    });
    let created = app.call("create_wall", json!({ "wall": wall })).unwrap();
    assert_eq!(created["status"], "accepted", "{}", created["message"]);
    let mesh = &created["state"]["allStoreysScene"]["meshes"][0];
    let key = mesh["meshKey"].as_str().expect("the wall has a mesh");
    for numbers in ["positions", "normals", "indices", "groups"] {
        assert!(
            mesh.get(numbers).is_none(),
            "the state only names it: {mesh}"
        );
    }

    let release = app.hold_the_backend();
    let bytes = app.meshes(&[key, "unknown"]);
    drop(release);

    let found = FoundMeshes::from_bytes(&bytes).unwrap();
    assert_eq!(found.missing, ["unknown"]);
    let [(found_key, geometry)] = &found.meshes[..] else {
        panic!("one key gives one mesh: {found:?}");
    };
    assert_eq!(found_key, key);
    // A box: six faces of two triangles, twelve edges.
    assert_eq!(geometry.indices.len(), 36);
    assert_eq!(geometry.edges.len(), 12 * 6);
}

/// Runs [`a_few_commands`] in a process of its own with `FORMWERK_PROFILE` as `profile` and
/// gives the entries of the profile lines on its stderr.
fn profile_of_a_few_commands(profile: Option<&str>) -> Vec<Value> {
    let mut process = Command::new(std::env::current_exe().expect("this test program has a path"));
    process.args(["--exact", "a_few_commands", "--nocapture"]);
    match profile {
        Some(value) => process.env("FORMWERK_PROFILE", value),
        None => process.env_remove("FORMWERK_PROFILE"),
    };
    let output = process.output().expect("this test program should start");
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("1 passed"),
        "{output:?}"
    );
    String::from_utf8(output.stderr)
        .expect("the log is UTF-8")
        .lines()
        .filter_map(|line| line.strip_prefix("formwerk-profile "))
        .map(|json| serde_json::from_str(json).expect("a profile line holds JSON"))
        .collect()
}

/// The commands whose profile the tests below read, from the macro and written by hand.
#[test]
fn a_few_commands() {
    let folders = Folders::new();
    let app = TestApp::new(&folders);

    assert_eq!(app.call("recent_projects", json!({})), Ok(json!([])));
    assert!(app.call("project_state", json!({})).is_err());
    let folder = json!({ "folder": folders.project() });
    assert!(app.call("create_project", folder).is_ok());
    let edits = json!({ "edits": [], "stepName": null });
    assert!(app.call("change_cad_attributes", edits).is_ok());
    assert_eq!(app.call("close_project", json!({})), Ok(Value::Null));
    assert_eq!(app.meshes(&[]).len(), 40);
}

#[test]
fn with_the_profile_each_command_writes_a_line_with_the_size_of_its_answer() {
    let entries = profile_of_a_few_commands(Some("1"));

    assert_eq!(
        entries
            .iter()
            .map(|entry| entry["action"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "recent_projects",
            "project_state",
            "create_project",
            "change_cad_attributes",
            "close_project",
            "meshes"
        ]
    );
    let bytes = |index: usize| entries[index]["answerBytes"].as_u64().unwrap();
    assert_eq!(bytes(0), "[]".len() as u64);
    assert_eq!(
        bytes(1),
        r#"{"message":"Es ist kein Projekt geöffnet."}"#.len() as u64
    );
    assert!(bytes(2) > 500, "a project state is longer: {}", bytes(2));
    assert_eq!(bytes(4), "null".len() as u64);
    assert_eq!(bytes(5), 40, "12 bytes and a header of 26, filled up");
    let stages = entries[2]["stages"].as_array().unwrap();
    assert_eq!(stages[6]["stage"], "json");
    assert_eq!(stages[6]["count"], 1);
    assert_eq!(stages[4]["count"], 1, "one project state: {stages:?}");
}

#[test]
fn without_the_profile_no_command_writes_a_line() {
    assert_eq!(profile_of_a_few_commands(None), Vec::<Value>::new());
    assert_eq!(profile_of_a_few_commands(Some("0")), Vec::<Value>::new());
}

#[test]
fn the_app_reports_the_version_of_its_crate() {
    assert_eq!(commands::app_version(), env!("CARGO_PKG_VERSION"));
}

/// Without a version of its own, Tauri gives the app and its installer the one of the crate.
#[test]
fn the_tauri_config_names_no_version_of_its_own() {
    for config in [
        include_str!("../tauri.conf.json"),
        include_str!("../tauri.macos.conf.json"),
        include_str!("../tauri.windows.conf.json"),
    ] {
        assert!(!config.contains("\"version\""), "{config}");
    }
}

/// What the installers promise (#527, #528): Windows without administrator rights and with
/// everything a fresh computer lacks, macOS from version 11 on.
#[test]
fn the_installers_are_configured_as_promised() {
    let windows: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.windows.conf.json")).unwrap();
    let macos: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.macos.conf.json")).unwrap();

    let setup = &windows["bundle"]["windows"];
    assert_eq!(windows["bundle"]["targets"], serde_json::json!(["nsis"]));
    assert_eq!(setup["nsis"]["installMode"], "currentUser");
    assert_eq!(setup["bundleVCRuntime"], true);
    assert_eq!(setup["webviewInstallMode"]["type"], "embedBootstrapper");
    assert_eq!(macos["bundle"]["macOS"]["minimumSystemVersion"], "11.0");
}
