//! Doku für die KI (#286) at Seam B (ADR 0001): the tool `describe_type`, offered in every
//! mode, describes a Component Kind, a kind of CAD Attribute, `project`, `storeys` or a
//! command of `propose_change` with its fields and rules, or a term of `GLOSSARY.md`, as
//! Markdown; an unknown name gives the list of the known ones. The order goes to a scripted
//! fake provider ([`ScriptedProvider`]), which keeps what it got.

use std::sync::{Arc, Mutex};

use ai_provider::{AiMessage, AiProvider, AiRequest, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{
    AiCancel, AiChatLine, AiMode, AiOrder, AiOrderEnd, AiOrderStatus, run_ai_order,
};
use project_kernel::{ComponentKind, component_module};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// The project `valid-wall-hosted-opening` (wall-001 with window-001 and door-001 in it)
/// open in a new orchestrator that has `provider` as its only AI provider.
fn open_with(
    user_data: &UserDataFolder,
    provider: Arc<dyn AiProvider>,
) -> (Mutex<Orchestrator>, ProjectFixture) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider("fake", "Fake", provider);
    (Mutex::new(orchestrator), project)
}

fn order(text: &str, mode: AiMode) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: None,
        model: None,
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, order: &AiOrder) -> AiOrderEnd {
    run_ai_order(orchestrator, order, &AiCancel::new())
}

/// The results of the tools the provider called, in its last request, one per call.
fn tool_results(request: &AiRequest) -> Vec<String> {
    match request.messages.last() {
        Some(AiMessage::ToolResults { results }) => results
            .iter()
            .map(|result| {
                assert!(!result.is_error, "{}", result.content);
                result.content.clone()
            })
            .collect(),
        other => panic!("the last message should hold tool results, is {other:?}"),
    }
}

/// What `describe_type` gave for each of `names`, asked in one round in Ask Mode, and the
/// lines of the chat.
fn describe(names: &[&str]) -> (Vec<String>, Vec<AiChatLine>) {
    let calls: Vec<String> = names
        .iter()
        .map(|name| {
            format!(r#"{{ "name": "describe_type", "arguments": {{ "name": "{name}" }} }}"#)
        })
        .collect();
    let script = format!(
        r#"[{{ "toolCalls": [{}] }}, {{ "text": "Fertig." }}]"#,
        calls.join(", ")
    );
    let provider = Arc::new(ScriptedProvider::from_json(&script).unwrap());
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(&user_data, provider.clone());

    let end = run(&orchestrator, &order("Was ist das?", AiMode::Ask));

    assert_eq!(end.status, AiOrderStatus::Answered, "{:?}", end.lines);
    let requests = provider.requests();
    assert_eq!(requests.len(), 2);
    (tool_results(&requests[1]), end.lines)
}

/// The line of `text` that names the field `key`, as `` `key` ``.
fn field_line<'t>(text: &'t str, key: &str) -> &'t str {
    let name = format!("`{key}`");
    text.lines()
        .find(|line| line.trim_start().starts_with(&format!("- {name}")))
        .unwrap_or_else(|| panic!("no line for {name} in\n{text}"))
}

#[test]
fn describe_type_gives_the_fields_of_the_wall_with_unit_bounds_and_standard_and_its_rules() {
    let (results, lines) = describe(&["wall"]);

    let wall = &results[0];
    let thickness = field_line(wall, "thickness");
    // The bound stands only in the definition of the parameter (M3.6): greater than zero.
    assert!(thickness.contains("Länge in m"), "{thickness}");
    assert!(thickness.contains("> 0"), "{thickness}");
    assert!(thickness.contains("Standard: 0.24"), "{thickness}");
    assert!(thickness.contains("structure = thickness"), "{thickness}");
    let reference_side = field_line(wall, "referenceSide");
    assert!(reference_side.contains("center"), "{reference_side}");
    assert!(wall.contains("Base Storey"), "{wall}");
    let rules = component_module(&ComponentKind::Wall).unwrap().rules();
    for rule in rules {
        assert!(wall.contains(rule), "{rule} is missing in\n{wall}");
    }
    assert_eq!(
        lines[0],
        AiChatLine::System {
            ok: true,
            text: "Typ wall beschrieben".to_string(),
        }
    );
}

#[test]
fn describe_type_names_where_each_field_of_the_wall_stands_in_its_record() {
    let (results, _) = describe(&["wall", "slab"]);

    let [wall, slab] = results.as_slice() else {
        panic!("two results: {results:?}");
    };
    for (key, path) in [
        ("height", "parameters.height"),
        ("topStorey", "references.topStorey"),
        ("arcAngle", "placement.arcAngle"),
        ("layerRef", "layerRef"),
        ("sideSurfaces.left", "parameters.sideSurfaces.left"),
        ("description", "description"),
    ] {
        let line = field_line(wall, key);
        assert!(line.contains(&format!("im Record `{path}`")), "{line}");
    }
    // A choice of the dialog that the record holds as other fields.
    for key in ["structure", "separateSides"] {
        let line = field_line(wall, key);
        assert!(line.contains("kein Feld des Records"), "{line}");
        assert!(!line.contains("im Record `"), "{line}");
    }
    let description = field_line(slab, "description");
    assert!(
        description.contains("im Record `description`"),
        "{description}"
    );
}

/// The contour and the Surfaces of the slab (#480): each field with its place in the record,
/// and which Surface a side shows. `createSlab` names them as examples.
#[test]
fn describe_type_names_contour_and_surfaces_of_the_slab_and_which_surface_a_side_shows() {
    let (results, _) = describe(&["slab", "createSlab"]);

    let [slab, create_slab] = results.as_slice() else {
        panic!("two results: {results:?}");
    };
    for key in [
        "cutContourPen",
        "cutContourLineTypeRef",
        "surface",
        "sideSurfaces.top",
        "sideSurfaces.bottom",
        "sideSurfaces.edge",
    ] {
        let line = field_line(slab, key);
        assert!(
            line.contains(&format!("im Record `parameters.{key}`")),
            "{line}"
        );
    }
    let separate = field_line(slab, "separateSides");
    assert!(separate.contains("kein Feld des Records"), "{separate}");
    let rule = |part: &str| {
        slab.lines()
            .find(|line| line.starts_with("- ") && line.contains(part))
            .unwrap_or_else(|| panic!("no rule with {part} in\n{slab}"))
    };
    let surfaces = rule("gilt für alle Seiten");
    for part in [
        "(top)",
        "(bottom)",
        "(edge",
        "vorgeht",
        "Baustoff ihrer Schicht",
    ] {
        assert!(surfaces.contains(part), "{part}: {surfaces}");
    }
    let contour = rule("Der Konturstift");
    for part in ["Stift 1", "durchgezogen", "Aussparungen"] {
        assert!(contour.contains(part), "{part}: {contour}");
    }
    for key in [
        "cutContourPen",
        "cutContourLineTypeRef",
        "surface",
        "sideSurfaces.top",
    ] {
        assert!(create_slab.contains(key), "{key}: {create_slab}");
    }
}

/// A command can have more than one example (#480): the wall's thickness, then the Surfaces
/// and the pen of a slab.
#[test]
fn describe_type_shows_every_example_of_a_command() {
    let (results, _) = describe(&["changeObjectParameters"]);

    let examples: Vec<&str> = results[0].split("## Beispiel").skip(1).collect();
    assert_eq!(examples.len(), 2, "{}", results[0]);
    assert!(examples[0].contains("\"wall-002\""), "{}", examples[0]);
    assert!(examples[1].contains("\"slab-001\""), "{}", examples[1]);
    assert!(examples[1].contains("\"cutContourPen\""), "{}", examples[1]);
}

#[test]
fn describe_type_gives_the_rules_of_an_opening_and_the_fields_of_attributes_project_and_storeys() {
    let (results, _) = describe(&["window", "assembly", "project", "storeys"]);

    let [window, assembly, project, storeys] = results.as_slice() else {
        panic!("four results: {results:?}");
    };
    assert!(
        window.contains("darf über Länge und Höhe ihrer Wand hinausragen"),
        "{window}"
    );
    assert!(window.contains("subblockDetached"), "{window}");
    // The layers of an Assembly are a table, a row per layer with its columns.
    assert!(
        field_line(assembly, "layers").contains("Tabelle"),
        "{assembly}"
    );
    assert!(
        field_line(assembly, "thickness").contains("Länge in m"),
        "{assembly}"
    );
    assert!(field_line(project, "name").contains("Text"), "{project}");
    assert!(
        field_line(project, "units.length").contains("mm"),
        "{project}"
    );
    assert!(
        field_line(storeys, "elevation").contains("metres"),
        "{storeys}"
    );
}

#[test]
fn describe_type_looks_up_a_term_of_the_glossary_in_english_and_german() {
    let (results, _) = describe(&["Subblock", "bezugsseite"]);

    assert!(
        results[0].contains("3D Object, das nur in seinem Host existiert"),
        "{}",
        results[0]
    );
    assert!(
        results[0].contains("_Avoid_: Child Object"),
        "{}",
        results[0]
    );
    assert!(
        results[1].contains("Reference Side (Bezugsseite)"),
        "{}",
        results[1]
    );
}

/// #595: the fields of a Saved View with the settings that give them, and the terms it needs.
#[test]
fn describe_type_explains_view_saved_view_and_what_a_saved_view_is_shown_with() {
    let (results, _) = describe(&[
        "view",
        "savedView",
        "Umbau-Filter",
        "Modellansichtsoptionen",
        "Override-Regel",
        "renovationFilter",
        "createSavedView",
    ]);

    let [
        view,
        saved_view,
        filter,
        options,
        rule,
        filter_fields,
        command,
    ] = results.as_slice()
    else {
        panic!("seven results: {results:?}");
    };
    assert!(field_line(view, "storeyRef").contains("Storey"), "{view}");
    assert!(view.contains("`createFloorPlanView`"), "{view}");
    assert!(view.contains("**View**"), "the term: {view}");
    for (field, setting) in [
        ("scale", "Einstellung `scale`"),
        ("penSetRef", "Einstellung `combination`"),
    ] {
        assert!(
            field_line(saved_view, field).contains(setting),
            "{field}: {saved_view}"
        );
    }
    for field in ["overrideRuleRefs", "display.style"] {
        field_line(saved_view, field);
    }
    assert!(
        saved_view.contains("**Saved View"),
        "the term: {saved_view}"
    );
    for (name, term) in [
        ("Renovation Filter (Umbau-Filter)", filter),
        ("Model View Options (Modellansichtsoptionen)", options),
        ("Override Rule (Override-Regel)", rule),
    ] {
        assert!(term.contains(name), "{name}: {term}");
    }
    assert!(
        filter_fields.contains("cad/renovation-filters.json"),
        "{filter_fields}"
    );
    // It changes no component, so no lock blocks it.
    assert!(command.contains("Saved View anlegen"), "{command}");
    assert!(command.contains("betreffen ihn nicht"), "{command}");
    assert!(
        field_line(command, "viewId").contains("view-001"),
        "{command}"
    );
}

/// #596: the fields of the drawing, that the geometry is none of them, and the locks.
#[test]
fn describe_type_explains_the_view_override_and_its_commands() {
    let (results, _) = describe(&[
        "viewOverride",
        "View Override",
        "setViewOverride",
        "resetViewOverrides",
    ]);

    let [fields, term, set, reset] = results.as_slice() else {
        panic!("four results: {results:?}");
    };
    for field in ["visibility", "pen", "color", "fill", "lineTypeRef"] {
        field_line(fields, field);
    }
    for text in [
        "nie die Geometrie",
        "`setViewOverride`",
        "`resetViewOverrides`",
        "AI Access",
        "**View Override**",
    ] {
        assert!(fields.contains(text), "{text}: {fields}");
    }
    assert!(term.contains("**View Override**"), "{term}");
    for command in [set, reset] {
        assert!(command.contains("für die KI gesperrt"), "{command}");
        field_line(command, "entityIds");
    }
}

/// The two forms of an ID (#462, ADR 0019): `branchId` and `ids` explain Main ID, Branch
/// ID, Branch Code, the field `branchId`, the mapping and that the AI gives no ID.
#[test]
fn describe_type_explains_main_id_branch_id_branch_code_and_the_mapping() {
    let (results, _) = describe(&["branchId", "IDs"]);

    assert_eq!(results[0], results[1]);
    for text in [
        "Main ID",
        "`wall-015`",
        "Branch ID",
        "`wall~DV-7f3k9q`",
        "Branch Code",
        "`branch-codes.json`",
        "`branchId`",
        "`mainIds`",
        "keine ID vor",
    ] {
        assert!(results[0].contains(text), "{text}: {}", results[0]);
    }
}

#[test]
fn describe_type_gives_the_coordinate_system_in_english_and_german() {
    let (results, _) = describe(&["Coordinate System", "koordinatensystem"]);

    for result in &results {
        assert!(
            result.contains("Coordinate System (Koordinatensystem)"),
            "{result}"
        );
        assert!(result.contains("+x nach rechts (Osten)"), "{result}");
        assert!(result.contains("+y nach oben (Norden)"), "{result}");
        assert!(result.contains("Projektnullpunkt"), "{result}");
    }
}

#[test]
fn describe_type_gives_the_fields_of_a_command_and_what_blocks_it() {
    let (results, _) = describe(&["moveCorner"]);

    let command = &results[0];
    assert!(command.contains("Ecke verschieben"), "{command}");
    assert!(
        field_line(command, "target").contains("[x, y]"),
        "{command}"
    );
    // From the doc comment of the command, and what blocks every command.
    assert!(command.contains("Blocked when"), "{command}");
    assert!(command.contains("no longer touches"), "{command}");
    assert!(command.contains("Validation Error"), "{command}");
}

#[test]
fn an_unknown_name_gives_the_list_of_the_known_ones() {
    let (results, lines) = describe(&["chair"]);

    let list = &results[0];
    assert!(list.contains("„chair“"), "{list}");
    for name in [
        "`wall`",
        "`freeform`",
        "`genericObject`",
        "`part`",
        "`stair`",
        "`layer`",
        "`buildingMaterial`",
        "`project`",
        "`storeys`",
        "`view`",
        "`savedView`",
        "`viewOverride`",
        "`createWall`",
        "`createSavedView`",
        "`changeStoreys`",
        "Subblock",
        "Reference Side",
    ] {
        assert!(list.contains(name), "{name} is missing in\n{list}");
    }
    assert!(
        matches!(&lines[0], AiChatLine::System { ok: true, text } if text.contains("chair")),
        "{lines:?}"
    );
}

#[test]
fn describe_type_is_offered_in_every_mode_and_named_in_the_system_text() {
    for mode in [AiMode::Ask, AiMode::Approval, AiMode::FullAccess] {
        let provider = Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Hallo." }]"#).unwrap());
        let user_data = UserDataFolder::new();
        let (orchestrator, _project) = open_with(&user_data, provider.clone());

        run(&orchestrator, &order("Hallo?", mode));

        let request = &provider.requests()[0];
        assert!(
            request
                .tools
                .iter()
                .any(|tool| tool.name == "describe_type"),
            "{mode:?}"
        );
        assert!(
            request.system.contains("describe_type"),
            "{}",
            request.system
        );
    }
}

#[test]
fn describe_type_for_a_command_shows_its_example_with_the_input_and_the_files_after() {
    let (results, _) = describe(&["createWall", "deleteObjects"]);

    // The example is the one of the folder `fixtures/ai-examples/<befehl>/` (#287), which
    // `ai_examples.rs` plays; the input and the files after stand in the description as the
    // folder holds them.
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ai-examples/createWall");
    let read = |path: std::path::PathBuf| {
        std::fs::read_to_string(path)
            .unwrap()
            .replace("\r\n", "\n")
            .trim_end()
            .to_string()
    };
    let create_wall = &results[0];
    assert!(create_wall.contains("## Beispiel"), "{create_wall}");
    assert!(
        create_wall.contains(&read(folder.join("input.json"))),
        "{create_wall}"
    );
    assert!(
        create_wall.contains(&read(folder.join("after/objects/wall-007/object.json"))),
        "{create_wall}"
    );
    assert!(
        create_wall.contains("`objects/wall-007/object.json`"),
        "{create_wall}"
    );
    // A command that deletes files names them.
    let delete_objects = &results[1];
    assert!(
        delete_objects.contains("Gelöschte Dateien:\n\n- `objects/wall-006/object.json`"),
        "{delete_objects}"
    );
}

#[test]
fn describe_type_for_a_command_shows_the_changed_and_deleted_files_as_they_were_before() {
    let (results, _) = describe(&["moveObjects", "deleteObjects"]);

    // Both examples start from the project of the Testaufträge and change or delete
    // wall-006 (Story 41: the state before, not only the folder it comes from).
    let before = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/ai-tasks/project/objects/wall-006/object.json"),
    )
    .unwrap()
    .replace("\r\n", "\n");
    for example in &results {
        let (before_part, after_part) = example
            .split_once("Dateien nachher")
            .unwrap_or((example.as_str(), ""));
        assert!(
            before_part.contains("Dateien vorher (geänderte und gelöschte, vollständig):"),
            "{example}"
        );
        assert!(
            before_part.contains(&format!(
                "`objects/wall-006/object.json`\n\n```json\n{}\n```",
                before.trim_end()
            )),
            "{example}"
        );
        assert!(!after_part.contains("Dateien vorher"), "{example}");
    }
}

#[test]
fn a_kind_has_its_german_name_in_the_heading_if_it_has_one() {
    let (results, _) = describe(&["freeform", "genericObject", "stair"]);

    let headings: Vec<Option<&str>> = results.iter().map(|text| text.lines().next()).collect();
    assert_eq!(
        headings,
        [
            Some("# Bauteilart `freeform` (Freiform)"),
            Some("# Bauteilart `genericObject`"),
            Some("# Bauteilart `stair` (Treppe)")
        ]
    );
}

#[test]
fn describe_type_names_every_field_read_component_reads_for_every_kind() {
    // Every kind has a description since #283, also those without a parameter list of their
    // own (slab, window …), and read_component reads it: describe_type names it too.
    let kinds: Vec<&str> = ComponentKind::KNOWN
        .iter()
        .map(|kind| kind.record_text())
        .collect();
    let (results, _) = describe(&kinds);
    for (kind, text) in kinds.iter().zip(&results) {
        assert!(
            field_line(text, "description").contains("Text"),
            "{kind}:\n{text}"
        );
        assert!(!text.contains("liest sie nicht"), "{kind}:\n{text}");
    }

    // The keys read_component gives for wall-001 and window-001 are fields of their kind.
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[{ "toolCalls": [
                { "name": "read_component", "arguments": { "id": "wall-001" } },
                { "name": "read_component", "arguments": { "id": "window-001" } }
            ] }, { "text": "Fertig." }]"#,
        )
        .unwrap(),
    );
    let user_data = UserDataFolder::new();
    let (orchestrator, _project) = open_with(&user_data, provider.clone());
    run(&orchestrator, &order("Was ist das?", AiMode::Ask));
    let read = tool_results(&provider.requests()[1]);
    for (content, kind) in read.iter().zip(["wall", "window"]) {
        let component: serde_json::Value = serde_json::from_str(content).unwrap();
        let text = &results[kinds.iter().position(|known| *known == kind).unwrap()];
        let parameters = component["parameters"].as_object().unwrap();
        assert!(!parameters.is_empty(), "{content}");
        for key in parameters.keys() {
            field_line(text, key);
        }
    }
}
