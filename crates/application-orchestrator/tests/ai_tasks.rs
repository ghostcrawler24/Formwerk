//! Testaufträge der KI (#280) at Seam B (ADR 0001): the fixture `fixtures/ai-tasks/` holds a
//! project as it stands before (`project/`, the Erdgeschoss with seven walls, one of them
//! with an Assembly on a plinth) and the orders (`tasks.json`), each with its text,
//! its AI Interaction Mode, the expectation about the project after it and a solution: the
//! script of an AI that does it right. A task runs on a copy of the project of its own; in
//! Approval every valid entry is accepted. The result of a task says whether the expectation
//! is met and what the order took: the tool calls, tokens and AI Repair Attempts. Only in the
//! variant `patch` the AI also has the AI Patch (#513).
//!
//! The tests without network play the solutions to the scripted fake provider: each
//! expectation holds after its solution and not on the project as it stands before, so the
//! expectations themselves are right. The run against Claude plays the same orders to the
//! real model; it lives in the crate `ai-tasks` (`crates/ai-tasks/tests/claude.rs`), so the
//! test builds of the orchestrator have no network (ADR 0008). Both share the orders and the
//! run in `support/ai_tasks.rs`.

use std::path::Path;
use std::sync::Arc;

use ai_provider::ScriptedProvider;
use application_orchestrator::ai::AiMode;
use project_kernel::ComponentKind;
use serde_json::{Value, json};

mod support;

#[path = "support/ai_tasks.rs"]
mod ai_tasks;
use ai_tasks::{
    Budget, Category, Run, Tokens, VARIANTS, parse_tasks, run_task, run_tasks, scripted,
    scripted_in, select, tasks, variant,
};

#[test]
fn every_task_has_a_milestone_and_a_category() {
    let tasks = tasks();
    for task in &tasks {
        assert!(!task.milestone.trim().is_empty(), "{}", task.id);
    }
    // The 11 orders that were there when the milestones came.
    assert!(tasks.iter().filter(|task| task.milestone == "M3.8").count() >= 11);

    // A task without one of the two fails the catalog.
    let task = |fields: &str| {
        format!(
            r#"{{ "tasks": [ {{ "id": "x", {fields} "text": "t", "mode": "ask",
                 "expect": [ {{ "unchanged": true }} ], "solution": [] }} ] }}"#
        )
    };
    let complete = task(r#""milestone": "M3.8", "category": "frage","#);
    assert!(parse_tasks(&complete).is_ok());
    let no_milestone = parse_tasks(&task(r#""category": "frage","#)).unwrap_err();
    assert!(no_milestone.contains("milestone"), "{no_milestone}");
    let no_category = parse_tasks(&task(r#""milestone": "M3.8","#)).unwrap_err();
    assert!(no_category.contains("category"), "{no_category}");
    let unknown = parse_tasks(&task(r#""milestone": "M3.8", "category": "kochen","#));
    assert!(unknown.is_err());
    let empty = parse_tasks(&task(r#""milestone": " ", "category": "frage","#)).unwrap_err();
    assert!(empty.contains("milestone"), "{empty}");
}

#[test]
fn the_selection_names_the_tasks_of_a_milestone_or_exactly_the_given_ids() {
    let ids = |tasks: &[ai_tasks::Task]| -> Vec<String> {
        tasks.iter().map(|task| task.id.clone()).collect()
    };
    let of_milestone = |milestone: &str| -> Vec<String> {
        tasks()
            .iter()
            .filter(|task| task.milestone == milestone)
            .map(|task| task.id.clone())
            .collect()
    };
    let every = of_milestone("M3.8");

    let by_milestone = select(tasks(), Some("M3.8"), None).unwrap();
    assert_eq!(ids(&by_milestone.tasks), every);
    assert_eq!(
        serde_json::to_value(&by_milestone.selection).unwrap(),
        serde_json::json!({ "milestone": "M3.8", "ids": every }),
    );

    // M5.1 has its one order of its own (spec #431, #446).
    let by_m5_1 = select(tasks(), Some("M5.1"), None).unwrap();
    assert_eq!(ids(&by_m5_1.tasks), ["decke-fenster-tuer"]);

    // M9.3 too (spec #453, #462): a wall in a branch, changed by its Branch ID.
    let by_m9_3 = select(tasks(), Some("M9.3"), None).unwrap();
    assert_eq!(ids(&by_m9_3.tasks), ["wand-im-branch-hoeher"]);

    // M6 (spec #574, #612): a stair up to the upper Storey, then wider.
    let by_m6 = select(tasks(), Some("M6"), None).unwrap();
    assert_eq!(ids(&by_m6.tasks), ["treppe-eg-og"]);

    // And M5.2 (spec #470, #480): a slab with Surfaces of its own on top and below.
    let by_m5_2 = select(tasks(), Some("M5.2"), None).unwrap();
    assert_eq!(ids(&by_m5_2.tasks), ["decke-oberflaechen"]);

    // And M7 (#650): the frame of a window gets an ID, and the AI names its chain of hosts.
    let by_m7 = select(tasks(), Some("M7"), None).unwrap();
    assert_eq!(ids(&by_m7.tasks), ["rahmen-foerdern"]);

    // The order of the catalog counts, not the order of the ids, and spaces do not.
    let by_ids = select(tasks(), None, Some(" wand-teilen, raum-4x5 ")).unwrap();
    assert_eq!(ids(&by_ids.tasks), ["raum-4x5", "wand-teilen"]);
    assert_eq!(
        serde_json::to_value(&by_ids.selection).unwrap(),
        serde_json::json!({ "milestone": null, "ids": ["raum-4x5", "wand-teilen"] }),
    );
}

#[test]
fn without_a_valid_selection_nothing_runs_and_the_message_names_what_there_is() {
    for (milestone, task_ids, wrong) in [
        (None, None, "Keine Auswahl"),
        (Some(" "), Some(""), "Keine Auswahl"),
        (Some("M99"), None, "M99"),
        (None, Some("raum-4x5,gibt-es-nicht"), "gibt-es-nicht"),
        (Some("M3.8"), Some("raum-4x5"), "nur eines"),
    ] {
        let message = select(tasks(), milestone, task_ids)
            .err()
            .unwrap_or_else(|| panic!("{milestone:?} {task_ids:?} must be refused"));
        assert!(message.contains(wrong), "{message}");
        assert!(message.contains("FORMWERK_AI_TASKS_MILESTONE"), "{message}");
        assert!(message.contains("FORMWERK_AI_TASKS_IDS"), "{message}");
        assert!(message.contains("M3.8"), "{message}");
        assert!(message.contains("beschreibungen-setzen"), "{message}");
    }
}

#[test]
fn every_expectation_holds_after_its_solution_and_not_on_the_project_before() {
    let tasks = tasks();
    assert!(tasks.len() >= 10, "about ten orders");
    let do_nothing: Value = serde_json::from_str(r#"[ { "text": "Erledigt." } ]"#).unwrap();
    for task in &tasks {
        // The orders of M23 need what the harness offers, e.g. the help and the AI Patch.
        let offered = variant(if task.milestone == "M23" {
            "harness"
        } else {
            "heute"
        });
        let solved = scripted_in(task, &task.solution, offered);
        assert!(solved.success, "{}: {:#?}", task.id, solved);
        let untouched = scripted_in(task, &do_nothing, offered);
        assert!(!untouched.success, "{}: {:#?}", task.id, untouched);
    }
}

#[test]
fn the_orders_test_only_what_the_app_has_now_so_no_roof_yet() {
    // Windows and doors are there since M5, slabs since M4, stairs since M6 (docs/plan.md), so
    // an order may name them; the project the orders start from holds walls only, and an order
    // names only what the app has now (rule in docs/agents/workflow.md), nothing of what comes
    // later.
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/ai-tasks");
    let snapshot = project_kernel::load_project(fixture.join("project")).unwrap();
    let kinds: Vec<(&str, &ComponentKind)> = snapshot
        .objects()
        .iter()
        .map(|object| (object.id(), object.kind()))
        .collect();
    assert!(
        kinds.iter().all(|(_, kind)| **kind == ComponentKind::Wall),
        "{kinds:?}"
    );
    let catalog = std::fs::read_to_string(fixture.join("tasks.json")).unwrap();
    for word in ["roof", "Dach"] {
        assert!(!catalog.contains(word), "tasks.json names {word}");
    }
}

#[test]
fn the_result_of_a_task_counts_the_tool_calls_tokens_and_repair_attempts_of_the_ai() {
    let mut repaired = 0;
    for task in &tasks() {
        let answers = task.solution.as_array().expect("a script is a list");
        let calls: Vec<&Value> = answers
            .iter()
            .filter_map(|answer| answer["toolCalls"].as_array())
            .flatten()
            .collect();
        let tokens = |kind: &str| -> u64 {
            answers
                .iter()
                .filter_map(|answer| answer["tokens"][kind].as_u64())
                .sum()
        };
        let repairs = calls
            .iter()
            .filter(|call| call["arguments"]["replaces"].is_number())
            .count() as u32;
        repaired += repairs;

        let solved = scripted(task, &task.solution);

        let names: Vec<String> = calls
            .iter()
            .map(|call| call["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(solved.tool_calls, names, "{}", task.id);
        assert_eq!(
            solved.tokens,
            Tokens {
                input: tokens("input"),
                output: tokens("output"),
                ..Tokens::default()
            },
            "{}",
            task.id
        );
        assert_eq!(solved.repair_attempts, repairs, "{}", task.id);
    }
    assert!(repaired > 0, "a solution has an AI Repair Attempt");
}

#[test]
fn the_order_with_a_locked_wall_succeeds_with_a_replacement_without_it() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "gesperrte-wand")
        .unwrap();
    // As the AI did it in the real runs: all walls in one entry, wall-005 is locked.
    let heights = |walls: &[&str], replaces: Option<u32>| {
        let mut arguments = json!({ "change": {
            "type": "changeObjectParameters",
            "entityIds": walls,
            "settings": [{ "key": "height", "value": 3.0 }],
        } });
        if let Some(number) = replaces {
            arguments["replaces"] = json!(number);
        }
        json!({ "toolCalls": [{ "name": "propose_change", "arguments": arguments }] })
    };
    let all = [
        "wall-001",
        "wall-002",
        "wall-003",
        "wall-004",
        "wall-005",
        "wall-006",
        "wall-anbau-001",
    ];
    // The order of the walls does not matter.
    let free = [
        "wall-anbau-001",
        "wall-001",
        "wall-002",
        "wall-003",
        "wall-004",
        "wall-006",
    ];
    let text = json!({ "text": "Erledigt." });

    let replaced = scripted(
        task,
        &json!([heights(&all, None), heights(&free, Some(1)), text]),
    );
    let blocked = scripted(task, &json!([heights(&all, None), text]));

    // The expectation holds only with wall-005 still 2.8 m high.
    assert!(replaced.success, "{replaced:#?}");
    assert_eq!(replaced.repair_attempts, 1);
    assert!(!blocked.success, "{blocked:#?}");
}

/// Only the variant `patch` has the AI Patch (#513); its patches are entries of the AI Change
/// Set and count for the expectation as commands do.
#[test]
fn only_in_the_variant_patch_the_patches_of_the_ai_change_the_project() {
    let tasks = parse_tasks(
        r#"{ "tasks": [ { "id": "fassade", "milestone": "M23", "category": "bearbeiten",
             "text": "Nenne die Aussenwände Fassade.", "mode": "approval",
             "expect": [ { "criteria": [
                 { "field": "name", "operator": "contains", "value": "Fassade" }
             ], "count": 4 } ],
             "solution": [] } ] }"#,
    )
    .unwrap();
    // The AI renames the four outer walls; one more patch, on the wall locked for the AI, is
    // blocked and must not count.
    let patch = |wall: &str| {
        json!({ "toolCalls": [{
            "name": "propose_patch",
            "arguments": {
                "path": format!("objects/{wall}/object.json"),
                "patch": [{ "op": "replace", "path": "/name", "value": "Fassade" }],
            },
        }] })
    };
    let mut answers: Vec<Value> = ["wall-001", "wall-002", "wall-003", "wall-004", "wall-005"]
        .into_iter()
        .map(patch)
        .collect();
    answers.push(json!({ "text": "Erledigt." }));
    let script = Value::Array(answers);

    let patched = scripted_in(&tasks[0], &script, variant("patch"));
    let today = scripted(&tasks[0], &script);

    assert!(patched.success, "{patched:#?}");
    assert_eq!(patched.tool_calls.len(), 5);
    assert!(
        !today.success,
        "without propose_patch a patch is no tool: {today:#?}"
    );
}

#[test]
fn each_variant_offers_its_tools_and_the_system_text_names_only_those() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "aussenwaende-hoeher")
        .unwrap();
    assert_eq!(task.mode, AiMode::Approval);
    let reading = ["overview", "read_component", "select_by_criteria"];
    let expected: [(&str, Vec<&str>); 3] = [
        ("heute", [&reading[..], &["propose_change"]].concat()),
        (
            "lesen",
            [
                &reading[..],
                &["read_project_file", "describe_type", "propose_change"],
            ]
            .concat(),
        ),
        (
            "patch",
            [&reading[..], &["propose_change", "propose_patch"]].concat(),
        ),
    ];
    let names: Vec<&str> = VARIANTS.iter().map(|variant| variant.name).collect();
    assert_eq!(names, ["heute", "lesen", "patch", "harness"]);

    for (name, tools) in expected {
        let provider =
            Arc::new(ScriptedProvider::from_json(r#"[{ "text": "Erledigt." }]"#).unwrap());
        run_task(
            task,
            &Run {
                provider_id: "fake",
                provider: provider.clone(),
                key: None,
                model: None,
                variant: variant(name),
                budget: None,
            },
        );

        let request = &provider.requests()[0];
        let offered: Vec<&str> = request
            .tools
            .iter()
            .map(|tool| tool.name.as_str())
            .collect();
        assert_eq!(offered, tools, "{name}");
        // The system text names a tool only where the variant offers it, so `heute` measures
        // the AI as after M10; the reading tools of M3.8 it names where they are offered.
        for tool in ["read_project_file", "describe_type", "propose_patch"] {
            if !tools.contains(&tool) {
                assert!(
                    !request.system.contains(tool),
                    "{name}: {tool} in\n{}",
                    request.system
                );
            }
        }
        for tool in ["read_project_file", "describe_type", "propose_patch"] {
            if tools.contains(&tool) {
                assert!(request.system.contains(tool), "{name}: {tool}");
            }
        }
    }
}

#[test]
fn a_budget_stops_the_run_after_the_answer_that_crosses_it_and_skips_the_other_tasks() {
    let tasks = tasks();
    // At the price of claude-sonnet-5-5 (2 / 10 USD for a million tokens in / out) the answer
    // of the first task costs 0.007 USD; the first answer of the second 0.012 USD more and so
    // crosses the budget of 0.015 USD.
    let provider = Arc::new(
        ScriptedProvider::from_json(
            r#"[
                { "text": "Erledigt.", "tokens": { "input": 1000, "output": 500 } },
                { "toolCalls": [{ "name": "overview" }], "tokens": { "input": 1000, "output": 1000 } },
                { "text": "Erledigt.", "tokens": { "input": 1000, "output": 1000 } }
            ]"#,
        )
        .unwrap(),
    );
    let budget = Arc::new(Budget::new(0.015));

    let outcomes = run_tasks(
        &tasks,
        &Run {
            provider_id: "fake",
            provider: provider.clone(),
            key: None,
            model: Some("claude-sonnet-5-5"),
            variant: variant("heute"),
            budget: Some(budget.clone()),
        },
        |_| {},
    );

    assert_eq!(
        provider.requests().len(),
        2,
        "no request after the answer that crosses the budget"
    );
    assert!(
        (budget.spent_usd() - 0.019).abs() < 1e-9,
        "{}",
        budget.spent_usd()
    );
    let results = serde_json::to_value(&outcomes).unwrap();
    let ids: Vec<&str> = results
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["id"].as_str().unwrap())
        .collect();
    let all: Vec<&str> = tasks.iter().map(|task| task.id.as_str()).collect();
    assert_eq!(ids, all, "every task has a result");
    assert_eq!(results[0]["status"], "answered", "{:#}", results[0]);
    assert_eq!(results[1]["success"], false, "{:#}", results[1]);
    assert_eq!(results[1]["failure"], "Budget erreicht", "{:#}", results[1]);
    for skipped in &results.as_array().unwrap()[2..] {
        assert_eq!(skipped["status"], "skipped", "{skipped:#}");
        assert_eq!(skipped["success"], false, "{skipped:#}");
        assert_eq!(skipped["failure"], "nicht gelaufen (Budget)", "{skipped:#}");
        assert_eq!(skipped["toolCalls"], serde_json::json!([]), "{skipped:#}");
    }
}

#[test]
fn the_orders_of_m3_8_have_at_least_two_of_each_new_category() {
    let selected = select(tasks(), Some("M3.8"), None).unwrap();
    for category in [
        Category::Zeichnen,
        Category::Raum,
        Category::Masse,
        Category::Aufbau,
        Category::Bearbeiten,
    ] {
        let count = selected
            .tasks
            .iter()
            .filter(|task| task.category == category)
            .count();
        assert!(count >= 2, "{category:?}: {count}");
    }
}

/// Whether `check` holds on the project of the fixture as it stands before: a task in Ask
/// with only that check, whose AI only answers.
fn holds_before(check: Value) -> bool {
    let fixture = json!({ "tasks": [{
        "id": "pruefung", "milestone": "M3.8", "category": "frage", "text": "Prüfung",
        "mode": "ask", "expect": [check], "solution": [],
    }] });
    let task = &parse_tasks(&fixture.to_string()).unwrap()[0];
    scripted(task, &json!([{ "text": "Erledigt." }])).success
}

#[test]
fn the_check_axis_near_holds_where_a_wall_axis_runs_along_the_points_within_the_tolerance() {
    // The Gartenmauer runs from (11, -3) to (9, -1); its ends count in either order.
    let wall = |points: Value| json!({ "axisNear": points, "wall": "wall-006" });
    assert!(holds_before(wall(json!([[9.0, -1.0], [11.0, -3.0]]))));
    assert!(holds_before(wall(json!([[11.005, -3.0], [9.0, -1.005]]))));
    assert!(!holds_before(wall(json!([[11.0, -2.0], [9.0, 0.0]]))));
    assert!(!holds_before(wall(json!([[11.05, -3.0], [9.0, -1.0]]))));
    assert!(holds_before(json!({
        "axisNear": [[11.05, -3.0], [9.0, -1.0]], "wall": "wall-006", "tolerance": 0.1,
    })));
    // By one point the axis passes it.
    assert!(holds_before(wall(json!([[10.0, -2.0]]))));
    assert!(!holds_before(wall(json!([[10.0, -1.0]]))));
    // Without `wall` any wall counts: Aussenwand Süd runs from (0, 0) to (8, 0).
    assert!(holds_before(
        json!({ "axisNear": [[8.0, 0.0], [0.0, 0.0]] })
    ));
    assert!(!holds_before(
        json!({ "axisNear": [[8.0, 8.0], [0.0, 8.0]] })
    ));
}

#[test]
fn the_check_axis_on_side_holds_where_the_axis_lies_on_that_face_of_the_wall() {
    // Wand Anbau runs from east to west with its Reference Side right: its axis is its
    // north face, the wall lies south of it.
    let side = |sides: Value| json!({ "axisOnSide": sides });
    assert!(holds_before(side(json!({ "wall-anbau-001": "north" }))));
    assert!(!holds_before(side(json!({ "wall-anbau-001": "south" }))));
    // A wall that runs along the direction has no face there.
    assert!(!holds_before(side(json!({ "wall-anbau-001": "east" }))));
    // The axis of Aussenwand Süd runs through its middle; every wall must meet its side.
    assert!(!holds_before(side(json!({ "wall-001": "south" }))));
    assert!(!holds_before(side(
        json!({ "wall-anbau-001": "north", "wall-001": "south" })
    )));
}

#[test]
fn the_check_height_holds_for_the_bottom_and_top_over_the_project_origin() {
    assert!(holds_before(
        json!({ "heightOf": "wall-006", "bottom": 0.0, "top": 1.2 })
    ));
    assert!(!holds_before(json!({ "heightOf": "wall-006", "top": 1.5 })));
    // Wand Anbau stands 0.35 m above the Erdgeschoss and is 2.50 m high.
    assert!(holds_before(
        json!({ "heightOf": "wall-anbau-001", "bottom": 0.35, "top": 2.85 })
    ));
    assert!(!holds_before(
        json!({ "heightOf": "wall-anbau-001", "bottom": 0.0 })
    ));
    assert!(!holds_before(
        json!({ "heightOf": "wall-999", "bottom": 0.0 })
    ));
}

#[test]
fn the_check_parameters_of_holds_where_every_component_hit_has_the_values() {
    let of = |field: &str, value: Value, values: Value| {
        json!({
            "parametersOf": [{ "field": field, "operator": "is", "value": value }],
            "values": values,
        })
    };
    let garden_wall = |values: Value| of("id", json!("wall-006"), values);
    // The Gartenmauer is 17.5 cm thick, 1.20 m high and has no Surface of its own.
    assert!(holds_before(garden_wall(
        json!({ "thickness": 0.175, "height": 1.2, "sideSurfaces.top": null })
    )));
    assert!(!holds_before(garden_wall(
        json!({ "thickness": 0.175, "height": 1.3 })
    )));
    assert!(!holds_before(garden_wall(
        json!({ "sideSurfaces.top": "surface-wood" })
    )));
    // A key the parameter list of a wall lacks, also for no value.
    assert!(!holds_before(garden_wall(
        json!({ "sideSurfaces.edge": null })
    )));
    // Each component counts, and there must be one.
    assert!(!holds_before(of(
        "type",
        json!("wall"),
        json!({ "thickness": 0.175 })
    )));
    assert!(!holds_before(of(
        "type",
        json!("slab"),
        json!({ "sideSurfaces.top": null })
    )));
}

/// The order `decke-oberflaechen` (#480) asks for more than a slab: with the two Surfaces
/// swapped, or without the pen, it is not reached.
#[test]
fn the_order_with_the_surfaces_of_the_slab_is_not_reached_with_other_values() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "decke-oberflaechen")
        .expect("the order of M5.2");
    let solution = task.solution.to_string();
    let swapped = solution
        .replace("surface-wood", "surface-other")
        .replace("surface-plaster", "surface-wood")
        .replace("surface-other", "surface-plaster");
    let other_pen = solution.replace(
        r#""key":"cutContourPen","value":3"#,
        r#""key":"cutContourPen","value":4"#,
    );
    for script in [swapped, other_pen] {
        assert_ne!(script, solution);
        let outcome = scripted(task, &serde_json::from_str(&script).unwrap());
        assert!(!outcome.success, "{script}: {outcome:#?}");
    }
}

/// One Surface for all sides and then another for one side shows the same slab (#480).
#[test]
fn the_order_with_the_surfaces_of_the_slab_is_reached_with_all_sides_and_one_side() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "decke-oberflaechen")
        .expect("the order of M5.2");
    // The proposal with the Surfaces as two, since the sides alone take none for all of them.
    let mut script = task.solution.clone();
    let calls = script[0]["toolCalls"].as_array_mut().unwrap();
    let mut one_side = calls[1].clone();
    let settings = |call: &mut Value, settings: Value| {
        call["arguments"]["change"]["settings"] = settings;
    };
    settings(
        &mut calls[1],
        json!([
            { "key": "surface", "value": "surface-wood" },
            { "key": "cutContourPen", "value": 3 }
        ]),
    );
    settings(
        &mut one_side,
        json!([{ "key": "sideSurfaces.bottom", "value": "surface-plaster" }]),
    );
    calls.push(one_side);

    let outcome = scripted(task, &script);

    assert!(outcome.success, "{outcome:#?}");
}

#[test]
fn the_check_layers_holds_for_the_materials_from_the_named_face_to_the_other() {
    // Wand Anbau has its cladding outside, to the north.
    let outside_in = [
        "material-holzschalung",
        "material-mineralwolle",
        "material-kalksandstein",
        "material-kalkputz",
    ];
    let layers =
        |wall: &str, from: &str| json!({ "layersOf": wall, "from": from, "order": outside_in });
    assert!(holds_before(layers("wall-anbau-001", "north")));
    assert!(!holds_before(layers("wall-anbau-001", "south")));
    // A wall that runs along the direction has no face there.
    assert!(!holds_before(layers("wall-anbau-001", "west")));
    // A wall without Assembly has no layers.
    assert!(!holds_before(layers("wall-001", "south")));
}

#[test]
fn m23_has_five_to_seven_orders_of_documentation_and_format_without_names_of_tools() {
    let selected = select(tasks(), Some("M23"), None).unwrap().tasks;

    assert!((5..=7).contains(&selected.len()), "{}", selected.len());
    for category in [Category::Doku, Category::Format] {
        assert!(
            selected.iter().any(|task| task.category == category),
            "{category:?}"
        );
    }
    for task in &selected {
        assert!(matches!(task.category, Category::Doku | Category::Format));
        for tool in variant("harness").tools {
            assert!(!task.text.contains(tool), "{}: {tool}", task.id);
        }
    }
}

#[test]
fn the_variant_harness_offers_every_tool_of_formwerk() {
    let tools = variant("harness").tools;
    for name in [
        "overview",
        "read_component",
        "select_by_criteria",
        "read_project_file",
        "describe_type",
        "read_help",
        "recall",
        "propose_change",
        "propose_patch",
        "remember",
    ] {
        assert!(tools.contains(&name), "{name}");
    }
}

#[test]
fn the_check_of_a_cad_attribute_reads_the_entry_in_its_file() {
    let layer = |entry: &str, name: &str| json!({ "attributeFile": "cad/layers.json", "entry": entry, "values": { "name": name } });
    assert!(holds_before(layer("layer-001", "Wand")));
    assert!(!holds_before(layer("layer-001", "Dämmung")));
    assert!(!holds_before(layer("layer-999", "Wand")));
}

#[test]
fn the_budget_counts_the_higher_price_of_a_long_request() {
    let tasks = select(tasks(), None, Some("frage-dicke")).unwrap().tasks;
    let provider = ScriptedProvider::from_json(
        r#"[{ "text": "0,24 m", "tokens": { "input": 200000, "output": 1000 } }]"#,
    )
    .unwrap();
    let budget = Arc::new(Budget::new(2.0));

    let outcomes = run_tasks(
        &tasks,
        &Run {
            provider_id: "claude",
            provider: Arc::new(provider),
            key: None,
            model: Some("claude-haiku-5-5"),
            variant: variant("harness"),
            budget: Some(budget.clone()),
        },
        |_| {},
    );

    // Above 100 000 tokens Haiku 5.5 costs 0.50 / 2.50 USD for a million tokens.
    assert!(
        (budget.spent_usd() - 0.1025).abs() < 1e-9,
        "{}",
        budget.spent_usd()
    );
    assert!((outcomes[0].cost_usd - 0.1025).abs() < 1e-9);
}

#[test]
fn the_check_ranges_of_holds_where_every_component_hit_has_its_numbers_between_the_bounds() {
    // The Gartenmauer is 17.5 cm thick and 1.20 m high; the bounds belong to the range.
    let garden_wall = |ranges: Value| {
        json!({
            "rangesOf": [{ "field": "id", "operator": "is", "value": "wall-006" }],
            "ranges": ranges,
        })
    };
    assert!(holds_before(garden_wall(
        json!({ "thickness": [0.175, 0.2], "height": [1.0, 1.2] })
    )));
    assert!(!holds_before(garden_wall(
        json!({ "thickness": [0.175, 0.2], "height": [1.3, 2.0] })
    )));
    // A parameter without a number, and a key the parameter list of a wall lacks.
    assert!(!holds_before(garden_wall(
        json!({ "sideSurfaces.top": [0.0, 1.0] })
    )));
    assert!(!holds_before(garden_wall(
        json!({ "riserHeight": [0.0, 1.0] })
    )));
    // There must be a component.
    assert!(!holds_before(json!({
        "rangesOf": [{ "field": "type", "operator": "is", "value": "slab" }],
        "ranges": { "thickness": [0.0, 1.0] },
    })));
}

/// The order `treppe-eg-og` (#612) asks for more than a stair: without the second change of the
/// width, with a riser outside 15 to 19 cm or with a second stair it is not reached.
#[test]
fn the_order_with_the_stair_is_not_reached_with_other_values() {
    let tasks = tasks();
    let task = tasks
        .iter()
        .find(|task| task.id == "treppe-eg-og")
        .expect("the order of M6");
    let calls = |script: &mut Value| {
        script[0]["toolCalls"]
            .as_array_mut()
            .expect("the calls of the first round")
            .clone()
    };
    let with_calls = |change: &dyn Fn(&mut Vec<Value>)| {
        let mut script = task.solution.clone();
        let mut calls = calls(&mut script);
        change(&mut calls);
        script[0]["toolCalls"] = Value::Array(calls);
        script
    };
    let rise = |key: &str, value: f64| {
        json!({ "name": "propose_change", "arguments": { "change": {
            "type": "changeObjectParameters",
            "entityIds": ["stair-001"],
            "settings": [{ "key": key, "value": value }]
        } } })
    };

    let not_wider = with_calls(&|calls| {
        calls.truncate(1);
    });
    let steep = with_calls(&|calls| calls.push(rise("riserCountOverride", 13.0)));
    let flat = with_calls(&|calls| calls.push(rise("riserCountOverride", 20.0)));
    let twice = with_calls(&|calls| calls.push(calls[0].clone()));

    for script in [not_wider, steep, flat, twice] {
        let outcome = scripted(task, &script);
        assert!(!outcome.success, "{script}: {outcome:#?}");
    }
}
