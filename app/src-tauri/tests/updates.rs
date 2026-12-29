//! The check for a new version (#529) against a local update source on the own computer (no
//! network): a higher version is offered, the same one is not, and no connection and invalid
//! update information are errors of their own. Which source a build asks is here too: a debug
//! build only the one of the test variable, a release build only the one of the
//! configuration.
//!
//! And the installing (#530): a package signed with the TEST key of `fixtures/updater` comes to
//! the step that installs it, one with a wrong or without a signature does not. No test starts
//! an installer or replaces anything: that step is a closure of the test. The installing
//! waits for everything that writes, in the queue of the backend thread and beside it.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use application_orchestrator::{BackendThread, JobAborted, Orchestrator};
use formwerk_desktop::updates::{
    AvailableUpdate, UpdateError, UpdateSource, check_for_update, install_update,
};
use formwerk_desktop::{Build, OffTheLock, TestOverrides};
use geometry_occt::OpenCascadeEngine;
use serde_json::{Value, json};
use tauri::Manager;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};
use version_control_git::GitVersionControl;

/// The address every release build asks (Entscheid 7c).
const LATEST_JSON: &str =
    "https://github.com/ghostcrawler24/Formwerk/releases/latest/download/latest.json";

/// `plugins.updater` of the configuration of the app.
fn updater_configuration() -> Value {
    let configuration: Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    configuration["plugins"]["updater"].clone()
}

/// The app without window, with the updater plugin as the app configures it.
fn app() -> tauri::App<MockRuntime> {
    app_configured(updater_configuration())
}

/// The app without window, with the updater plugin configured as `configuration` says.
fn app_configured(configuration: Value) -> tauri::App<MockRuntime> {
    let mut context = mock_context(noop_assets());
    context
        .config_mut()
        .plugins
        .0
        .insert("updater".to_string(), configuration);
    let app = mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .expect("the app should start with the updater configuration");
    // As the app: what writes the project, in the queue and beside it. No test opens a
    // project, so nothing comes into the folder.
    app.manage(BackendThread::start(Orchestrator::new(
        Box::new(OpenCascadeEngine),
        Box::new(GitVersionControl),
        std::env::temp_dir().join("formwerk-desktop-updates"),
    )));
    app.manage(OffTheLock::with_limit(LIMIT));
    app
}

/// How long the installing waits in these tests for an operation that runs.
const LIMIT: Duration = Duration::from_secs(3);

/// A server that answers its one request with `status` and `body` and returns its address as
/// the source of the update information.
fn serve(status: &str, body: String) -> UpdateSource {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let answer = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0u8; 4096];
        let _ = stream.read(&mut request);
        stream.write_all(answer.as_bytes()).unwrap();
    });
    UpdateSource::At(format!("http://{address}/latest.json"))
}

/// A `latest.json` that names `version` for the platform of this test.
fn latest_json(version: &str) -> String {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    };
    let platform = format!("{os}-{}", std::env::consts::ARCH);
    json!({
        "version": version,
        "notes": "Wände lassen sich spiegeln.",
        "platforms": {
            platform: {
                "url": "https://example.invalid/Formwerk-setup.exe",
                // The check downloads and verifies nothing.
                "signature": "nicht geprüft"
            }
        }
    })
    .to_string()
}

fn check(
    app: &tauri::App<MockRuntime>,
    source: &UpdateSource,
) -> Result<Option<AvailableUpdate>, UpdateError> {
    tauri::async_runtime::block_on(check_for_update(app.handle(), source))
}

#[test]
fn a_higher_version_is_offered_with_its_number_and_notes() {
    let source = serve("200 OK", latest_json("999.0.0"));

    let answer = check(&app(), &source);

    assert_eq!(
        answer,
        Ok(Some(AvailableUpdate {
            version: "999.0.0".to_string(),
            notes: Some("Wände lassen sich spiegeln.".to_string()),
        }))
    );
}

#[test]
fn the_version_that_runs_is_not_offered() {
    let app = app();
    let source = serve(
        "200 OK",
        latest_json(&app.package_info().version.to_string()),
    );

    assert_eq!(check(&app, &source), Ok(None));
}

#[test]
fn without_a_connection_the_check_says_so() {
    // A port nobody listens on: bound once and given back.
    let address = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let source = UpdateSource::At(format!("http://{address}/latest.json"));

    let error = check(&app(), &source).unwrap_err();

    assert_eq!(error, UpdateError::NoConnection);
    assert_eq!(error.to_string(), "Keine Verbindung zum Update-Server.");
}

#[test]
fn unreadable_update_information_is_its_own_error() {
    let app = app();
    for (status, body) in [
        ("200 OK", "<html>kein JSON</html>".to_string()),
        ("200 OK", json!({ "version": "999.0.0" }).to_string()),
        ("200 OK", latest_json("keine Version")),
        ("404 Not Found", String::new()),
    ] {
        let source = serve(status, body.clone());

        assert_eq!(
            check(&app, &source),
            Err(UpdateError::InvalidUpdateInfo),
            "{status} {body}"
        );
    }
}

#[test]
fn a_build_that_never_asks_says_so() {
    // Not „no new version“: on demand (#531) that would read as „up to date“.
    let error = check(&app(), &UpdateSource::Never).unwrap_err();

    assert_eq!(error, UpdateError::NeverAsks);
    assert_eq!(
        error.to_string(),
        "Diese Version von Formwerk sucht nicht nach Updates."
    );
}

#[test]
fn a_debug_build_asks_only_the_source_of_the_variable_and_a_release_build_never_that_one() {
    let with_variable = |name: &str| {
        (name == "FORMWERK_E2E_UPDATE_SOURCE").then(|| "http://127.0.0.1:1/latest.json".into())
    };
    let source = |build, variable: &dyn Fn(&str) -> Option<std::ffi::OsString>| {
        UpdateSource::of(build, &TestOverrides::from_variables(build, variable))
    };

    assert_eq!(source(Build::Debug, &|_| None), UpdateSource::Never);
    assert_eq!(
        source(Build::Debug, &with_variable),
        UpdateSource::At("http://127.0.0.1:1/latest.json".to_string())
    );
    assert_eq!(
        source(Build::Release, &with_variable),
        UpdateSource::Configured
    );
}

#[test]
fn the_configuration_names_the_latest_release_and_the_public_key_of_formwerk() {
    let configuration = updater_configuration();

    assert_eq!(configuration["endpoints"], json!([LATEST_JSON]));
    // Installed apps take only updates of this key: another one here cuts them off (#533).
    assert_eq!(
        configuration["pubkey"],
        json!(
            "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDVBM0UwNUFDRDEwM0NFM0UKUldRK3pnUFJyQVUrV3ZKUWZMSjZWVHZQdzh2TzJGRWF1Vno5U2ZPajMxcm9LdnM1NXQ1T21ZWmkK"
        )
    );
    // A signature that does not name its version would let an older release pass as new.
    assert_eq!(configuration["requireSignedVersion"], json!(true));
}

/// The TEST key pair of `fixtures/updater` (see its README): it signs nothing that is ever
/// distributed. The package is no program.
const TEST_PUBLIC_KEY: &str = include_str!("fixtures/updater/TEST-key.pub");
const PACKAGE: &[u8] = include_bytes!("fixtures/updater/TEST-package.bin");
const SIGNATURE: &str = include_str!("fixtures/updater/TEST-package.bin.sig");
/// The signature of the same package with another key.
const OTHER_SIGNATURE: &str = include_str!("fixtures/updater/TEST-package.bin.other-key.sig");
/// Signatures with the right key that name no version, or an older one than announced.
const UNVERSIONED_SIGNATURE: &str =
    include_str!("fixtures/updater/TEST-package.bin.no-version.sig");
const OLDER_SIGNATURE: &str = include_str!("fixtures/updater/TEST-package.bin.older-version.sig");

const NOT_SIGNED: &str = "Das Update ist nicht von Formwerk signiert und wurde nicht installiert.";

/// A release of version 999.0.0 on a local server: its `latest.json` with `signature` (left
/// out for `None`) and `package`.
fn release(signature: Option<&str>, package: &'static [u8]) -> UpdateSource {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut latest: Value = serde_json::from_str(&latest_json("999.0.0")).unwrap();
    for platform in latest["platforms"].as_object_mut().unwrap().values_mut() {
        platform["url"] = json!(format!("http://{address}/package"));
        match signature {
            Some(signature) => platform["signature"] = json!(signature.trim()),
            None => {
                platform.as_object_mut().unwrap().remove("signature");
            }
        }
    }
    let latest = latest.to_string().into_bytes();
    thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut request = [0u8; 4096];
            let read = stream.read(&mut request).unwrap_or(0);
            let body = if request[..read].starts_with(b"GET /package ") {
                package
            } else {
                &latest
            };
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(body);
        }
    });
    UpdateSource::At(format!("http://{address}/latest.json"))
}

/// The app with `public_key` in its configuration, as a release build has Formwerk's there.
fn app_with_key(public_key: &str) -> tauri::App<MockRuntime> {
    let mut configuration = updater_configuration();
    configuration["pubkey"] = json!(public_key.trim());
    app_configured(configuration)
}

/// Installs from `source` with `step` as the installing step.
fn install_with(
    app: &tauri::App<MockRuntime>,
    source: &UpdateSource,
    step: impl FnOnce(&[u8]) -> Result<(), std::io::Error> + Send + 'static,
) -> Result<(), UpdateError> {
    tauri::async_runtime::block_on(install_update(app.handle(), source, |_, bytes| {
        step(bytes).map_err(Into::into)
    }))
}

/// Installs from `source`; the answer, and the bytes the installing step got, if it was
/// reached.
fn install(
    app: &tauri::App<MockRuntime>,
    source: &UpdateSource,
) -> (Result<(), UpdateError>, Option<Vec<u8>>) {
    let installed = Arc::new(Mutex::new(None));
    let seen = installed.clone();
    let answer = install_with(app, source, move |bytes| {
        *seen.lock().unwrap() = Some(bytes.to_vec());
        Ok(())
    });
    let installed = installed.lock().unwrap().take();
    (answer, installed)
}

/// Whether an operation off the lock can begin within a moment.
fn an_operation_can_begin(app: &tauri::App<MockRuntime>) -> bool {
    let handle = app.handle().clone();
    let (began, has_begun) = mpsc::channel();
    // Not joined: while the gate is closed it waits for good.
    thread::spawn(move || {
        drop(handle.state::<OffTheLock>().enter());
        let _ = began.send(());
    });
    has_begun.recv_timeout(Duration::from_millis(500)).is_ok()
}

/// Whether a job of the backend thread runs; `false` if it is refused.
fn a_job_runs(app: &tauri::App<MockRuntime>) -> bool {
    let (answer, answered) = mpsc::channel();
    app.state::<BackendThread>()
        .run(|_| (), move |done| answer.send(done).unwrap());
    answered.recv_timeout(Duration::from_secs(5)).unwrap() != Err(JobAborted)
}

#[test]
fn a_package_with_the_right_signature_comes_to_the_installing() {
    let source = release(Some(SIGNATURE), PACKAGE);

    let answer = install(&app_with_key(TEST_PUBLIC_KEY), &source);

    assert_eq!(answer, (Ok(()), Some(PACKAGE.to_vec())));
}

#[test]
fn a_package_with_a_wrong_or_without_a_signature_is_not_installed() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    for (case, signature, package) in [
        ("another key", Some(OTHER_SIGNATURE), PACKAGE),
        (
            "another package",
            Some(SIGNATURE),
            &b"not the signed one"[..],
        ),
        ("no signature", Some("nicht signiert"), PACKAGE),
        ("an empty signature", Some(""), PACKAGE),
        ("the field left out", None, PACKAGE),
        ("no signed version", Some(UNVERSIONED_SIGNATURE), PACKAGE),
        (
            "signed for an older version",
            Some(OLDER_SIGNATURE),
            PACKAGE,
        ),
    ] {
        let (answer, installed) = install(&app, &release(signature, package));

        assert_eq!(answer, Err(UpdateError::WrongSignature), "{case}");
        assert_eq!(installed, None, "{case}");
    }
    assert_eq!(UpdateError::WrongSignature.to_string(), NOT_SIGNED);
}

/// The update of step 4 of `demo-m17`: a complete one of the TEST key, which only the key of
/// the releases refuses.
#[test]
fn formwerk_refuses_the_update_of_the_demo() {
    let demo: Value =
        serde_json::from_str(include_str!("fixtures/updater/demo-latest.json")).unwrap();
    assert_eq!(demo["version"], "999.0.0");
    for platform in ["windows-x86_64", "darwin-aarch64", "darwin-x86_64"] {
        assert_eq!(
            demo["platforms"][platform],
            json!({
                "url": "http://127.0.0.1:8123/TEST-package.bin",
                "signature": SIGNATURE.trim(),
            }),
            "{platform}"
        );
    }

    let answer = install(&app(), &release(Some(SIGNATURE), PACKAGE));

    assert_eq!(answer, (Err(UpdateError::WrongSignature), None));
}

#[test]
fn without_the_public_key_nothing_is_installed() {
    let source = release(Some(SIGNATURE), PACKAGE);

    let answer = install(&app_with_key(""), &source);

    assert_eq!(answer, (Err(UpdateError::WrongSignature), None));
}

#[test]
fn an_installing_that_fails_says_why_and_operations_run_again() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);

    let answer = install_with(&app, &source, |_| {
        Err(std::io::Error::other("Zugriff verweigert"))
    });

    assert_eq!(
        answer.unwrap_err().to_string(),
        "Das Update konnte nicht installiert werden: Zugriff verweigert"
    );
    assert!(an_operation_can_begin(&app));
    assert!(a_job_runs(&app));
}

#[test]
fn after_the_installing_no_operation_begins_before_the_restart() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);

    let (answer, _) = install(&app, &source);

    assert_eq!(answer, Ok(()));
    assert!(!an_operation_can_begin(&app));
    assert!(!a_job_runs(&app));
}

/// At its end the app waits for the backend, also at the restart after the installing.
#[test]
fn after_the_installing_the_app_can_end() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    let (answer, _) = install(&app, &source);
    assert_eq!(answer, Ok(()));

    let backend = app.state::<BackendThread>().inner().clone();
    let (ended, has_ended) = mpsc::channel();
    // Not joined, so that a deadlock fails instead of waiting.
    thread::spawn(move || {
        drop(backend.finish());
        ended.send(()).unwrap();
    });

    assert_eq!(has_ended.recv_timeout(Duration::from_secs(5)), Ok(()));
}

/// The window is closed while the update still loads.
#[test]
fn once_the_app_ends_nothing_is_installed() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    drop(app.state::<BackendThread>().finish());

    let (answer, installed) = install(&app, &source);

    assert_eq!(
        answer.unwrap_err().to_string(),
        "Das Update konnte nicht installiert werden: Formwerk wird gerade beendet."
    );
    assert_eq!(installed, None);
}

/// The app on a thread of its own, which is its main thread and runs its event loop, as in the
/// real app. It runs until the tests end.
fn running_app_with_key(public_key: &'static str) -> tauri::AppHandle<MockRuntime> {
    let (ready, is_ready) = mpsc::channel();
    thread::spawn(move || {
        app_with_key(public_key).run(move |app, event| {
            if matches!(event, tauri::RunEvent::Ready) {
                ready.send(app.clone()).unwrap();
            }
        });
    });
    is_ready.recv().unwrap()
}

/// Under macOS the plugin asks for administrator rights on the main thread and waits for the
/// answer (#542). A command may come there meanwhile and want the orchestrator.
#[test]
fn the_installing_step_can_wait_for_the_main_thread_while_a_command_wants_the_lock() {
    let app = running_app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    let handle = app.clone();

    let answer = tauri::async_runtime::block_on(install_update(&app, &source, move |_, _| {
        let commands = handle.clone();
        // From another thread, as the commands of the UI come into the event loop.
        thread::spawn(move || {
            let command = commands.clone();
            commands.run_on_main_thread(move || {
                command.state::<BackendThread>().run(|_| (), |_| {});
            })
        })
        .join()
        .unwrap()
        .unwrap();
        let (asked, answered) = mpsc::channel();
        handle
            .run_on_main_thread(move || asked.send(()).unwrap())
            .unwrap();
        answered
            .recv_timeout(Duration::from_secs(5))
            .map_err(|_| std::io::Error::other("the main thread never answered").into())
    }));

    assert_eq!(answer, Ok(()));
}

#[test]
fn the_installing_waits_for_the_write_that_runs() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    let written = Arc::new(AtomicBool::new(false));
    let backend = app.state::<BackendThread>();
    let (began, has_begun) = mpsc::channel();
    // As a command writes the project, and one the UI sent right after it.
    backend.run(
        move |_| {
            began.send(()).unwrap();
            thread::sleep(Duration::from_millis(1500));
        },
        |_| {},
    );
    let writing = written.clone();
    backend.run(
        move |_| {
            thread::sleep(Duration::from_millis(200));
            writing.store(true, Ordering::SeqCst);
        },
        |_| {},
    );
    has_begun.recv().unwrap();

    let answer = install_with(&app, &source, move |_| {
        assert!(written.load(Ordering::SeqCst), "the write was cut off");
        Ok(())
    });

    assert_eq!(answer, Ok(()));
}

/// A Push sent while a long command still runs begins only after it (`run_beside`).
#[test]
fn the_installing_waits_for_an_operation_that_still_stands_in_the_queue() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    let ended = Arc::new(AtomicBool::new(false));
    let backend = app.state::<BackendThread>();
    backend.run(|_| thread::sleep(Duration::from_millis(1500)), |_| {});
    let registered = app.state::<OffTheLock>().register();
    let ending = ended.clone();
    backend.run_beside(
        move |_| {
            // Its thread may come to its first step late.
            thread::sleep(Duration::from_millis(200));
            let _running = registered.begin();
            thread::sleep(Duration::from_millis(300));
            ending.store(true, Ordering::SeqCst);
        },
        |_| {},
    );

    let answer = install_with(&app, &source, move |_| {
        assert!(ended.load(Ordering::SeqCst), "the operation was cut off");
        Ok(())
    });

    assert_eq!(answer, Ok(()));
}

#[test]
fn the_installing_waits_for_an_operation_off_the_lock() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    let ended = Arc::new(AtomicBool::new(false));
    let (entered, has_entered) = mpsc::channel();

    thread::scope(|scope| {
        let (handle, ending) = (app.handle().clone(), ended.clone());
        scope.spawn(move || {
            // As a Fetch or a clone, which writes without the lock of the orchestrator.
            let off_the_lock = handle.state::<OffTheLock>();
            let _running = off_the_lock.enter();
            entered.send(()).unwrap();
            thread::sleep(Duration::from_millis(1500));
            ending.store(true, Ordering::SeqCst);
        });
        has_entered.recv().unwrap();
        let ended = ended.clone();

        let answer = install_with(&app, &source, move |_| {
            assert!(ended.load(Ordering::SeqCst), "the operation was cut off");
            Ok(())
        });

        assert_eq!(answer, Ok(()));
    });
}

#[test]
fn an_operation_that_does_not_end_is_not_cut_off() {
    let app = app_with_key(TEST_PUBLIC_KEY);
    let source = release(Some(SIGNATURE), PACKAGE);
    let off_the_lock = app.state::<OffTheLock>();
    let running = off_the_lock.enter();

    let (answer, installed) = install(&app, &source);

    assert_eq!(
        answer.unwrap_err().to_string(),
        "Das Update konnte nicht installiert werden: Ein Austausch mit GitHub oder ein Auftrag \
         an die KI läuft noch. Versuche es noch einmal, wenn er beendet ist."
    );
    assert_eq!(installed, None);
    assert!(an_operation_can_begin(&app));
    drop(running);
}
