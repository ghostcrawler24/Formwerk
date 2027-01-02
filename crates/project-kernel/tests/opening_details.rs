//! Die Werte der Details von Fenster und Tür (#638) at Seam A (ADR 0001): the frame, the
//! glazing, the sills, the door frame and the leaf, the fields of the record they stand in and
//! their groups in the mesh, once for all; no code reads or writes these fields in a record
//! other than through `component/opening/details.rs`; and a Building Material that only a
//! detail names is used and must exist.

use std::fs;
use std::path::{Path, PathBuf};

use project_kernel::{
    CadAttributeEdit, ChangeStatus, ProjectChange, ValidationSeverity, apply_change,
    cad_attribute_usages, load_project, opening_detail_of_mesh_group, opening_details,
    validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The fields of the details that name a Building Material, each with its Component Kind.
const MATERIALS: [(&str, &str); 7] = [
    ("window", "frame.materialRef"),
    ("window", "glazing.materialRef"),
    ("window", "sillInterior.materialRef"),
    ("window", "sillExterior.materialRef"),
    ("door", "doorFrame.materialRef"),
    ("door", "leaf.materialRef"),
    ("door", "leaf.cutout.glazing"),
];

/// The fixture `valid-wall-hosted-opening` with the Building Materials of the fixture
/// `valid-thickness-rules`, which nothing uses.
fn project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_project();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    for (source, paths) in [
        (
            "valid-wall-hosted-opening",
            &[
                "project.json",
                "storeys.json",
                "cad/layers.json",
                "objects/wall-001/object.json",
                "objects/wall-001/window-001.json",
                "objects/wall-001/door-001.json",
            ][..],
        ),
        (
            "valid-thickness-rules",
            &[
                "cad/pen-sets.json",
                "cad/hatch-patterns.json",
                "cad/surfaces.json",
                "cad/building-materials.json",
            ][..],
        ),
    ] {
        for path in paths {
            let text = fs::read_to_string(folder.join(source).join(path));
            fixture.write(path, text.expect("fixture file should be readable"));
        }
    }
    fixture
}

/// `json` with `value` at `path`, its keys parted by dots, below `field`.
fn with(mut json: Value, field: &str, path: &str, value: &str) -> Value {
    let mut place = &mut json[field];
    for key in path.split('.') {
        if !place.is_object() {
            *place = json!({});
        }
        place = &mut place[key];
    }
    *place = json!(value);
    json
}

/// Names the Building Material `material` at `path` of the parameters of `component`.
fn name_material(fixture: &ProjectFixture, component: &str, path: &str, material: &str) {
    let file = format!("objects/wall-001/{component}-001.json");
    let text = fs::read_to_string(fixture.path().join(&file)).unwrap();
    let json = with(
        serde_json::from_str(&text).unwrap(),
        "parameters",
        path,
        material,
    );
    fixture.write(&file, serde_json::to_string_pretty(&json).unwrap());
}

/// Writes a type of `component` with the Building Material `material` at `path` of its values.
fn type_with_material(fixture: &ProjectFixture, component: &str, path: &str, material: &str) {
    let entry = json!({ "id": format!("{component}-type-001"), "code": "X01", "name": "Typ", "values": {} });
    let entry = with(entry, "values", path, material);
    fixture.write(
        &format!("cad/{component}-types.json"),
        json!({ "recordSchemaVersion": 1, "entries": [entry] }).to_string(),
    );
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect()
}

#[test]
fn a_building_material_only_a_detail_names_is_used() {
    for (component, path) in MATERIALS {
        let fixture = project();
        let usages = |fixture: &ProjectFixture| {
            cad_attribute_usages(&load_project(fixture.path()).unwrap())
                .get("material-concrete")
                .copied()
        };
        assert_eq!(usages(&fixture), None);

        name_material(&fixture, component, path, "material-concrete");
        assert_eq!(usages(&fixture), Some(1), "{path} of a {component}");

        type_with_material(&fixture, component, path, "material-concrete");
        assert_eq!(
            usages(&fixture),
            Some(2),
            "{path} of a type of a {component}"
        );
    }
}

#[test]
fn a_component_naming_its_building_material_twice_counts_once() {
    let fixture = project();
    name_material(&fixture, "window", "frame.materialRef", "material-concrete");
    name_material(
        &fixture,
        "window",
        "glazing.materialRef",
        "material-concrete",
    );

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    assert_eq!(usages.get("material-concrete"), Some(&1));
}

#[test]
fn the_building_material_of_a_detail_must_exist() {
    for (component, path) in MATERIALS {
        let fixture = project();
        name_material(&fixture, component, path, "material-concrete");
        assert_eq!(errors(&fixture), [""; 0], "{path} of a {component}");

        name_material(&fixture, component, path, "material-099");
        assert_eq!(
            errors(&fixture),
            [format!(
                "{component} {component}-001 parameters.{path} references missing Building Material material-099"
            )]
        );
    }
}

#[test]
fn the_building_material_of_a_detail_of_a_type_must_exist() {
    for (component, path) in MATERIALS {
        let fixture = project();
        type_with_material(&fixture, component, path, "material-concrete");
        assert_eq!(
            errors(&fixture),
            [""; 0],
            "{path} of a type of a {component}"
        );

        type_with_material(&fixture, component, path, "material-099");
        let label = if component == "window" {
            "Window"
        } else {
            "Door"
        };
        assert_eq!(
            errors(&fixture),
            [format!(
                "{label} Type {component}-type-001 values.{path} references missing Building Material material-099"
            )]
        );
    }
}

#[test]
fn a_building_material_of_a_frame_cannot_be_deleted() {
    let fixture = project();
    name_material(&fixture, "window", "frame.materialRef", "material-concrete");

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![CadAttributeEdit::Delete {
            id: "material-concrete".to_string(),
        }]),
    )
    .unwrap();

    assert_ne!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(
        errors(&fixture),
        [""; 0],
        "the refused change must not touch the project"
    );
}

#[test]
fn every_detail_has_its_field_and_its_groups_in_the_mesh() {
    let table: Vec<_> = opening_details()
        .iter()
        .map(|detail| (detail.name(), detail.field(), detail.mesh_groups()))
        .collect();

    assert_eq!(
        table,
        [
            (
                "frame",
                "frame",
                &["frame", "mullion", "transom", "sash"][..]
            ),
            ("glazing", "glazing", &["glass"][..]),
            ("sill-interior", "sillInterior", &["sill-interior"][..]),
            ("sill-exterior", "sillExterior", &["sill-exterior"][..]),
            ("door-frame", "doorFrame", &["door-frame"][..]),
            ("leaf", "leaf", &["leaf", "leaf-glass"][..]),
        ]
    );
    let detail_of = |group| opening_detail_of_mesh_group(group).map(|detail| detail.name());
    assert_eq!(detail_of("sash"), Some("frame"));
    assert_eq!(detail_of("leaf-glass"), Some("leaf"));
    // The handle stays with the door.
    assert_eq!(detail_of("handle"), None);
}

/// How code reaches for a field of a JSON object by its name.
const ACCESSES: [&str; 9] = [
    ".get(",
    ".get_mut(",
    ".entry(",
    ".insert(",
    ".contains_key(",
    ".remove(",
    ".shift_remove(",
    ".swap_remove(",
    "[",
];

/// The field of a detail that only the running program knows (`OpeningDetail::field`).
const ANY_FIELD: &str = ".field()";

/// Whether the code `before` a name and that `after` it use the name to reach for a field.
fn reaches(before: &str, after: &str) -> bool {
    let before = before.trim_end();
    ACCESSES.iter().any(|access| before.ends_with(access))
        // A list of names is no access: only `json["frame"]`.
        && (!before.ends_with('[')
            || after.trim_start().starts_with(']')
                && before[..before.len() - 1]
                    .ends_with(|last: char| last.is_alphanumeric() || "_])".contains(last)))
}

/// The fields of details that `source` reaches for in a record itself, each with its line: by a
/// JSON pointer (`/parameters/frame…`), by its name (`.get("frame")`, `["frame"]`) or by that of
/// any detail (`.get(detail.field())`, shown as [`ANY_FIELD`]), also over several lines. Comments
/// do not count, nor do names that reach for nothing: the keys of parameters (`frame.width`) and
/// the groups of a mesh.
fn raw_accesses(source: &str) -> Vec<(usize, &'static str)> {
    let code: String = source
        .lines()
        .map(|line| {
            if line.trim_start().starts_with("//") {
                "\n".to_string()
            } else {
                format!("{line}\n")
            }
        })
        .collect();
    let line_at = |at: usize| code[..at].matches('\n').count() + 1;
    let mut found = Vec::new();
    for detail in opening_details() {
        let field = detail.field();
        let pointer = format!("/parameters/{field}");
        for (at, _) in code.match_indices(&pointer) {
            if code[at + pointer.len()..].starts_with(['"', '/']) {
                found.push((line_at(at), field));
            }
        }
        let name = format!("\"{field}\"");
        for (at, _) in code.match_indices(&name) {
            if reaches(&code[..at], &code[at + name.len()..]) {
                found.push((line_at(at), field));
            }
        }
    }
    for (at, _) in code.match_indices(ANY_FIELD) {
        // Before the detail, e.g. `slot.detail`, also with its calls on lines of their own.
        let before = code[..at].trim_end_matches(|part: char| {
            part.is_alphanumeric() || part.is_whitespace() || "_.&".contains(part)
        });
        if reaches(before, &code[at + ANY_FIELD.len()..]) {
            found.push((line_at(at), ANY_FIELD));
        }
    }
    found.sort_unstable();
    found
}

fn rust_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

#[test]
fn no_code_reaches_for_the_fields_of_a_detail_in_the_record_itself() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for entry in fs::read_dir(&crates).unwrap() {
        let sources = entry.unwrap().path().join("src");
        if sources.is_dir() {
            rust_files(&sources, &mut files);
        }
    }
    assert!(!files.is_empty(), "no sources below {}", crates.display());

    let violations: Vec<String> = files
        .iter()
        .flat_map(|file| {
            let source = fs::read_to_string(file).unwrap();
            let shown = file.strip_prefix(&crates).unwrap().display().to_string();
            raw_accesses(&source).into_iter().map(move |(line, field)| {
                format!("  crates/{}:{line} `{field}`", shown.replace('\\', "/"))
            })
        })
        .collect();

    assert!(
        violations.is_empty(),
        "Diese Stellen greifen selbst auf ein Detail von Fenster oder Tür im Record zu:\n{}\n\
         Die Werte eines Details können in einer eigenen Datei stehen. Lies und schreibe sie über \
         component/opening/details.rs (own_values, edit_values, OpeningDetail::values).",
        violations.join("\n")
    );
}

#[test]
fn the_check_finds_every_way_to_reach_for_a_field_and_no_mere_name() {
    let lines = |source: &str| -> Vec<usize> {
        raw_accesses(source)
            .into_iter()
            .map(|(line, _)| line)
            .collect()
    };
    for access in [
        r#"json.pointer("/parameters/frame/width")"#,
        r#"json.pointer_mut("/parameters/leaf")"#,
        r#"parameters.get("glazing")"#,
        r#"parameters.shift_remove("doorFrame");"#,
        r#"json["parameters"]["sillInterior"]"#,
        r#"parameters.insert("sillExterior".to_string(), sill)"#,
        "parameters.get(slot.detail.field())",
        "parameters.shift_remove(&detail.field());",
        "parameters.insert(detail.field().to_string(), values)",
        r#"part.json["parameters"][slot.detail.field()] = values;"#,
    ] {
        assert_eq!(lines(&format!("// x\n{access}")), [2], "{access}");
    }
    assert_eq!(
        lines("parameters\n    .entry(\n        \"frame\",\n    )"),
        [3]
    );
    for name in [
        r#"// json.pointer("/parameters/frame/width")"#,
        r#"value_of("frame.width", json)"#,
        r#"["frame", "glazing"]"#,
        r#"for part in ["frame"] {}"#,
        r#""frame" | "mullion" => surface,"#,
        r#"json.pointer("/parameters/frameWidth")"#,
        "types.insert((id.to_string(), slot.detail.field()));",
        "let (name, field) = (detail.name(), detail.field());",
        "[detail.name(), detail.field()]",
        "[detail.field()]",
    ] {
        assert_eq!(lines(name), [0; 0], "{name}");
    }
}
