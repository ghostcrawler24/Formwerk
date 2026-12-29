//! The provider's cache (#516) at Seam B (ADR 0001): the stable part of the system text goes
//! to the provider as a part of its own, the same for every order in the same mode, and the
//! tokens read from and written to the cache cost their own price.

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use ai_provider::{AiRequest, ScriptedProvider};
use application_orchestrator::Orchestrator;
use application_orchestrator::ai::{AiCancel, AiMode, AiOrder, AiOrderEnd, AiRates, run_ai_order};

mod support;
use support::{FakeEngine, ProjectFixture, UserDataFolder, orchestrator_with};

/// 2026-10-24 12:00 UTC, in seconds since 1970.
const OCTOBER_24: u64 = 1_792_843_200;

const OPUS: &str = "claude-opus-5-5";

/// A project open in a new orchestrator with the scripted provider `claude`.
fn open(
    user_data: &UserDataFolder,
    script: &str,
) -> (Mutex<Orchestrator>, ProjectFixture, Arc<ScriptedProvider>) {
    let project = support::fixture_project("valid-wall-hosted-opening");
    let mut orchestrator = orchestrator_with(FakeEngine::new(), user_data);
    orchestrator.open_project(project.path()).unwrap();
    let provider = Arc::new(ScriptedProvider::from_json(script).unwrap());
    orchestrator.add_ai_provider("claude", "Claude", provider.clone());
    orchestrator.set_ai_clock(|| UNIX_EPOCH + Duration::from_secs(OCTOBER_24));
    (Mutex::new(orchestrator), project, provider)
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

fn run(orchestrator: &Mutex<Orchestrator>, text: &str, mode: AiMode) -> AiOrderEnd {
    let order = AiOrder {
        max_rounds: None,
        text: text.to_string(),
        mode,
        provider: None,
        model: Some(OPUS.to_string()),
    };
    run_ai_order(orchestrator, &order, &AiCancel::new())
}

/// Two rounds: the first writes 60 000 tokens to the cache, the second reads them.
const SCRIPT: &str = r#"[
    { "toolCalls": [{ "name": "read_component", "arguments": { "id": "wall-001" } }],
      "tokens": { "input": 100000, "output": 1000, "cacheWrite": 60000 } },
    { "text": "0,24 m.",
      "tokens": { "input": 110000, "output": 2000, "cacheRead": 60000 } }
]"#;

#[test]
fn an_order_with_cached_tokens_costs_them_at_their_own_prices() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _provider) = open(&user_data, SCRIPT);

    let usage = run(&orchestrator, "Wie dick ist die Wand?", AiMode::Ask)
        .usage
        .expect("the order reports what it took");

    // The cached tokens are a part of the input, counted once.
    assert_eq!((usage.input, usage.output), (210_000, 3_000));
    assert_eq!(
        (usage.cache_read, usage.cache_write),
        (Some(60_000), Some(60_000))
    );
    // Opus per million: in 4, out 20, cache read 0.20, cache write 5 USD.
    // 90 000 × 4 + 60 000 × 0.2 + 60 000 × 5 + 3 000 × 20 = 732 000.
    assert!((usage.cost - 0.732).abs() < 1e-9, "{}", usage.cost);
    let total = orchestrator.lock().unwrap().ai_usage();
    for row in [&total.days[0], &total.months[0]] {
        assert_eq!((row.input, row.output), (210_000, 3_000));
        assert_eq!(
            (row.cache_read, row.cache_write),
            (Some(60_000), Some(60_000))
        );
        assert!((row.cost - 0.732).abs() < 1e-9, "{}", row.cost);
    }
}

#[test]
fn the_price_list_has_the_prices_of_the_cache_and_the_user_changes_them() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _provider) = open(&user_data, SCRIPT);
    let prices = |model: &str| {
        let list = orchestrator.lock().unwrap().ai_prices();
        let price = list.prices.into_iter().find(|p| p.model == model).unwrap();
        (
            price.rates.cache_read,
            price.rates.cache_write,
            price.changed,
        )
    };
    assert_eq!(prices(OPUS), (0.2, 5.0, false));
    assert_eq!(prices("claude-haiku-5-5"), (0.01, 0.125, false));
    // OpenAI charges nothing more to write the cache of these models.
    assert_eq!(prices("gpt-5"), (0.125, 1.25, false));

    orchestrator
        .lock()
        .unwrap()
        .set_ai_price(OPUS, rates(4.0, 20.0, 0.4, 5.0))
        .unwrap();

    assert_eq!(prices(OPUS), (0.4, 5.0, true));
    let usage = run(&orchestrator, "Wie dick ist die Wand?", AiMode::Ask).usage;
    // 60 000 tokens read at 0.40 instead of 0.20 USD.
    assert!((usage.unwrap().cost - 0.744).abs() < 1e-9);
}

#[test]
fn usage_and_prices_saved_before_the_cache_stay_readable() {
    let user_data = UserDataFolder::new();
    let (orchestrator, _project, _provider) = open(&user_data, "[]");
    let store = user_data.path().join("ai");
    fs::create_dir_all(&store).unwrap();
    fs::write(
        store.join("usage.json"),
        r#"{ "days": { "2026-10-01": { "claude": {
            "claude-opus-5-5": { "input": 1000000, "output": 0 },
            "mein-modell": { "input": 1000000, "output": 0 } } } } }"#,
    )
    .unwrap();
    fs::write(
        store.join("prices.json"),
        r#"{ "models": { "claude-opus-5-5": { "input": 8.0, "output": 20.0 },
                          "mein-modell": { "input": 2.0, "output": 4.0 } } }"#,
    )
    .unwrap();

    let usage = orchestrator.lock().unwrap().ai_usage();
    let row = &usage.days[0];
    assert_eq!(
        (row.input, row.cache_read, row.cache_write),
        (2_000_000, None, None)
    );
    assert!((row.cost - 10.0).abs() < 1e-9, "{}", row.cost);
    // A price of the cache the user never set keeps its share of the price in; without a
    // shipped price the cache costs as much as the rest.
    let list = orchestrator.lock().unwrap().ai_prices();
    let prices = |model: &str| {
        let price = list.prices.iter().find(|p| p.model == model).unwrap();
        (price.rates.cache_read, price.rates.cache_write)
    };
    assert_eq!(prices(OPUS), (0.4, 10.0));
    assert_eq!(prices("mein-modell"), (2.0, 2.0));
}

/// The stable part of the system text of `request`.
fn stable(request: &AiRequest) -> &str {
    request.system_parts().0
}

#[test]
fn the_stable_part_and_the_tools_are_the_same_for_every_request_in_the_same_mode() {
    const ANSWERS: &str = r#"[
        { "toolCalls": [{ "name": "read_component", "arguments": { "id": "wall-001" } }] },
        { "text": "Eins" },
        { "text": "Zwei" }
    ]"#;
    let mut requests = Vec::new();
    // The second run is a new start of the app on the same project.
    for _ in 0..2 {
        let user_data = UserDataFolder::new();
        let (orchestrator, _project, provider) = open(&user_data, ANSWERS);
        run(&orchestrator, "Wie dick ist die Wand?", AiMode::Approval);
        run(&orchestrator, "Was ist #wall-001?", AiMode::Approval);
        requests.extend(provider.requests());
    }

    assert_eq!(requests.len(), 6);
    let first = &requests[0];
    assert!(stable(first).starts_with("Du bist der KI-Assistent von Formwerk"));
    assert!(!stable(first).contains("Übersicht des Modells"));
    assert!(
        first
            .system_parts()
            .1
            .contains("Übersicht des Modells (JSON):")
    );
    for request in &requests {
        assert_eq!(stable(request), stable(first));
        assert_eq!(request.tools, first.tools);
    }
}
