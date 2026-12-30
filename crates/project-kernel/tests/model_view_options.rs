//! The Modellansichtsoptionen as named entries (#588): the entries of
//! `cad/model-view-options.json`, a kind of CAD Attribute of „Attribute ändern“, with `hatches`,
//! `assemblies` and how detailed the kinds are drawn whose Component Module names stages for it
//! (#589), the supplied ones and a project from before without the file, at Seam A
//! (ADR 0001).

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOutcome, ChangeStatus, ComponentKind, MergeInfo,
    MergeSession, ModelViewSettings, ParameterKind, ParameterSetting, ParameterValue, PlanDisplay,
    ProjectChange, SavedViewSettings, ValidationSeverity, apply_change,
    cad_attribute_parameter_list, component_module, create_project, load_project,
    model_view_options, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FILE: &str = "cad/model-view-options.json";

/// What the floor plan shows without any option: everything.
fn everything() -> ModelViewSettings {
    ModelViewSettings {
        hatches: true,
        core_only: false,
        plan_displays: [].into(),
    }
}

/// What „Übersicht“ shows: no hatches, the core only, windows, doors and stairs simplified.
fn overview() -> ModelViewSettings {
    ModelViewSettings {
        hatches: false,
        core_only: true,
        plan_displays: [
            (ComponentKind::Window, PlanDisplay::Simplified),
            (ComponentKind::Door, PlanDisplay::Simplified),
            (ComponentKind::Stair, PlanDisplay::Simplified),
        ]
        .into(),
    }
}

fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

/// A project from before #588: without the file and without its counter.
fn old_project() -> ProjectFixture {
    let fixture = new_project();
    std::fs::remove_file(fixture.path().join(FILE)).unwrap();
    let mut counters = json_of(&fixture, "id-counters.json");
    counters["counters"]
        .as_object_mut()
        .unwrap()
        .remove("model-view-options");
    fixture.write("id-counters.json", counters.to_string());
    fixture
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn set(key: &str, value: ParameterValue) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(value),
    }
}

/// New Modellansichtsoptionen `name` that show the core of the Assemblies only.
fn core_only(name: &str) -> CadAttributeEdit {
    CadAttributeEdit::Create {
        kind: CadAttributeKind::ModelViewOptions,
        settings: vec![
            set("name", ParameterValue::Text(name.to_string())),
            set("assemblies", ParameterValue::Text("core".to_string())),
        ],
    }
}

fn change(fixture: &ProjectFixture, edit: CadAttributeEdit) -> ChangeOutcome {
    apply_change(
        fixture.path(),
        &ProjectChange::ChangeCadAttributes(vec![edit]),
    )
    .unwrap()
}

/// `(id, name)` of the Modellansichtsoptionen of the project in `fixture`.
fn options(fixture: &ProjectFixture) -> Vec<(String, String)> {
    model_view_options(&load_project(fixture.path()).unwrap())
        .iter()
        .map(|entry| (entry.id().to_string(), entry.name().to_string()))
        .collect()
}

fn named(entries: &[(&str, &str)]) -> Vec<(String, String)> {
    entries
        .iter()
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .collect()
}

const SUPPLIED: [(&str, &str); 2] = [
    ("model-view-options-001", "Detailliert"),
    ("model-view-options-002", "Übersicht"),
];

/// What a Saved View sets that names `chosen`, or none.
fn settings(fixture: &ProjectFixture, chosen: Option<&str>) -> ModelViewSettings {
    let kind = CadAttributeKind::ModelViewOptions;
    let view = SavedViewSettings {
        combinations: chosen
            .map(|id| (kind, id.to_string()))
            .into_iter()
            .collect(),
        ..SavedViewSettings::default()
    };
    view.applied(&load_project(fixture.path()).unwrap(), kind)
        .map(|options| ModelViewSettings::of(&options))
        .unwrap_or_default()
}

#[test]
fn a_new_project_has_the_supplied_options_in_its_file() {
    let fixture = new_project();

    assert_eq!(options(&fixture), named(&SUPPLIED));
    assert_eq!(
        json_of(&fixture, FILE)["entries"][1],
        json!({
            "id": "model-view-options-002",
            "name": "Übersicht",
            "hatches": false,
            "assemblies": "core",
            "window": { "display": "simplified" },
            "door": { "display": "simplified" },
            "stair": { "display": "simplified" }
        })
    );
    assert_eq!(settings(&fixture, None), everything());
    assert_eq!(
        settings(&fixture, Some("model-view-options-002")),
        overview()
    );
    // Options the project does not have stand for the first.
    assert_eq!(
        settings(&fixture, Some("model-view-options-099")),
        everything()
    );
}

#[test]
fn a_project_from_before_has_the_supplied_options_without_the_file() {
    let fixture = old_project();

    assert_eq!(options(&fixture), named(&SUPPLIED));
    assert_eq!(
        settings(&fixture, Some("model-view-options-002")),
        overview()
    );
    assert!(!fixture.path().join(FILE).exists());
}

#[test]
fn a_change_in_a_project_from_before_keeps_the_supplied_options() {
    let fixture = old_project();

    let outcome = change(&fixture, core_only("Rohbau"));

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["model-view-options-003"]);
    let mut expected = named(&SUPPLIED);
    expected.extend(named(&[("model-view-options-003", "Rohbau")]));
    assert_eq!(options(&fixture), expected);
    assert_eq!(
        settings(&fixture, Some("model-view-options-003")),
        ModelViewSettings {
            core_only: true,
            ..everything()
        }
    );

    let fixture = old_project();
    let changed = change(
        &fixture,
        CadAttributeEdit::Change {
            id: "model-view-options-001".to_string(),
            settings: vec![set("hatches", ParameterValue::Switch(false))],
        },
    );
    assert_eq!(changed.status(), ChangeStatus::Accepted);
    assert!(!settings(&fixture, None).hatches);

    let fixture = old_project();
    let deleted = change(
        &fixture,
        CadAttributeEdit::Delete {
            id: "model-view-options-001".to_string(),
        },
    );
    assert_eq!(deleted.status(), ChangeStatus::Accepted);
    assert_eq!(options(&fixture), named(&SUPPLIED[1..]));
}

#[test]
fn a_component_module_names_the_stages_its_kind_is_drawn_in() {
    // A kind only names its stages in its module; field, check and settings follow from it.
    let staged: Vec<ComponentKind> = ComponentKind::KNOWN
        .into_iter()
        .filter(|kind| !component_module(kind).unwrap().plan_displays().is_empty())
        .collect();
    assert_eq!(
        staged,
        [
            ComponentKind::Window,
            ComponentKind::Door,
            ComponentKind::Stair
        ]
    );

    let fixture = new_project();
    let parameters = cad_attribute_parameter_list(CadAttributeKind::ModelViewOptions);
    let fields: Vec<(String, String)> = parameters
        .iter()
        .filter(|parameter| parameter.key.ends_with(".display"))
        .map(|parameter| {
            let ParameterKind::Choice(options) = &parameter.kind else {
                panic!("{} is a choice", parameter.key);
            };
            let labels: Vec<&str> = options.iter().map(|option| option.label.as_str()).collect();
            assert_eq!(labels, ["Detailliert", "Vereinfacht"]);
            (parameter.key.clone(), parameter.label.clone())
        })
        .collect();
    assert_eq!(
        fields,
        named(&[
            ("window.display", "Fenster"),
            ("door.display", "Türen"),
            ("stair.display", "Treppen"),
        ])
    );

    let changed = change(
        &fixture,
        CadAttributeEdit::Change {
            id: "model-view-options-001".to_string(),
            settings: vec![set(
                "door.display",
                ParameterValue::Text("simplified".to_string()),
            )],
        },
    );
    assert_eq!(changed.status(), ChangeStatus::Accepted);
    let settings = settings(&fixture, None);
    assert_eq!(
        settings.plan_display(&ComponentKind::Door),
        PlanDisplay::Simplified
    );
    assert_eq!(
        settings.plan_display(&ComponentKind::Window),
        PlanDisplay::Detailed
    );
    // A kind without stages is drawn as ever.
    assert_eq!(
        settings.plan_display(&ComponentKind::Slab),
        PlanDisplay::Detailed
    );
}

#[test]
fn an_entry_from_before_the_stages_draws_windows_and_doors_detailed() {
    let fixture = new_project();
    fixture.write(
        FILE,
        json!({ "recordSchemaVersion": 1, "entries": [{
            "id": "model-view-options-001", "name": "Alt",
            "hatches": true, "assemblies": "full"
        }] })
        .to_string(),
    );

    assert_eq!(settings(&fixture, None), everything());
    let report = validate_project(&load_project(fixture.path()).unwrap());
    assert_eq!(report.diagnostics_of(ValidationSeverity::Error).count(), 0);
}

#[test]
fn validation_wants_an_entry_a_switch_and_a_known_choice() {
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
            "id": "model-view-options-001", "name": "Kaputt",
            "hatches": "no", "assemblies": "kern",
            "window": { "display": "simple" }, "door": "simplified"
        }] })
        .to_string(),
    );
    assert_eq!(
        errors(&fixture),
        [
            "Model View Options model-view-options-001 hatches must be true or false",
            r#"Model View Options model-view-options-001 assemblies must be "full" or "core""#,
            r#"Model View Options model-view-options-001 window.display must be "detailed" or "simplified""#,
            "Model View Options model-view-options-001 door must be an object",
        ]
    );

    fixture.write(
        FILE,
        json!({ "recordSchemaVersion": 1, "entries": [] }).to_string(),
    );
    assert_eq!(
        errors(&fixture),
        ["cad/model-view-options.json must contain at least one Model View Options"]
    );
}

#[test]
fn two_branches_with_one_new_entry_each_merge_without_a_conflict() {
    // From a new project and from one from before, whose branches both get the file.
    for base in [new_project(), old_project()] {
        let target = copy(&base);
        change(&target, core_only("Ziel"));
        let incoming = copy(&base);
        change(&incoming, core_only("Variante"));
        // A branch gives its own IDs: not the one `main` gave.
        let path = incoming.path().join(FILE);
        let own = std::fs::read_to_string(&path)
            .unwrap()
            .replace("model-view-options-003", "model-view-options~AB-7f3k9q");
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
            .find(|record| record.path().ends_with("model-view-options.json"))
            .and_then(|record| record.after())
            .expect("the merge writes the file");
        for name in ["Detailliert", "Übersicht", "Ziel", "Variante"] {
            assert!(merged.contains(name), "{name} in {merged}");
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
