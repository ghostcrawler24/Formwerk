//! The TypeScript bindings of `BackendClient` are generated from the app's commands and
//! the orchestrator's types (tauri-specta) and checked in at `app/src/backend/bindings.ts`,
//! so the UI builds without Rust. This test generates them again and fails if the
//! checked-in file differs, so UI and core cannot drift apart.
//!
//! After changing a command or one of its types, write the file anew with
//! `FORMWERK_UPDATE_BINDINGS=1 cargo test -p formwerk-desktop --test bindings` and check it
//! in. The file has LF line endings on every checkout (`.gitattributes`), like the
//! generated text.

use std::env;
use std::fs;
use std::path::PathBuf;

#[test]
fn checked_in_typescript_bindings_match_the_commands_of_the_app() {
    let generated =
        formwerk_desktop::typescript_bindings().expect("the bindings should be exportable");
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/backend/bindings.ts");
    if env::var_os("FORMWERK_UPDATE_BINDINGS").is_some() {
        fs::write(&path, &generated).expect("the bindings should be writable");
    }

    let checked_in = fs::read_to_string(&path).unwrap_or_default();

    assert!(
        checked_in == generated,
        "{} is out of date. Write it anew with \
         `FORMWERK_UPDATE_BINDINGS=1 cargo test -p formwerk-desktop --test bindings`.\n\
         Generated:\n{generated}",
        path.display()
    );
}
