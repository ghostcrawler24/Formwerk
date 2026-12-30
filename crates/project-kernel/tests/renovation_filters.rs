//! The Umbau-Filter as named entries (#586): the entries of `cad/renovation-filters.json`, a
//! kind of CAD Attribute of „Attribute ändern“, with per Renovation Status a `visible` and
//! how it is drawn (`pen`, `color`, `lineTypeRef`, #587), the supplied ones and a project from before without the file, at Seam A (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, MergeInfo, MergeSession,
    ParameterSetting, ParameterValue, ProjectChange, ValidationSeverity, apply_change,
    cad_attribute_usages, create_project, load_project, renovation_filter, renovation_filters,
    statuses_hidden_by, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FILE: &str = "cad/renovation-filters.json";

fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

/// A project from before #586: without the file and without its counter.
fn old_project() -> ProjectFixture {
    let fixture = new_project();
    std::fs::remove_file(fixture.path().join(FILE)).unwrap();
    let mut counters = json_of(&fixture, "id-counters.json");
    counters["counters"]
        .as_object_mut()
        .unwrap()
        .remove("renovation-filter");
    fixture.write("id-counters.json", counters.to_string());
    fixture
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn name(name: &str) -> ParameterSetting {
    ParameterSetting {
        key: "name".to_string(),
        value: Some(ParameterValue::Text(name.to_string())),
    }
}

fn hide(status: &str) -> ParameterSetting {
    ParameterSetting {
        key: format!("{status}.visible"),
        value: Some(ParameterValue::Switch(false)),
    }
}

/// A new Umbau-Filter `filter_name` that shows existing components only.
fn existing_only(filter_name: &str) -> CadAttributeEdit {
    CadAttributeEdit::Create {
        kind: CadAttributeKind::RenovationFilter,
        settings: vec![name(filter_name), hide("demolish"), hide("new")],
    }
}

fn change(fixture: &ProjectFixture, edit: CadAttributeEdit) -> ChangeOutcome {
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![edit]),
    )
    .unwrap()
}

/// `(id, name)` of the Umbau-Filters of the project in `fixture`.
fn filters(fixture: &ProjectFixture) -> Vec<(String, String)> {
    renovation_filters(&load_project(fixture.path()).unwrap())
        .iter()
        .map(|filter| (filter.id().to_string(), filter.name().to_string()))
        .collect()
}

fn named(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .collect()
}

const SUPPLIED: [(&str, &str); 3] = [
    ("renovation-filter-001", "Alle"),
    ("renovation-filter-002", "Neu und Bestand"),
    ("renovation-filter-003", "Abbruch und Bestand"),
];

/// The filters of a new project: those of a project from before, then each in shades of grey and
/// as a draft, and „Alle“ in SIA colours (#587).
const SUPPLIED_NEW: [&str; 10] = [
    "Alle",
    "Neu und Bestand",
    "Abbruch und Bestand",
    "Alle · Graustufen",
    "Neu und Bestand · Graustufen",
    "Abbruch und Bestand · Graustufen",
    "Alle · Entwurf",
    "Neu und Bestand · Entwurf",
    "Abbruch und Bestand · Entwurf",
    "Alle · SIA-Farben",
];

fn supplied_new() -> Vec<(String, String)> {
    SUPPLIED_NEW
        .iter()
        .enumerate()
        .map(|(index, name)| {
            (
                format!("renovation-filter-{:03}", index + 1),
                name.to_string(),
            )
        })
        .collect()
}

fn hidden(fixture: &ProjectFixture, chosen: Option<&str>) -> Vec<&'static str> {
    renovation_filter(&load_project(fixture.path()).unwrap(), chosen)
        .map(|filter| statuses_hidden_by(filter.json()))
        .unwrap_or_default()
}

#[test]
fn a_new_project_has_the_supplied_filters_in_its_file() {
    let fixture = new_project();

    assert_eq!(filters(&fixture), supplied_new());
    // The first counts without a choice: it leaves everything to the Pen Set.
    let shown = json!({ "visible": true });
    assert_eq!(
        json_of(&fixture, FILE)["entries"][0],
        json!({
            "id": "renovation-filter-001", "name": "Alle",
            "existing": shown, "demolish": shown, "new": shown
        })
    );
    assert_eq!(
        json_of(&fixture, FILE)["entries"][9],
        json!({
            "id": "renovation-filter-010",
            "name": "Alle · SIA-Farben",
            "existing": { "visible": true, "color": "#000000" },
            "demolish": { "visible": true, "color": "#ffcc00" },
            "new": { "visible": true, "color": "#ff0000" }
        })
    );
    assert_eq!(
        json_of(&fixture, FILE)["entries"][1],
        json!({
            "id": "renovation-filter-002",
            "name": "Neu und Bestand",
            "existing": { "visible": true, "color": "#000000" },
            "demolish": { "visible": false, "color": "#ffcc00" },
            "new": { "visible": true, "color": "#ff0000" }
        })
    );
    // Demolition dashed in shades of grey, by the Line Type „Gestrichelt“ of the project.
    assert_eq!(
        json_of(&fixture, FILE)["entries"][3]["demolish"],
        json!({ "visible": true, "color": "#999999", "lineTypeRef": "line-type-002" })
    );
    assert!(hidden(&fixture, None).is_empty());
    assert_eq!(
        hidden(&fixture, Some("renovation-filter-002")),
        ["demolish"]
    );
    assert_eq!(hidden(&fixture, Some("renovation-filter-003")), ["new"]);
    // A filter the project does not have stands for the first.
    assert!(hidden(&fixture, Some("renovation-filter-099")).is_empty());
}

#[test]
fn a_project_from_before_has_the_supplied_filters_without_the_file() {
    let fixture = old_project();

    assert_eq!(filters(&fixture), named(&SUPPLIED));
    assert_eq!(
        hidden(&fixture, Some("renovation-filter-002")),
        ["demolish"]
    );
    assert!(!fixture.path().join(FILE).exists());
}

#[test]
fn a_new_filter_in_a_project_from_before_keeps_the_supplied_ones() {
    let fixture = old_project();

    let outcome = change(&fixture, existing_only("Nur Bestand"));

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["renovation-filter-004"]);
    let mut expected = named(&SUPPLIED);
    expected.extend(named(&[("renovation-filter-004", "Nur Bestand")]));
    assert_eq!(filters(&fixture), expected);
    assert_eq!(
        hidden(&fixture, Some("renovation-filter-004")),
        ["demolish", "new"]
    );
}

#[test]
fn a_supplied_filter_of_a_project_from_before_can_be_changed_and_deleted() {
    let fixture = old_project();

    let changed = change(
        &fixture,
        CadAttributeEdit::Change {
            id: "renovation-filter-001".to_string(),
            settings: vec![hide("existing")],
        },
    );
    assert_eq!(changed.status(), ChangeStatus::Accepted);
    assert_eq!(hidden(&fixture, None), ["existing"]);

    let fixture = old_project();
    let deleted = change(
        &fixture,
        CadAttributeEdit::Delete {
            id: "renovation-filter-002".to_string(),
        },
    );
    assert_eq!(deleted.status(), ChangeStatus::Accepted);
    assert_eq!(filters(&fixture), named(&[SUPPLIED[0], SUPPLIED[2]]));
}

#[test]
fn validation_wants_a_filter_and_switches() {
    let fixture = new_project();
    let errors = |fixture: &ProjectFixture| -> Vec<String> {
        validate_project(&load_project(fixture.path()).unwrap())
            .diagnostics_of(ValidationSeverity::Error)
            .map(|diagnostic| diagnostic.message().to_string())
            .collect()
    };

    fixture.write(
        FILE,
        json!({ "recordSchemaVersion": 1, "entries": [{
            "id": "renovation-filter-001", "name": "Kaputt",
            "existing": true, "new": { "visible": "no" }
        }] })
        .to_string(),
    );
    assert_eq!(
        errors(&fixture),
        [
            "Renovation Filter renovation-filter-001 existing must be an object",
            "Renovation Filter renovation-filter-001 new.visible must be true or false",
        ]
    );

    fixture.write(
        FILE,
        json!({ "recordSchemaVersion": 1, "entries": [] }).to_string(),
    );
    assert_eq!(
        errors(&fixture),
        ["cad/renovation-filters.json must contain at least one Renovation Filter"]
    );
}

#[test]
fn two_branches_with_one_new_filter_each_merge_without_a_conflict() {
    // From a new project and from one from before, whose branches both get the file.
    for base in [new_project(), old_project()] {
        let target = copy(&base);
        change(&target, existing_only("Ziel"));
        let incoming = copy(&base);
        let new_id = change(&incoming, existing_only("Variante")).new_entity_ids()[0].clone();
        // A branch gives its own IDs: not the one `main` gave.
        let path = incoming.path().join(FILE);
        let own = std::fs::read_to_string(&path)
            .unwrap()
            .replace(&new_id, "renovation-filter~AB-7f3k9q");
        incoming.write(FILE, own);
        let load = |fixture: &ProjectFixture| load_project(fixture.path()).unwrap();

        let mut session = MergeSession::start(
            load(&base),
            load(&target),
            load(&incoming),
            MergeInfo {
                target: "main".to_string(),
                source: "variante".to_string(),
                base_commit: "b".repeat(40),
                target_commit: "t".repeat(40),
                source_commit: "s".repeat(40),
            },
        )
        .unwrap();
        session.keep_all();
        session.take_all_without_conflict();

        assert!(session.state().result().is_some(), "no contradiction");
        let outcome = session.finish("2026-12-29T10:00:00Z", "k3f9").unwrap();
        let merged = outcome
            .records()
            .iter()
            .find(|record| record.path().ends_with("renovation-filters.json"))
            .and_then(|record| record.after())
            .expect("the merge writes the file");
        for filter_name in ["Alle", "Neu und Bestand", "Ziel", "Variante"] {
            assert!(merged.contains(filter_name), "{filter_name} in {merged}");
        }
    }
}

/// A copy of the project in `fixture`.
fn copy(fixture: &ProjectFixture) -> ProjectFixture {
    let copy = ProjectFixture::empty_folder("Kopie");
    let mut folders = vec![fixture.path().to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let relative = path.strip_prefix(fixture.path()).unwrap();
                copy.write(
                    relative.to_str().unwrap(),
                    std::fs::read_to_string(&path).unwrap(),
                );
            }
        }
    }
    copy
}

/// A setting of the field `key` of a status, e.g. `demolish.color`.
fn text(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

#[test]
fn a_status_takes_a_pen_a_colour_and_a_line_type_and_an_emptied_field_goes() {
    let fixture = new_project();
    let change_first = |settings: Vec<ParameterSetting>| {
        let edit = CadAttributeEdit::Change {
            id: "renovation-filter-001".to_string(),
            settings,
        };
        assert_eq!(change(&fixture, edit).status(), ChangeStatus::Accepted);
        json_of(&fixture, FILE)["entries"][0]["demolish"].clone()
    };

    let set = change_first(vec![
        ParameterSetting::number("demolish.pen", 2.0),
        text("demolish.color", "#123456"),
        text("demolish.lineTypeRef", "line-type-003"),
    ]);
    assert_eq!(
        set,
        json!({ "visible": true, "color": "#123456", "pen": 2, "lineTypeRef": "line-type-003" })
    );

    let emptied = change_first(
        ["demolish.pen", "demolish.color", "demolish.lineTypeRef"]
            .map(|key| ParameterSetting {
                key: key.to_string(),
                value: None,
            })
            .to_vec(),
    );
    assert_eq!(emptied, json!({ "visible": true }));
}

#[test]
fn validation_wants_a_pen_number_a_colour_and_an_existing_line_type() {
    let fixture = new_project();
    fixture.write(
        FILE,
        json!({ "recordSchemaVersion": 1, "entries": [{
            "id": "renovation-filter-001", "name": "Kaputt",
            "existing": { "pen": 256 },
            "demolish": { "color": "gelb" },
            "new": { "lineTypeRef": "line-type-099" }
        }] })
        .to_string(),
    );

    let errors: Vec<String> = validate_project(&load_project(fixture.path()).unwrap())
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| diagnostic.message().to_string())
        .collect();

    assert_eq!(
        errors,
        [
            "Renovation Filter renovation-filter-001 existing.pen must be a pen number",
            "Renovation Filter renovation-filter-001 demolish.color must be #rrggbb",
            "Renovation Filter renovation-filter-001 new.lineTypeRef references missing Line Type line-type-099",
        ]
    );
}

#[test]
fn a_line_type_that_a_filter_names_counts_as_used() {
    let fixture = new_project();

    let usages = cad_attribute_usages(&load_project(fixture.path()).unwrap());

    // „Gestrichelt“ by the demolition of the three filters in shades of grey and of the three
    // drafts.
    assert_eq!(usages.get("line-type-002"), Some(&6));
}
