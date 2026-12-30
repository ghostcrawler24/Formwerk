//! Build profiles of the workspace (performance.md 3.1): the dev build optimises the code
//! that computes (kernel, geometry and the crates they work through) and keeps its checks,
//! the release build uses thin LTO and one codegen unit. The test reads the manifest
//! directly; `cargo metadata` does not report profiles.

use std::path::Path;

/// The members optimised in the dev build: they compute.
const MEMBERS: &[&str] = &["geometry", "project-kernel", "geometry-occt"];

/// The other crates optimised there, because the members and Git work through them.
const DEPENDENCIES: &[&str] = &[
    "opencascade",
    "opencascade-sys",
    "cxx",
    "glam",
    "serde",
    "serde_core",
    "serde_json",
    "indexmap",
    "hashbrown",
    "foldhash",
    "equivalent",
    "memchr",
    "itoa",
    "zmij",
    "json-patch",
    "jsonptr",
    "git2",
    "libgit2-sys",
    "libz-sys",
];

/// The entries of the release build.
const RELEASE: &[&str] = &["lto = \"thin\"", "codegen-units = 1"];

#[test]
fn the_workspace_manifest_has_the_agreed_build_profiles() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let manifest = std::fs::read_to_string(manifest).expect("workspace manifest");
    // Every profile table with its entries, in file order. A new table or entry, for instance
    // `debug-assertions = false`, has to be added here on purpose.
    let entries =
        |entries: &[&str]| -> Vec<String> { entries.iter().map(|e| e.to_string()).collect() };
    let mut expected: Vec<(String, Vec<String>)> = MEMBERS
        .iter()
        .chain(DEPENDENCIES)
        .map(|name| {
            let table = format!("profile.dev.package.{name}");
            (table, entries(&["opt-level = 2"]))
        })
        .collect();
    expected.push(("profile.release".to_string(), entries(RELEASE)));
    assert_eq!(profile_tables(&manifest), expected);
}

/// The `[profile…]` tables in file order, without comments and blank lines.
fn profile_tables(manifest: &str) -> Vec<(String, Vec<String>)> {
    let mut tables: Vec<(String, Vec<String>)> = Vec::new();
    let mut in_profile = false;
    for line in manifest.lines() {
        let line = line.split('#').next().unwrap_or_default().trim();
        if let Some(header) = line.strip_prefix('[') {
            let name = header.trim_end_matches(']');
            in_profile = name.starts_with("profile");
            if in_profile {
                tables.push((name.to_string(), Vec::new()));
            }
        } else if in_profile && !line.is_empty() {
            if let Some((_, entries)) = tables.last_mut() {
                entries.push(line.to_string());
            }
        }
    }
    tables
}
