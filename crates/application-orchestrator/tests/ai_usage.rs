//! Verbrauch und Kosten (#231) at Seam B (ADR 0001): the tokens each order took, as the
//! provider reports them, are summed by day and by month for each provider; the costs are
//! estimates by the price list, which the user may change and reset. Usage and prices lie in
//! the user-local folder, never in the project.

use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use ai_provider::ScriptedProvider;
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderEnd, AiRates, run_ai_order};
use serde_json::{Value, json};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, folder_contents, orchestrator_with};

/// 2026-10-24 12:00 UTC and 2026-11-01 08:00 UTC, in seconds since 1970.
const OCTOBER_24: u64 = 1_792_843_200;
const NOVEMBER_1: u64 = 1_793_520_000;

/// A project open in a new orchestrator with a scripted provider `claude` and a clock that
/// the test sets; the script answers each order with the tokens in it.
fn open(
    user_data: &UserDataFolder,
    script: &str,
) -> (Mutex<Orchestrator>, ProjectFixture, Arc<AtomicU64>) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    orchestrator.add_ai_provider(
        "claude",
        "Claude",
        Arc::new(ScriptedProvider::from_json(script).unwrap()),
    );
    let seconds = Arc::new(AtomicU64::new(OCTOBER_24));
    let clock = seconds.clone();
    orchestrator
        .set_ai_clock(move || UNIX_EPOCH + Duration::from_secs(clock.load(Ordering::SeqCst)));
    (Mutex::new(orchestrator), project, seconds)
}

/// The rates in, out, read from the cache and written to it.
fn rates(input: f64, output: f64, cache_read: f64, cache_write: f64) -> AiRates {
    AiRates {
        input,
        output,
        cache_read,
        cache_write,
    }
}

fn order(model: &str) -> AiOrder {
    AiOrder {
        max_rounds: None,
        text: "Wie dick ist die Wand?".to_string(),
        mode: AiMode::Ask,
        provider: None,
        model: Some(model.to_string()),
    }
}

fn run(orchestrator: &Mutex<Orchestrator>, model: &str) -> AiOrderEnd {
    run_ai_order(orchestrator, &order(model), &AiCancel::new())
}

const OPUS: &str = "claude-opus-5-5";
const SONNET: &str = "claude-sonnet-5-5";

/// Three answers: 1 000 000 in / 100 000 out, 500 000 in / 50 000 out, 1 000 000 in / 0 out.
const SCRIPT: &str = r#"[
    { "text": "Eins", "tokens": { "input": 1000000, "output": 100000 } },
    { "text": "Zwei", "tokens": { "input": 500000, "output": 50000 } },
    { "text": "Drei", "tokens": { "input": 1000000, "output": 0 } }
]"#;

#[test]
fn two_orders_sum_to_the_day_and_the_month_with_the_costs_by_the_price_list() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, SCRIPT);

    let first = run(&orchestrator, OPUS);
    run(&orchestrator, OPUS);

    // Opus: 4 USD / 20 USD per million tokens in / out.
    let usage = first.usage.expect("the order reports what it took");
    assert_eq!((usage.input, usage.output), (1_000_000, 100_000));
    assert!((usage.cost - 6.0).abs() < 1e-9);
    let usage = orchestrator.lock().unwrap().ai_usage();
    assert_eq!(usage.days.len(), 1);
    let day = &usage.days[0];
    assert_eq!(
        (
            day.period.as_str(),
            day.provider.as_str(),
            day.provider_name.as_str()
        ),
        ("2026-10-24", "claude", "Claude")
    );
    assert_eq!((day.input, day.output), (1_500_000, 150_000));
    assert!((day.cost - 9.0).abs() < 1e-9);
    assert_eq!(usage.months.len(), 1);
    assert_eq!(usage.months[0].period, "2026-10");
    assert_eq!(
        (usage.months[0].input, usage.months[0].output),
        (1_500_000, 150_000)
    );
}

#[test]
fn another_day_and_month_get_their_own_rows_latest_first() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, clock) = open(&user_data, SCRIPT);

    run(&orchestrator, OPUS);
    run(&orchestrator, OPUS);
    clock.store(NOVEMBER_1, Ordering::SeqCst);
    run(&orchestrator, SONNET);

    let usage = orchestrator.lock().unwrap().ai_usage();
    let periods = |rows: &[application_orchestrator::ai::AiUsageRow]| {
        rows.iter()
            .map(|row| row.period.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(periods(&usage.days), ["2026-11-01", "2026-10-24"]);
    assert_eq!(periods(&usage.months), ["2026-11", "2026-10"]);
    // Sonnet: 2 USD per million tokens in.
    assert!((usage.months[0].cost - 2.0).abs() < 1e-9);
    assert!((usage.months[1].cost - 9.0).abs() < 1e-9);
}

#[test]
fn a_changed_price_changes_the_costs_and_resetting_brings_the_shipped_list_back() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, SCRIPT);
    run(&orchestrator, OPUS);

    let list = orchestrator.lock().unwrap().ai_prices();
    assert_eq!(list.as_of, "2026-12-29");
    let opus = list.prices.iter().find(|p| p.model == OPUS).unwrap();
    assert_eq!(
        (opus.rates.input, opus.rates.output, opus.changed),
        (4.0, 20.0, false)
    );

    let list = orchestrator
        .lock()
        .unwrap()
        .set_ai_price(OPUS, rates(8.0, 20.0, 0.2, 5.0))
        .unwrap();
    let opus = list.prices.iter().find(|p| p.model == OPUS).unwrap();
    assert_eq!((opus.rates.input, opus.changed), (8.0, true));
    // 1 000 000 in at 8 USD and 100 000 out at 20 USD.
    let cost = orchestrator.lock().unwrap().ai_usage().days[0].cost;
    assert!((cost - 10.0).abs() < 1e-9);

    let list = orchestrator.lock().unwrap().reset_ai_prices().unwrap();
    let opus = list.prices.iter().find(|p| p.model == OPUS).unwrap();
    assert_eq!((opus.rates.input, opus.changed), (4.0, false));
    let cost = orchestrator.lock().unwrap().ai_usage().days[0].cost;
    assert!((cost - 6.0).abs() < 1e-9);
}

#[test]
fn a_price_must_be_a_number_of_at_least_zero() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, "[]");

    let mut orchestrator = orchestrator.lock().unwrap();

    assert!(
        orchestrator
            .set_ai_price(OPUS, rates(-1.0, 2.0, 0.2, 5.0))
            .is_err()
    );
    assert!(
        orchestrator
            .set_ai_price(OPUS, rates(f64::NAN, 2.0, 0.2, 5.0))
            .is_err()
    );
    assert!(
        orchestrator
            .set_ai_price("", rates(1.0, 2.0, 0.2, 5.0))
            .is_err()
    );
    assert!(
        orchestrator
            .set_ai_price(OPUS, rates(1.0, 2.0, -0.2, 5.0))
            .is_err()
    );
    assert!(
        orchestrator
            .set_ai_price(OPUS, rates(1.0, 2.0, 0.2, f64::NAN))
            .is_err()
    );
}

#[test]
fn the_usage_lies_in_the_user_folder_and_never_in_the_project() {
    let user_data = UserDataFolder::new();
    let (orchestrator, project, _clock) = open(&user_data, SCRIPT);
    let before = folder_contents(project.path());

    run(&orchestrator, OPUS);
    orchestrator
        .lock()
        .unwrap()
        .set_ai_price(OPUS, rates(5.0, 25.0, 0.25, 6.25))
        .unwrap();

    assert_eq!(folder_contents(project.path()), before);
    assert!(user_data.path().join("ai").join("usage.json").is_file());
    // As every version since #516 reads it.
    let prices = fs::read_to_string(user_data.path().join("ai/prices.json")).unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&prices).unwrap(),
        json!({ "models": { OPUS: {
            "input": 5.0, "output": 25.0, "cacheRead": 0.25, "cacheWrite": 6.25
        } } })
    );
}

#[test]
fn an_order_without_tokens_books_nothing() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, r#"[{ "text": "Ohne Zahlen" }]"#);

    let end = run(&orchestrator, OPUS);

    assert_eq!(end.usage, None);
    assert!(orchestrator.lock().unwrap().ai_usage().days.is_empty());
}

/// One order of two requests (a tool call, then the answer) with these tokens in each.
fn two_requests(first: u64, second: u64) -> String {
    format!(
        r#"[
            {{ "toolCalls": [{{ "name": "overview" }}], "tokens": {{ "input": {first}, "output": 0 }} }},
            {{ "text": "Fertig", "tokens": {{ "input": {second}, "output": 0 }} }}
        ]"#
    )
}

fn cost_of(model: &str, script: &str) -> (f64, f64) {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, script);
    let order = run(&orchestrator, model).usage.expect("usage").cost;
    let day = orchestrator.lock().unwrap().ai_usage().days[0].cost;
    (order, day)
}

fn close(costs: (f64, f64), expected: f64) {
    assert!(
        (costs.0 - expected).abs() < 1e-9 && (costs.1 - expected).abs() < 1e-9,
        "{costs:?} != {expected}"
    );
}

#[test]
fn a_long_request_costs_the_higher_price_and_the_sum_of_short_ones_does_not() {
    // Haiku: 0,10 USD per million tokens up to 100 000 in one request, 0,50 above.
    close(
        cost_of("claude-haiku-5-5", &two_requests(60_000, 60_000)),
        0.012,
    );
    close(
        cost_of("claude-haiku-5-5", &two_requests(200_000, 60_000)),
        0.106,
    );
    // gpt-6: 2 USD up to 272 000 (the cache counts), 4 USD above.
    close(cost_of("gpt-6.2-sol", &two_requests(300_000, 100_000)), 1.4);
}

#[test]
fn a_price_the_user_changed_counts_for_requests_of_every_length() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, &two_requests(200_000, 60_000));
    run(&orchestrator, "claude-haiku-5-5");

    orchestrator
        .lock()
        .unwrap()
        .set_ai_price("claude-haiku-5-5", rates(1.0, 0.50, 0.01, 0.125))
        .unwrap();

    let cost = orchestrator.lock().unwrap().ai_usage().days[0].cost;
    assert!((cost - 0.26).abs() < 1e-9, "{cost}");
}

#[test]
fn usage_booked_before_and_with_retired_models_stays_readable_with_its_costs() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _clock) = open(&user_data, "[]");
    let folder = user_data.path().join("ai");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(
        folder.join("usage.json"),
        r#"{ "days": { "2026-10-01": { "claude": {
            "gpt-5": { "input": 1000000, "output": 0 },
            "claude-opus-5-5": { "input": 1000000, "output": 0 }
        } } } }"#,
    )
    .unwrap();

    let usage = orchestrator.lock().unwrap().ai_usage();

    assert!(
        (usage.days[0].cost - 5.25).abs() < 1e-9,
        "{}",
        usage.days[0].cost
    );
}
