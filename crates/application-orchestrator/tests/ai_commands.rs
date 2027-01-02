//! AI Command Registry (#511) at Seam B (ADR 0001): every Component Kind registers what the AI
//! can do with it. Every command of `propose_change`, as the schema the AI gets lists them, is
//! registered exactly once and has an AI Example and a doc; the test names the command that
//! lacks one. A new variant of `ProposedChange` needs its entry under `src/ai/commands/`.

use std::sync::{Arc, Mutex};

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::{
    AiCancel, AiMode, AiOrder, AiOrderStatus, ai_registrations, run_ai_order,
};
use project_kernel::ComponentKind;

mod support;
use support::{FakeEngine, UserDataFolder, orchestrator_with};

/// The commands of `propose_change` with their docs, from its schema as an order offers it.
fn offered_commands() -> Vec<(String, String)> {
    let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Fertig." }]"#).unwrap());
    let user_data = UserDataFolder::new();
    let project = support::fixture_project("ai-tasks/project");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), &user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider.clone());
    let order = AiOrder {
        max_rounds: None,
        text: "Was kannst du?".to_string(),
        mode: AiMode::Approval,
        provider: None,
        model: None,
    };
    let end = run_ai_order(&Mutex::new(orchestrator), &order, &AiCancel::new());
    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let request = &provider.requests()[0];
    let tool = request
        .tools
        .iter()
        .find(|tool| tool.name == "propose_change")
        .expect("Approval offers propose_change");
    // `change` refers to the type of the commands under `$defs`.
    let schema = &tool.input_schema;
    let reference = schema["properties"]["change"]["$ref"].as_str().unwrap();
    schema
        .pointer(reference.trim_start_matches('#'))
        .and_then(|commands| commands["oneOf"].as_array())
        .expect("the commands are the variants of change")
        .iter()
        .map(|variant| {
            let name = variant["properties"]["type"]["const"].as_str().unwrap();
            let doc = variant["description"].as_str().unwrap_or_default();
            (name.to_string(), doc.to_string())
        })
        .collect()
}

/// The registered commands, each with the number of its AI Examples.
fn registered_commands() -> Vec<(&'static str, usize)> {
    ai_registrations()
        .iter()
        .flat_map(|registration| registration.commands())
        .map(|command| (command.name(), command.example_count()))
        .collect()
}

/// What is missing for the commands `offered` (name, doc) in `registered` (name, number of
/// AI Examples), a sentence each.
fn problems(offered: &[(String, String)], registered: &[(&str, usize)]) -> Vec<String> {
    let mut problems = Vec::new();
    for (name, doc) in offered {
        let entries: Vec<usize> = registered
            .iter()
            .filter(|(registered, _)| registered == name)
            .map(|(_, examples)| *examples)
            .collect();
        match entries.as_slice() {
            [] => problems.push(format!(
                "{name} is not registered: it needs an entry in src/ai/commands/"
            )),
            [0] => problems.push(format!("{name} has no AI Example")),
            [_] => {}
            more => problems.push(format!("{name} is registered {} times", more.len())),
        }
        if doc.trim().is_empty() {
            problems.push(format!(
                "{name} has no doc: its variant of ProposedChange needs a doc comment"
            ));
        }
    }
    for (name, _) in registered {
        if !offered.iter().any(|(offered, _)| offered == name) {
            problems.push(format!("{name} is registered but no command"));
        }
    }
    problems
}

#[test]
fn every_command_is_registered_once_with_example_and_doc() {
    let offered = offered_commands();
    assert!(offered.iter().any(|(name, _)| name == "createWall"));
    let problems = problems(&offered, &registered_commands());
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The check above finds each gap and names the command.
#[test]
fn the_check_names_the_command_that_lacks_something() {
    let offered = [
        ("fine", "Doc."),
        ("missing", "Doc."),
        ("bare", "Doc."),
        ("twice", "Doc."),
        ("silent", ""),
    ]
    .map(|(name, doc)| (name.to_string(), doc.to_string()));
    let registered = [
        ("fine", 2),
        ("bare", 0),
        ("twice", 1),
        ("twice", 1),
        ("silent", 1),
        ("gone", 1),
    ];
    assert_eq!(
        problems(&offered, &registered),
        [
            "missing is not registered: it needs an entry in src/ai/commands/",
            "bare has no AI Example",
            "twice is registered 2 times",
            "silent has no doc: its variant of ProposedChange needs a doc comment",
            "gone is registered but no command",
        ]
    );
}

#[test]
fn every_component_kind_has_a_registration() {
    for kind in &ComponentKind::KNOWN {
        assert!(
            ai_registrations()
                .iter()
                .any(|registration| registration.kinds().contains(kind)),
            "{} has no registration in src/ai/commands/",
            kind.record_text()
        );
    }
}

/// The commands stand with the kind they are for, and those for no kind have their own place.
#[test]
fn commands_stand_with_their_kind_or_in_the_place_for_none() {
    let kinds_of = |name: &str| -> Vec<&str> {
        ai_registrations()
            .iter()
            .find(|registration| {
                registration
                    .commands()
                    .iter()
                    .any(|command| command.name() == name)
            })
            .unwrap_or_else(|| panic!("{name} is registered"))
            .kinds()
            .iter()
            .map(ComponentKind::record_text)
            .collect()
    };
    assert_eq!(kinds_of("trimWall"), ["wall"]);
    assert_eq!(kinds_of("editSlabSlope"), ["slab"]);
    assert_eq!(kinds_of("createDoor"), ["door"]);
    assert_eq!(kinds_of("createStair"), ["stair"]);
    assert_eq!(kinds_of("editWalkingLine"), ["stair"]);
    assert_eq!(kinds_of("moveOpenings"), ["window", "door"]);
    assert_eq!(kinds_of("promotePart"), ["window", "door"]);
    assert_eq!(kinds_of("demotePart"), ["part"]);
    for general in [
        "changeStoreys",
        "deleteObjects",
        "changeObjectParameters",
        "createSavedView",
        "changeSavedView",
        "createFloorPlanView",
        "setViewOverride",
        "resetViewOverrides",
    ] {
        assert!(kinds_of(general).is_empty(), "{general}");
    }
}
