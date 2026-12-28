//! The check for a new version (#529) against a local update source on the own computer (no
//! network): a higher version is offered, the same one is not, and no connection and invalid
//! update information are errors of their own. Which source a build asks is here too: a debug
//! build only the one of the test variable, a release build only the one of the
//! configuration.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;

use formwerk_desktop::updates::{AvailableUpdate, UpdateError, UpdateSource, check_for_update};
use formwerk_desktop::{Build, TestOverrides};
use serde_json::{Value, json};
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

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
    let mut context = mock_context(noop_assets());
    context
        .config_mut()
        .plugins
        .0
        .insert("updater".to_string(), updater_configuration());
    mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(context)
        .expect("the app should start with the updater configuration")
}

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
fn a_build_that_never_asks_offers_nothing() {
    assert_eq!(check(&app(), &UpdateSource::Never), Ok(None));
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
fn the_configuration_names_the_latest_release_and_loads_without_the_public_key() {
    let configuration = updater_configuration();

    assert_eq!(configuration["endpoints"], json!([LATEST_JSON]));
    // The release workflow enters it (#534); the check does not need it.
    assert_eq!(configuration["pubkey"], json!(""));
}
