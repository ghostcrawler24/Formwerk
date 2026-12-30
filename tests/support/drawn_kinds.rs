//! The Component Kinds with a tool, shared by the tests of the Werkzeug-Muster of Project
//! Kernel and orchestrator (#560). The Tool Registry of the UI says which they are, so a new
//! tool is checked without a change of the tests.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{ComponentKind, load_project};

/// The root folder of the repository.
pub fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The kinds the tools of `app/src/workspace/` draw: the `kind` of the `draws` of every
/// description of a tool (`satisfies ToolDescription`), in the order of the file names.
pub fn drawn_kinds() -> Vec<ComponentKind> {
    let folder = repository().join("app/src/workspace");
    let mut files: Vec<PathBuf> = fs::read_dir(&folder)
        .expect("the folder of the tools should be readable")
        .map(|entry| entry.expect("an entry should be readable").path())
        .filter(|path| path.is_file())
        .collect();
    files.sort();
    let mut kinds = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("a source file should be readable");
        if !text.contains("satisfies ToolDescription") {
            continue;
        }
        for draws in text.split("\n  draws:").skip(1) {
            let name = draws
                .split_once("kind: \"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(name, _)| name)
                .unwrap_or_else(|| panic!("{} names no kind in draws", file.display()));
            let kind = ComponentKind::from_record_text(name);
            assert!(
                kind.is_known(),
                "{} draws {name}, which the kernel does not know",
                file.display()
            );
            kinds.push(kind);
        }
    }
    assert!(!kinds.is_empty(), "no tool draws a component");
    kinds
}

/// A component of `kind` in the valid fixtures: the name of the first project
/// `fixtures/valid-…` with one, and the ID of the component.
pub fn component_in_fixtures(kind: &ComponentKind) -> (String, String) {
    let mut names: Vec<String> = fs::read_dir(repository().join("fixtures"))
        .expect("the fixtures should be readable")
        .map(|entry| entry.expect("an entry should be readable").file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| name.starts_with("valid-"))
        .collect();
    names.sort();
    names
        .into_iter()
        .find_map(|name| {
            let snapshot = load_project(repository().join("fixtures").join(&name))
                .expect("a valid fixture should load");
            let object = snapshot
                .objects()
                .iter()
                .find(|object| object.kind() == kind)?;
            Some((name, object.id().to_string()))
        })
        .unwrap_or_else(|| {
            let kind = kind.record_text();
            panic!("Bauteilart {kind}: Fixture fixtures/valid-{kind} fehlt")
        })
}
