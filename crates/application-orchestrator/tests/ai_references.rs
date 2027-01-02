//! Referenzen im Auftrag an die KI (#228) at Seam B (ADR 0001): `#wall-001`,
//! `#wall-001.height` und `#storey-ground` im Text des Auftrags gehen mit Details in den
//! Kontext (die Parameter des Bauteils), der Rest des Modells bleibt bei der Übersicht.
//! Der Kontext ist der Systemtext der Anfrage, den der [`ScriptedProvider`] festhält.

use std::sync::{Arc, Mutex};

use ai_provider::{AiProvider, ScriptedProvider};
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderStatus, run_ai_order};
use application_orchestrator::{NewWall, Orchestrator, ParameterSetting, ParameterValue};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The project `valid-wall-hosted-opening` (wall-001 with window-001 and door-001 on the
/// Storey „Ground Storey“) plus a second wall with a thickness of 0.31 m, open in a new
/// orchestrator that has a provider with one answer. Returns the ID of the second wall.
fn open_with_two_walls(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture, String) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator
        .create_wall(&NewWall {
            base_storey: "storey-ground".to_string(),
            start: [0.0, 3.0],
            end: [4.0, 3.0],
            parameters: [("height", 2.8), ("thickness", 0.31)]
                .map(|(key, value)| ParameterSetting {
                    key: key.to_string(),
                    value: Some(ParameterValue::Number(value)),
                })
                .to_vec(),
            connections: Default::default(),
        })
        .unwrap();
    let other = orchestrator
        .component_list()
        .unwrap()
        .into_iter()
        .map(|entry| entry.id)
        .find(|id| id != "wall-001" && id.starts_with("wall-"))
        .expect("the new wall");
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project, other)
}

fn answering() -> Arc<ScriptedProvider> {
    Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Ok." }]"#).unwrap())
}

/// The system text (the context) of the one request the order sent.
fn context_of(
    orchestrator: &Mutex<Orchestrator>,
    provider: &ScriptedProvider,
    text: &str,
) -> String {
    let order = AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: None,
    };
    let end = run_ai_order(orchestrator, &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered);
    let requests = provider.requests();
    assert_eq!(requests.len(), 1);
    requests[0].system.clone()
}

#[test]
fn an_order_with_a_parameter_reference_has_the_parameters_of_that_component_in_the_context() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let (orchestrator, _project, other) = open_with_two_walls(&user_data, provider.clone());

    let context = context_of(&orchestrator, &provider, "Mach #wall-001.height höher");

    // wall-001 has 0.24 m of thickness, the other wall 0.31 m: only the first one is read.
    // The overview has both thicknesses as Kennwerte (#284), so look at the referenced part.
    let (overview, referenced) = context
        .split_once("Referenziert")
        .expect("a referenced part");
    assert!(referenced.contains("\"thickness\""), "{referenced}");
    assert!(referenced.contains("0.24"), "{referenced}");
    assert!(!referenced.contains("0.31"), "{referenced}");
    // The rest of the model stays in the overview, with the Kennwerte but not all parameters.
    assert!(overview.contains(&other), "{overview}");
    assert!(overview.contains("0.31"), "{overview}");
    assert!(!context.contains("insetReference"), "{context}");
}

#[test]
fn an_order_without_a_reference_has_only_the_key_values_in_the_context() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let (orchestrator, _project, _other) = open_with_two_walls(&user_data, provider.clone());

    let context = context_of(&orchestrator, &provider, "Was steckt im Modell?");

    assert!(!context.contains("Referenziert"), "{context}");
    // #284: the thickness is a Kennwert of the overview, a parameter like insetReference is
    // not (the sill height is one since #293, the threshold height since #434).
    assert!(!context.contains("insetReference"), "{context}");
}

#[test]
fn a_reference_to_a_storey_names_its_components_and_one_to_a_window_gives_its_parameters() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let (orchestrator, _project, other) = open_with_two_walls(&user_data, provider.clone());

    let context = context_of(
        &orchestrator,
        &provider,
        "Zeig mir #storey-ground und #window-001.",
    );

    // Only the referenced part: the other wall shows up there only as a component of the
    // Storey, and the window gives its parameters since it has typed ones (#331).
    let (_, referenced) = context
        .split_once("Referenziert")
        .expect("a referenced part");
    assert!(referenced.contains("storey-ground"), "{referenced}");
    assert!(referenced.contains(&other), "{referenced}");
    assert!(referenced.contains("window-001"), "{referenced}");
    assert!(referenced.contains("sillHeight"), "{referenced}");
    assert!(!referenced.contains("Unbekannt"), "{referenced}");
}

#[test]
fn an_unknown_reference_is_said_in_the_context_and_does_not_fail_the_order() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let (orchestrator, _project, _other) = open_with_two_walls(&user_data, provider.clone());

    let context = context_of(
        &orchestrator,
        &provider,
        "Was ist #wall-099 und was ist #wall-001.gibtesnicht?",
    );

    assert!(context.contains("Unbekannte Referenzen"), "{context}");
    assert!(context.contains("#wall-099"), "{context}");
    assert!(context.contains("#wall-001.gibtesnicht"), "{context}");
}

#[test]
fn a_reference_to_a_branch_id_is_read_whole() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let (orchestrator, _project, _other) = open_with_two_walls(&user_data, provider.clone());

    let context = context_of(&orchestrator, &provider, "Was ist #wall~DV-7f3k9q?");

    // #456: the `~` of a Branch ID belongs to the reference.
    assert!(context.contains("#wall~DV-7f3k9q"), "{context}");
}

#[test]
fn a_parameter_key_with_parts_is_known_and_a_full_stop_after_the_reference_is_not_part_of_it() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let (orchestrator, _project, other) = open_with_two_walls(&user_data, provider.clone());

    let context = context_of(
        &orchestrator,
        &provider,
        &format!("Welche Fläche hat #{other}.sideSurfaces.left? Und #wall-001.height."),
    );

    assert!(context.contains("Referenziert"), "{context}");
    assert!(!context.contains("Unbekannte Referenzen"), "{context}");
}

/// A promoted detail has the parameters of its detail and no other (#643).
#[test]
fn a_parameter_of_another_detail_is_unknown_at_a_promoted_one() {
    let user_data = UserDataFolder::new();
    let provider = answering();
    let project = support::fixture_project("valid-part");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());

    let context = context_of(
        &Mutex::new(orchestrator),
        &provider,
        "Mach #part-001.frame.width breiter, nicht #part-001.glazing.thickness",
    );

    let (known, unknown) = context
        .split_once("Unbekannte Referenzen")
        .expect("an unknown reference");
    let (_, referenced) = known.split_once("Referenziert").expect("a referenced part");
    assert!(referenced.contains("\"frame.width\""), "{referenced}");
    assert!(!referenced.contains("glazing."), "{referenced}");
    assert!(unknown.contains("#part-001.glazing.thickness"), "{unknown}");
    assert!(!unknown.contains("frame.width"), "{unknown}");
}
