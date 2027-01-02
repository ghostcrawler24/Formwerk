//! The profile log (#491): with `FORMWERK_PROFILE=1` the app writes the profile of each
//! command it answers from the orchestrator to stderr, one line each
//! ([`ActionProfile::log_line`](application_orchestrator::ActionProfile::log_line)), with the
//! size of the answer. Unlike the replacements for the end-to-end test
//! ([`crate::test_overrides`]), a release build reads the variable too: measuring is for that
//! build. Without it, nothing is written.
//!
//! `ms` counts from the start of the command on the backend thread; the time it waited in the
//! queue before (#501) is not in the line.
//!
//! `meshes` (#619) runs beside the queue too, but has its line ([`beside`]): `ms` is the time to
//! find the meshes, the stage `json` that to write them in the binary format.
//!
//! The commands that talk to the network or to an AI run beside the queue, in steps between
//! other commands; they have no line.

use std::io::Write;
use std::sync::OnceLock;
use std::time::Instant;
use std::{env, io};

use application_orchestrator::{ActionProfile, Orchestrator};
use tauri::Wry;
use tauri::plugin::TauriPlugin;

use crate::answer::Reply;

/// The variable that turns the profile log on, with the value `1`.
const PROFILE_VARIABLE: &str = "FORMWERK_PROFILE";

/// Whether this run of the app writes the profile log.
pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| env::var_os(PROFILE_VARIABLE).is_some_and(|value| value == "1"))
}

/// Runs `operation` of `orchestrator` as the command `action`; with the profile log on, its
/// profile comes along for [`written`].
pub(crate) fn profiled<T>(
    orchestrator: &mut Orchestrator,
    action: &str,
    operation: impl FnOnce(&mut Orchestrator) -> T,
) -> (T, Option<ActionProfile>) {
    let answer = orchestrator.profiled(action, operation);
    let profile = enabled()
        .then(|| orchestrator.last_profile().cloned())
        .flatten();
    (answer, profile)
}

/// The reply of `serialize`; with the `profile` of the command, it writes the line with the
/// time that took and the size of the reply. Called once the orchestrator is free again.
pub(crate) fn written(profile: Option<ActionProfile>, serialize: impl FnOnce() -> Reply) -> Reply {
    let start = Instant::now();
    let reply = serialize();
    let duration = start.elapsed();
    if let Some(profile) = profile {
        let bytes = match &reply {
            Ok(json) => json.len(),
            Err(error) => error.0.to_string().len(),
        };
        write_line(profile.answered(duration, bytes));
    }
    reply
}

/// The bytes `serialize` makes of what `find` gives, for the command `action`, which runs beside
/// the orchestrator; with the profile log on, it writes the line of both.
pub(crate) fn beside<T>(
    action: &str,
    find: impl FnOnce() -> T,
    serialize: impl FnOnce(T) -> Vec<u8>,
) -> Vec<u8> {
    let start = Instant::now();
    let found = find();
    let finding = start.elapsed();
    let bytes = serialize(found);
    if enabled() {
        let serializing = start.elapsed() - finding;
        write_line(ActionProfile::beside(action, finding).answered(serializing, bytes.len()));
    }
    bytes
}

fn write_line(profile: ActionProfile) {
    // A closed stderr must not fail the command.
    let _ = writeln!(io::stderr(), "{}", profile.log_line());
}

/// Tells the UI before it starts that the profile log is on: its measurements then go to the
/// console of the webview (`app/src/profile.ts`).
pub(crate) fn webview_plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("formwerk-profile")
        .js_init_script("window.__FORMWERK_PROFILE__ = true;")
        .build()
}
