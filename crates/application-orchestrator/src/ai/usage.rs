//! Usage and costs (#231): the tokens each order took, as the provider reported them, summed
//! by day for each provider and model in `usage.json` of the user-local store, never in the
//! project. The costs are estimates: the tokens at the prices of the price list
//! ([`super::prices`]) when they are asked for, so a changed price changes them for the whole
//! history.
//!
//! **A day is a day in UTC.** The standard library knows no local time zone, and a calendar
//! dependency for a table of estimates is not worth it; in Germany the day changes at 01:00
//! or 02:00.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ai_provider::TokenUsage;
use serde::{Deserialize, Serialize};

use super::prices::cost;
use crate::Orchestrator;

/// Name of the file with the usage in the store.
const USAGE_FILE: &str = "usage.json";

/// What the orchestrator takes as „now“ for the day of an order; tests set their own.
pub(super) type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// The tokens of one model on one day.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
struct Tokens {
    input: u64,
    output: u64,
}

/// The file: day (`YYYY-MM-DD`) → provider ID → model → tokens.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct UsageFile {
    days: BTreeMap<String, BTreeMap<String, BTreeMap<String, Tokens>>>,
}

/// Tokens and costs of a period for one provider, as *Konten* shows them.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiUsageRow {
    /// The day `YYYY-MM-DD` or the month `YYYY-MM`.
    pub period: String,
    /// The ID of the provider.
    pub provider: String,
    /// Its name for the user; the ID if the provider is gone.
    pub provider_name: String,
    /// Tokens of the requests.
    pub input: u32,
    /// Tokens of the answers.
    pub output: u32,
    /// Estimated costs in USD at the price list of now.
    pub cost: f64,
}

/// The usage by day and by month, the latest period first, then by provider.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiUsage {
    pub days: Vec<AiUsageRow>,
    pub months: Vec<AiUsageRow>,
}

/// What an order took, shown under the chat.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOrderUsage {
    /// Tokens of all requests of the order.
    pub input: u32,
    /// Tokens of all answers of the order.
    pub output: u32,
    /// Estimated costs in USD; 0 for a model without a price.
    pub cost: f64,
}

fn saturate(tokens: u64) -> u32 {
    u32::try_from(tokens).unwrap_or(u32::MAX)
}

type Sums = BTreeMap<(String, String), (u64, u64, f64)>;

impl Orchestrator {
    /// Lets the orchestrator ask `clock` for „now“ when it books an order to a day; without,
    /// it is the system time.
    pub fn set_ai_clock(&mut self, clock: impl Fn() -> SystemTime + Send + Sync + 'static) {
        self.ai.clock = Some(Arc::new(clock));
    }

    /// The usage of every order so far, by day and by month.
    pub fn ai_usage(&self) -> AiUsage {
        let file: UsageFile = self.ai_store().read(USAGE_FILE);
        let names: BTreeMap<String, String> = self
            .ai
            .providers()
            .iter()
            .map(|known| (known.id.clone(), known.name.clone()))
            .collect();
        let mut days = Sums::new();
        let mut months = Sums::new();
        for (day, providers) in &file.days {
            let month = day.get(..7).unwrap_or(day).to_string();
            for (provider, models) in providers {
                for (model, tokens) in models {
                    let costs = cost(self.ai_price(model), tokens.input, tokens.output);
                    for (sums, period) in [(&mut days, day), (&mut months, &month)] {
                        let sum = sums.entry((period.clone(), provider.clone())).or_default();
                        sum.0 += tokens.input;
                        sum.1 += tokens.output;
                        sum.2 += costs;
                    }
                }
            }
        }
        let rows = |sums: Sums| {
            let mut rows: Vec<AiUsageRow> = sums
                .into_iter()
                .map(|((period, provider), (input, output, cost))| AiUsageRow {
                    provider_name: names.get(&provider).cloned().unwrap_or(provider.clone()),
                    period,
                    provider,
                    input: saturate(input),
                    output: saturate(output),
                    cost,
                })
                .collect();
            rows.sort_by(|a, b| b.period.cmp(&a.period).then(a.provider.cmp(&b.provider)));
            rows
        };
        AiUsage {
            days: rows(days),
            months: rows(months),
        }
    }

    /// Books `tokens` of an order on the provider `provider` with the model `model` (the
    /// one the order named, else the standard model of the provider) to today, and returns
    /// what the order took. Nothing for an order that took no tokens. A usage file that
    /// cannot be written loses the booking, not the order.
    pub(super) fn record_ai_usage(
        &self,
        provider: &str,
        model: Option<&str>,
        tokens: TokenUsage,
    ) -> Option<AiOrderUsage> {
        if tokens.input == 0 && tokens.output == 0 {
            return None;
        }
        let model = match model {
            Some(model) => model.to_string(),
            None => self
                .ai_providers()
                .into_iter()
                .find(|info| info.id == provider)
                .map(|info| info.default_model)
                .unwrap_or_default(),
        };
        let now = self
            .ai
            .clock
            .as_ref()
            .map_or_else(SystemTime::now, |clock| clock());
        let store = self.ai_store();
        let mut file: UsageFile = store.read(USAGE_FILE);
        let sum = file
            .days
            .entry(day(now))
            .or_default()
            .entry(provider.to_string())
            .or_default()
            .entry(model.clone())
            .or_default();
        sum.input += tokens.input;
        sum.output += tokens.output;
        let _ = store.write(USAGE_FILE, &file);
        Some(AiOrderUsage {
            input: saturate(tokens.input),
            output: saturate(tokens.output),
            cost: cost(self.ai_price(&model), tokens.input, tokens.output),
        })
    }
}

/// `time` as the day `YYYY-MM-DD` in UTC.
fn day(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs());
    let (year, month, day) = civil_from_days((seconds / 86_400) as i64);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Date in the proleptic Gregorian calendar of the day `days` after 1970-01-01, after
/// Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted_month + 2) / 5 + 1) as u32;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    } as u32;
    (year_of_era + era * 400 + i64::from(month <= 2), month, day)
}
