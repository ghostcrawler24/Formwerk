//! The Component Kind (Bauteilart) of a 3D Object: the kernel reads it from the text in
//! the field `type` of the record when it loads the project, and the kind knows its display
//! name and the name of its standard Layer; an unknown kind keeps its text (#260).

use project_kernel::{ComponentKind, load_project};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

fn object_record(id: &str, object_type: &str) -> String {
    format!(
        r#"{{
  "id": "{id}",
  "recordSchemaVersion": 1,
  "type": "{object_type}",
  "role": "block"
}}
"#
    )
}

#[test]
fn loading_reads_the_kind_from_the_text_in_the_record() {
    let fixture = ProjectFixture::new();
    for (id, object_type) in [
        ("wall-001", "wall"),
        ("slab-001", "slab"),
        ("column-001", "column"),
        ("beam-001", "beam"),
        ("window-001", "window"),
        ("door-001", "door"),
        ("generic-001", "genericObject"),
        ("chair-001", "chair"),
    ] {
        fixture.write(
            &format!("objects/{id}/object.json"),
            object_record(id, object_type),
        );
    }

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let kinds: Vec<(&str, ComponentKind)> = snapshot
        .objects()
        .iter()
        .map(|object| (object.id(), object.kind().clone()))
        .collect();

    assert_eq!(
        kinds,
        vec![
            ("beam-001", ComponentKind::Beam),
            ("chair-001", ComponentKind::Other("chair".to_string())),
            ("column-001", ComponentKind::Column),
            ("door-001", ComponentKind::Door),
            ("generic-001", ComponentKind::GenericObject),
            ("slab-001", ComponentKind::Slab),
            ("wall-001", ComponentKind::Wall),
            ("window-001", ComponentKind::Window),
        ]
    );
}

#[test]
fn a_kind_names_itself_and_its_standard_layer() {
    let names: Vec<(&str, &str, &str)> = ["wall", "window", "door", "slab"]
        .into_iter()
        .map(|text| {
            let kind = ComponentKind::from_record_text(text);
            (
                kind.display_name(),
                kind.display_name_with_article(),
                kind.default_layer_name(),
            )
        })
        .collect();

    assert_eq!(
        names,
        vec![
            ("Wand", "Die Wand", "Wand"),
            ("Fenster", "Das Fenster", "Wand"),
            ("Tür", "Die Tür", "Wand"),
            // No display name of its own yet: messages call it what they call any kind.
            ("Bauteil", "Das Bauteil", "Wand"),
        ]
    );
}

#[test]
fn an_unknown_kind_keeps_its_text_and_is_not_one_of_the_known_kinds() {
    let chair = ComponentKind::from_record_text("chair");

    assert_eq!(chair, ComponentKind::Other("chair".to_string()));
    assert_eq!(chair.record_text(), "chair");
    assert!(!chair.is_known());
    assert_eq!(chair.display_name(), "Bauteil");
    assert_eq!(chair.default_layer_name(), "Wand");

    for text in [
        "wall",
        "slab",
        "column",
        "beam",
        "window",
        "door",
        "genericObject",
    ] {
        let kind = ComponentKind::from_record_text(text);
        assert!(kind.is_known(), "{text} is one of the MVP kinds");
        assert_eq!(kind.record_text(), text);
    }
}
