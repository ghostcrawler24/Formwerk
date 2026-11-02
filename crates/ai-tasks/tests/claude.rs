//! Der Lauf der Testaufträge gegen Claude (#280, spec #279, *Testaufträge und Lauf*): the
//! orders of `fixtures/ai-tasks/` played to the real model, in the variant that
//! `FORMWERK_AI_VARIANT` names, with the API key in `FORMWERK_AI_TASKS_KEY`, at most for the
//! budget in `FORMWERK_AI_TASKS_BUDGET_USD` (5 USD without it). Which orders run, the
//! selection, `FORMWERK_AI_TASKS_MILESTONE` (the new ones of a milestone) or
//! `FORMWERK_AI_TASKS_IDS` (exactly these); without one the run ends before it sends. Not in
//! the CI: it needs network and costs tokens. The orders, the variants and the run are those of
//! `application-orchestrator/tests/ai_tasks.rs`, whose tests without network check them; see
//! `Documentation/software-architektur/ki-inventar.md`.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::Value;

#[path = "../../application-orchestrator/tests/support/mod.rs"]
mod support;

#[path = "../../application-orchestrator/tests/support/ai_tasks.rs"]
mod ai_tasks;
use ai_tasks::{
    Archive, Budget, IDS_VARIABLE, MILESTONE_VARIABLE, Outcome, Run, TEST_PROJECT_FOLDER,
    TaskStatus, VARIANTS, Variant, run_tasks_in, select, tasks, user_data_folder,
};

/// The model of the run against Claude, the same before and after M3.8 (spec #279).
const MODEL: &str = "claude-sonnet-5-5";

/// What a run may cost at most without [`BUDGET_VARIABLE`], in USD.
const BUDGET_USD: f64 = 5.0;

/// The environment variable with what a run may cost at most, in USD.
const BUDGET_VARIABLE: &str = "FORMWERK_AI_TASKS_BUDGET_USD";

/// The environment variable with the API key of Anthropic for the run against Claude.
const KEY_VARIABLE: &str = "FORMWERK_AI_TASKS_KEY";

/// The environment variable that names the [`Variant`] of the run; without it `heute`.
const VARIANT_VARIABLE: &str = "FORMWERK_AI_VARIANT";

/// The run of the orders against Claude (spec #279, *Testaufträge und Lauf*): not in the CI,
/// it needs network and an API key and costs tokens. It measures and asserts no success; the
/// results go as JSON to `target/ai-tasks/<variant>.json`, and their summary is entered in
/// `Documentation/software-architektur/ki-inventar.md` by hand. Each order is also a
/// conversation in the archive of the app (#296), in the user data folder of the app or the
/// one `FORMWERK_AI_TASKS_USER_DATA` names, and the project the orders start from lies in
/// `ai/tests/project/` of it, to open in the app; the comments of the AI on the orders (#300)
/// are in `ai/tests/kommentare/<ID of the run>.md`; the result file names all three.
#[test]
#[ignore = "Lauf gegen Claude: braucht Netz und FORMWERK_AI_TASKS_KEY, kostet Tokens"]
fn tasks_run_against_claude() {
    // The selection comes first: without a valid one the run ends before anything is sent.
    let selected = select(
        tasks(),
        std::env::var(MILESTONE_VARIABLE).ok().as_deref(),
        std::env::var(IDS_VARIABLE).ok().as_deref(),
    )
    .unwrap_or_else(|message| panic!("{message}"));
    let key = std::env::var(KEY_VARIABLE)
        .ok()
        .filter(|key| !key.trim().is_empty())
        .unwrap_or_else(|| {
            panic!(
                "Der Lauf der Testaufträge braucht einen API-Key von Anthropic in der \
                 Umgebungsvariable {KEY_VARIABLE}; ohne ihn wird nichts gesendet."
            )
        });
    // Without a folder for the archive the run ends here, before it sends.
    let archive = Archive {
        user_data: user_data_folder(|name| std::env::var(name).ok())
            .unwrap_or_else(|message| panic!("{message}")),
        run: run_id(),
        selection: selected.selection.clone(),
    };
    let variant = variant_from_environment();
    let budget = Arc::new(Budget::new(budget_from_environment()));
    let claude = ai_claude::ClaudeProvider::new().expect("the HTTP client starts");
    let run = Run {
        provider_id: "claude",
        provider: Arc::new(claude),
        key: Some(&key),
        model: Some(MODEL),
        variant,
        budget: Some(budget.clone()),
    };
    let outcomes: Vec<Outcome> = run_tasks_in(&selected.tasks, &run, Some(&archive), |outcome| {
        println!(
            "{}: {} ({} Werkzeugaufrufe, {} + {} Tokens, {} Reparaturversuche, {:.4} USD; \
             bisher {:.4} von {:.2} USD)",
            outcome.id,
            match (outcome.success, outcome.status) {
                (true, _) => "erreicht",
                (false, TaskStatus::Skipped) => "nicht gelaufen",
                (false, _) => "verfehlt",
            },
            outcome.tool_calls.len(),
            outcome.tokens.input,
            outcome.tokens.output,
            outcome.repair_attempts,
            outcome.cost_usd,
            budget.spent_usd(),
            budget.limit_usd
        );
    });
    let path = results_folder().join(format!("{}.json", variant.name));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let results = serde_json::json!({
        "variant": variant.name,
        "model": MODEL,
        "selection": selected.selection,
        "run": archive.run,
        "userDataFolder": archive.user_data,
        "testProject": archive.user_data.join(TEST_PROJECT_FOLDER),
        "comments": archive.comments_path(),
        "finishedUnixSeconds": unix_seconds(),
        "summary": summary(&outcomes, &budget),
        "tasks": outcomes,
    });
    fs::write(&path, serde_json::to_string_pretty(&results).unwrap()).unwrap();
    println!(
        "Kosten: {:.4} USD von höchstens {:.2} USD",
        budget.spent_usd(),
        budget.limit_usd
    );
    println!("Ergebnis: {}", path.display());
    println!(
        "Testprojekt zum Öffnen in der App: {}",
        archive.user_data.join(TEST_PROJECT_FOLDER).display()
    );
}

/// The budget `FORMWERK_AI_TASKS_BUDGET_USD` names, [`BUDGET_USD`] without it; anything but a
/// number above 0 is an error.
fn budget_from_environment() -> f64 {
    let Ok(text) = std::env::var(BUDGET_VARIABLE) else {
        return BUDGET_USD;
    };
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|usd| usd.is_finite() && *usd > 0.0)
        .unwrap_or_else(|| {
            panic!("{BUDGET_VARIABLE}={text} ist kein Betrag in USD über 0, z. B. 5 oder 2.5")
        })
}

/// The variant `FORMWERK_AI_VARIANT` names, `heute` without it; any other name is an error
/// that lists the variants.
fn variant_from_environment() -> &'static Variant {
    let name = std::env::var(VARIANT_VARIABLE).unwrap_or_else(|_| "heute".to_string());
    VARIANTS
        .iter()
        .find(|variant| variant.name == name)
        .unwrap_or_else(|| {
            let names: Vec<&str> = VARIANTS.iter().map(|variant| variant.name).collect();
            panic!(
                "{VARIANT_VARIABLE}={name} ist keine Variante des Laufs; bekannt: {}",
                names.join(", ")
            )
        })
}

/// The ID of the run: `lauf-` and the seconds since 1970 at its start.
fn run_id() -> String {
    format!("lauf-{}", unix_seconds())
}

/// The seconds since 1970, now.
fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// `target/ai-tasks/` of the build this test program belongs to: the program lies in
/// `target/<profile>/deps/`.
fn results_folder() -> PathBuf {
    let program = std::env::current_exe().unwrap();
    let target = program
        .ancestors()
        .nth(3)
        .expect("the test program lies in target/<profile>/deps");
    target.join("ai-tasks")
}

/// The sums over the results of all tasks, with the budget of the run.
fn summary(outcomes: &[Outcome], budget: &Budget) -> Value {
    serde_json::json!({
        "tasks": outcomes.len(),
        "skipped": outcomes
            .iter()
            .filter(|outcome| outcome.status == TaskStatus::Skipped)
            .count(),
        "successes": outcomes.iter().filter(|outcome| outcome.success).count(),
        "toolCalls": outcomes.iter().map(|outcome| outcome.tool_calls.len()).sum::<usize>(),
        "tokens": {
            "input": outcomes.iter().map(|outcome| outcome.tokens.input).sum::<u64>(),
            "output": outcomes.iter().map(|outcome| outcome.tokens.output).sum::<u64>(),
        },
        "budgetUsd": budget.limit_usd,
        "costUsd": outcomes.iter().map(|outcome| outcome.cost_usd).sum::<f64>(),
        "repairAttempts": outcomes.iter().map(|outcome| outcome.repair_attempts).sum::<u32>(),
    })
}
