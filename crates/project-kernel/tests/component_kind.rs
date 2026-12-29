//! The Component Kind (Bauteilart) of a 3D Object: the kernel reads it from the text in
//! the field `type` of the record when it loads the project, and the kind knows its display
//! name and the name of its standard Layer; an unknown kind keeps its text (#260).

use project_kernel::{ComponentKind, load_project, validate_project};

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
            ("chair-001", ComponentKind::Other("chair".to_string())),
            ("door-001", ComponentKind::Door),
            ("generic-001", ComponentKind::GenericObject),
            ("slab-001", ComponentKind::Slab),
            ("wall-001", ComponentKind::Wall),
            ("window-001", ComponentKind::Window),
        ]
    );
}

#[test]
fn a_kind_names_itself() {
    let names: Vec<(&str, &str)> = ["wall", "window", "door", "slab"]
        .into_iter()
        .map(|text| {
            let kind = ComponentKind::from_record_text(text);
            (kind.display_name(), kind.display_name_with_article())
        })
        .collect();

    assert_eq!(
        names,
        vec![
            ("Wand", "Die Wand"),
            ("Fenster", "Das Fenster"),
            ("Tür", "Die Tür"),
            // Since „Decke anlegen“ (#303).
            ("Decke", "Die Decke"),
        ]
    );
}

#[test]
fn a_kind_names_itself_in_the_plural_and_the_genitive_for_a_notice() {
    let names: Vec<(&str, &str)> = ["wall", "slab", "window", "door", "chair"]
        .into_iter()
        .map(|text| {
            let kind = ComponentKind::from_record_text(text);
            (kind.display_name_plural(), kind.display_name_genitive())
        })
        .collect();

    assert_eq!(
        names,
        vec![
            ("Wände", "der Wand"),
            ("Decken", "der Decke"),
            ("Fenster", "des Fensters"),
            ("Türen", "der Tür"),
            ("Bauteile", "des Bauteils"),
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

    for text in ["wall", "slab", "window", "door", "genericObject"] {
        let kind = ComponentKind::from_record_text(text);
        assert!(kind.is_known(), "{text} is one of the MVP kinds");
        assert_eq!(kind.record_text(), text);
    }
}

/// Column and beam are no kinds of the MVP (#546): their records are reported like the one
/// of any other unknown kind, without a rule of their own for the role or the ID.
#[test]
fn a_column_and_a_beam_are_reported_like_any_other_unknown_kind() {
    let fixture = ProjectFixture::empty_project();
    for object_type in ["chair", "column", "beam"] {
        fixture.write(
            &format!("objects/{object_type}/object.json"),
            object_record(&format!("thing-{object_type}"), object_type),
        );
    }

    let snapshot = load_project(fixture.path()).expect("fixture should load");
    let report = validate_project(&snapshot);
    let messages = |object_type: &str| {
        report
            .diagnostics()
            .iter()
            .filter(|diagnostic| {
                diagnostic.path().is_some_and(|path| {
                    path.ends_with(format!("objects/{object_type}/object.json"))
                })
            })
            .map(|diagnostic| diagnostic.message().replace(object_type, "<type>"))
            .collect::<Vec<_>>()
    };

    let unknown = messages("chair");
    assert!(
        unknown.contains(&"object type <type> is not part of the MVP object type set".to_string())
    );
    assert_eq!(messages("column"), unknown);
    assert_eq!(messages("beam"), unknown);
}
