//! Separation of trait and implementation (ADR 0003): a crate that knows only traits must
//! not reach a native library through its normal dependencies. The test asks Cargo for
//! the dependency tree (`cargo tree -p <crate> -e normal`); dev and build dependencies do
//! not count, because they never reach a crate that uses the trait.
//!
//! Further crates go into [`RULES`].

use std::path::Path;
use std::process::Command;

/// OpenCascade and its binding opencascade-rs (ADR 0002).
const OPENCASCADE: &[&str] = &["opencascade", "opencascade-sys", "occt-sys"];

/// libgit2 and its binding `git2`.
const LIBGIT2: &[&str] = &["git2", "libgit2-sys"];

/// An HTTP client: only the transport crate `http-transport` and the adapters on it reach
/// the network (ADR 0008): `ai-http` with `ai-claude` and `ai-openai`, and the GitHub
/// adapter `remote-github` (#409). They are therefore not in [`RULES`].
const HTTP_CLIENT: &[&str] = &["reqwest", "hyper", "ureq"];

/// The keychain of the operating system: only the app keeps the API keys and the GitHub
/// token there (#218, #409); the others know the `SecretStore` of `ai-provider`.
const KEYCHAIN: &[&str] = &["keyring"];

/// Every crate that knows only traits, with the native libraries that must not be in its
/// dependency tree: the trait crates without their implementation, and the Application
/// Orchestrator without any; neither of them has an HTTP client.
const RULES: &[(&str, &[&[&str]])] = &[
    ("geometry", &[OPENCASCADE]),
    ("version-control", &[LIBGIT2]),
    ("ai-provider", &[HTTP_CLIENT, KEYCHAIN]),
    ("remote-host", &[HTTP_CLIENT, KEYCHAIN, LIBGIT2]),
    (
        "application-orchestrator",
        &[OPENCASCADE, LIBGIT2, HTTP_CLIENT, KEYCHAIN],
    ),
];

#[test]
fn crates_that_know_only_traits_have_no_native_library_in_their_dependency_tree() {
    let mut violations = Vec::new();
    for &(package, libraries) in RULES {
        let dependencies = normal_dependencies(package);
        for &forbidden in libraries.iter().copied().flatten() {
            if dependencies
                .iter()
                .any(|dependency| dependency == forbidden)
            {
                violations.push(format!("{package} depends on {forbidden}"));
            }
        }
    }
    assert_eq!(violations, Vec::<String>::new());
}

/// The transport is shared by all adapters (AI, GitHub), so it must know none of them: no
/// `ai-*` crate and no native library besides the HTTP client in its tree.
#[test]
fn the_transport_crate_has_the_http_client_but_knows_no_adapter() {
    let dependencies = normal_dependencies("http-transport");
    assert!(
        dependencies
            .iter()
            .any(|dependency| dependency == "reqwest"),
        "http-transport holds the one HTTP client"
    );
    let mut violations = Vec::new();
    for forbidden in dependencies
        .iter()
        .filter(|dependency| dependency.starts_with("ai-") || dependency.starts_with("version-"))
        .chain(dependencies.iter().filter(|dependency| {
            [OPENCASCADE, LIBGIT2, KEYCHAIN]
                .concat()
                .contains(&dependency.as_str())
        }))
    {
        violations.push(format!("http-transport depends on {forbidden}"));
    }
    assert_eq!(violations, Vec::<String>::new());
}

/// Names of the package and of every crate in its tree of normal dependencies, for the
/// host platform, from the workspace's `Cargo.lock` without network access.
fn normal_dependencies(package: &str) -> Vec<String> {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
    let output = Command::new(env!("CARGO"))
        .args(["tree", "--package", package, "--edges", "normal"])
        .args(["--prefix", "none", "--frozen", "--manifest-path"])
        .arg(&manifest)
        .output()
        .expect("cargo tree should start");
    assert!(
        output.status.success(),
        "cargo tree -p {package} failed:\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    // Every line starts with the crate's name: `serde_json v1.0.149`.
    let names: Vec<String> = String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_string)
        .collect();
    assert_eq!(
        names.first().map(String::as_str),
        Some(package),
        "the tree should start with {package} itself"
    );
    names
}
