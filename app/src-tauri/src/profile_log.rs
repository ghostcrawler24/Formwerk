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
        let line = profile.answered(duration, bytes).log_line();
        // A closed stderr must not fail the command.
        let _ = writeln!(io::stderr(), "{line}");
    }
    reply
}

/// Tells the UI before it starts that the profile log is on: its measurements then go to the
/// console of the webview (`app/src/profile.ts`).
pub(crate) fn webview_plugin() -> TauriPlugin<Wry> {
    tauri::plugin::Builder::new("formwerk-profile")
        .js_init_script("window.__FORMWERK_PROFILE__ = true;")
        .build()
}
