//! The profile log (#491): with `FORMWERK_PROFILE=1` the app writes the profile of each
//! command it answers from the orchestrator to stderr, one line each
//! ([`ActionProfile::log_line`](application_orchestrator::ActionProfile::log_line)), with the
//! size of the answer. Unlike the replacements for the end-to-end test
//! ([`crate::test_overrides`]), a release build reads the variable too: measuring is for that
//! build. Without it, nothing is written and no answer is serialized a second time.
//!
//! The commands that talk to the network or to an AI run outside the lock, in steps between
//! other commands; they have no line.

use std::io::Write;
use std::sync::{MutexGuard, OnceLock};
use std::time::Instant;
use std::{env, io};

use application_orchestrator::Orchestrator;
use serde::Serialize;
use tauri::Wry;
use tauri::plugin::TauriPlugin;

/// The variable that turns the profile log on, with the value `1`.
const PROFILE_VARIABLE: &str = "FORMWERK_PROFILE";

/// Whether this run of the app writes the profile log.
pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| env::var_os(PROFILE_VARIABLE).is_some_and(|value| value == "1"))
}

/// Answers the command `action` with `operation` of `orchestrator`, profiled; with the
/// profile log on, it then writes the line, with the JSON `json` gives of the answer. The
/// orchestrator is free again before that.
pub(crate) fn answer<T>(
    mut orchestrator: MutexGuard<'_, Orchestrator>,
    action: &str,
    operation: impl FnOnce(&mut Orchestrator) -> T,
    json: impl FnOnce(&T) -> serde_json::Result<Vec<u8>>,
) -> T {
    let answer = orchestrator.profiled(action, operation);
    if !enabled() {
        return answer;
    }
    let profile = orchestrator.last_profile().cloned();
    drop(orchestrator);
    let start = Instant::now();
    let json = json(&answer);
    let duration = start.elapsed();
    if let (Some(profile), Ok(json)) = (profile, json) {
        let line = profile.answered(duration, json.len()).log_line();
        // A closed stderr must not fail the command.
        let _ = writeln!(io::stderr(), "{line}");
    }
    answer
}

/// The JSON of the answer of a command that can fail, as Tauri sends it: of the value or of
/// the error alone.
pub(crate) fn json_of_result<T: Serialize, E: Serialize>(
    answer: &Result<T, E>,
) -> serde_json::Result<Vec<u8>> {
    match answer {
        Ok(value) => serde_json::to_vec(value),
        Err(error) => serde_json::to_vec(error),
    }
}

/// Tells the UI before it starts that the profile log is on: its measurements then go to the
/// console of the webview (`app/src/profile.ts`).
pub(crate) fn webview_plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("formwerk-profile")
        .js_init_script("window.__FORMWERK_PROFILE__ = true;")
        .build()
}
