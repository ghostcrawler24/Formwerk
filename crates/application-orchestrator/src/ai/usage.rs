//! Usage and costs (#231): the tokens each order took, as the provider reported them, summed
//! by day for each provider and model in `usage.json` of the user-local store, never in the
//! project. The tokens read from and written to the provider's cache (#516) are parts of the
//! input, kept beside it. The costs are estimates: the tokens at the prices of the price list
//! ([`super::prices`]) when they are asked for, so a changed price changes them for the whole
//! history.
//!
//! **A day is a day in UTC.** The standard library knows no local time zone, and a calendar
//! dependency for a table of estimates is not worth it; in Germany the day changes at 01:00
//! or 02:00.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::SystemTime;

use ai_provider::TokenUsage;
use serde::{Deserialize, Serialize};

use super::prices::{cost, cost_of_sum, is_long};
use crate::Orchestrator;
use crate::calendar::utc_date;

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
    cache_read: u64,
    cache_write: u64,
}

/// The tokens of one model on one day, and of them those of long requests (#566), which may
/// cost more. A file written before names none.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(default)]
struct Booked {
    #[serde(flatten)]
    all: Tokens,
    long: Tokens,
}

impl Tokens {
    fn add(&mut self, tokens: TokenUsage) {
        self.input += tokens.input;
        self.output += tokens.output;
        self.cache_read += tokens.cache_read;
        self.cache_write += tokens.cache_write;
    }
}

impl From<Tokens> for TokenUsage {
    fn from(tokens: Tokens) -> Self {
        Self {
            input: tokens.input,
            output: tokens.output,
            cache_read: tokens.cache_read,
            cache_write: tokens.cache_write,
        }
    }
}

/// The file: day (`YYYY-MM-DD`) → provider ID → model → tokens.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct UsageFile {
    days: BTreeMap<String, BTreeMap<String, BTreeMap<String, Booked>>>,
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
    /// Of `input`: read from the provider's cache; left out without any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub cache_read: Option<u32>,
    /// Of `input`: written to the provider's cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub cache_write: Option<u32>,
    /// Estimated costs in USD at the price list of now.
    pub cost: f64,
}

/// The usage by day and by month, the latest period first, then by provider.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiUsage {
    /// A row per day (`YYYY-MM-DD`, UTC) and provider.
    pub days: Vec<AiUsageRow>,
    /// A row per month (`YYYY-MM`) and provider.
    pub months: Vec<AiUsageRow>,
}

/// What an order took, shown under the chat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiOrderUsage {
    /// Tokens of all requests of the order.
    pub input: u32,
    /// Tokens of all answers of the order.
    pub output: u32,
    /// Of `input`: read from the provider's cache (#516).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub cache_read: Option<u32>,
    /// Of `input`: written to the provider's cache.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[specta(optional)]
    pub cache_write: Option<u32>,
    /// Estimated costs in USD; 0 for a model without a price.
    pub cost: f64,
}

/// `tokens` of the cache as they go out: left out if there are none.
fn cached(tokens: u64) -> Option<u32> {
    (tokens > 0).then(|| saturate(tokens))
}

fn saturate(tokens: u64) -> u32 {
    u32::try_from(tokens).unwrap_or(u32::MAX)
}

/// Tokens and costs of a period for one provider while they are summed.
#[derive(Default)]
struct Sum {
    tokens: TokenUsage,
    cost: f64,
}

/// The sums by period and provider ID.
type Sums = BTreeMap<(String, String), Sum>;

impl Orchestrator {
    /// Lets the orchestrator ask `clock` for „now“ when it books an order to a day and dates
    /// a Provenance Log (#227); without, it is the system time.
    pub fn set_ai_clock(&mut self, clock: impl Fn() -> SystemTime + Send + Sync + 'static) {
        self.ai.clock = Some(Arc::new(clock));
    }

    /// „Now“ for the AI: by the clock set with [`Self::set_ai_clock`], else the system time.
    pub(super) fn ai_now(&self) -> SystemTime {
        self.ai
            .clock
            .as_ref()
            .map_or_else(SystemTime::now, |clock| clock())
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
                    let long = TokenUsage::from(tokens.long);
                    let tokens = TokenUsage::from(tokens.all);
                    let costs = cost_of_sum(self.ai_price(model), tokens, long);
                    for (sums, period) in [(&mut days, day), (&mut months, &month)] {
                        let sum = sums.entry((period.clone(), provider.clone())).or_default();
                        sum.tokens += tokens;
                        sum.cost += costs;
                    }
                }
            }
        }
        let rows = |sums: Sums| {
            let mut rows: Vec<AiUsageRow> = sums
                .into_iter()
                .map(|((period, provider), sum)| AiUsageRow {
                    provider_name: names.get(&provider).cloned().unwrap_or(provider.clone()),
                    period,
                    provider,
                    input: saturate(sum.tokens.input),
                    output: saturate(sum.tokens.output),
                    cache_read: cached(sum.tokens.cache_read),
                    cache_write: cached(sum.tokens.cache_write),
                    cost: sum.cost,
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

    /// Books the tokens of the `requests` of an order on the provider `provider` with the model `model` (the
    /// one the order named, else the standard model of the provider) to today, and returns
    /// what the order took. Nothing for an order that took no tokens. A usage file that
    /// cannot be written loses the booking, not the order.
    pub(super) fn record_ai_usage(
        &self,
        provider: &str,
        model: Option<&str>,
        requests: &[TokenUsage],
    ) -> Option<AiOrderUsage> {
        let mut tokens = TokenUsage::default();
        for request in requests {
            tokens += *request;
        }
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
        let now = self.ai_now();
        let store = self.ai_store();
        let mut file: UsageFile = store.read(USAGE_FILE);
        let sum = file
            .days
            .entry(utc_date(now))
            .or_default()
            .entry(provider.to_string())
            .or_default()
            .entry(model.clone())
            .or_default();
        for &request in requests {
            sum.all.add(request);
            if is_long(&model, request) {
                sum.long.add(request);
            }
        }
        let _ = store.write(USAGE_FILE, &file);
        Some(AiOrderUsage {
            input: saturate(tokens.input),
            output: saturate(tokens.output),
            cache_read: cached(tokens.cache_read),
            cache_write: cached(tokens.cache_write),
            cost: {
                let price = self.ai_price(&model);
                requests.iter().map(|&one| cost(price, &model, one)).sum()
            },
        })
    }
}
