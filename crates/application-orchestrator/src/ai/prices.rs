//! The price list of the models (#231): what a million tokens cost, in, out, read from the
//! provider's cache and written to it (#516), so the usage of the user turns into an estimate
//! of the costs. Formwerk ships a list with the day it
//! was checked; the user may change a price in *Einstellungen › Konten* and take every
//! change back. Only what the user changed lies in `prices.json` of the user-local store,
//! never in the project, so a newer shipped list reaches every price the user left alone.
//!
//! Some models cost more for a long request ([`LONG`]); the tier is that of each single request,
//! never of the sum of an order. A price the user changed counts for every length.
//!
//! A model without a price (a model typed in, a local server) costs nothing.

use std::collections::BTreeMap;

use ai_provider::TokenUsage;
use serde::{Deserialize, Serialize};

use crate::{Orchestrator, OrchestratorError};

/// Name of the file with the prices the user changed in the store.
const PRICES_FILE: &str = "prices.json";

/// The day the shipped prices were last checked, `YYYY-MM-DD`.
const SHIPPED_AS_OF: &str = "2026-12-29";

/// The currency of every price.
const CURRENCY: &str = "USD";

/// The shipped prices: the model's ID, USD per million tokens in, out, read from the cache and
/// written to it. List prices of the models of the adapters `ai-claude` (cache write with the
/// lifetime of 5 minutes) and `ai-openai` (30 minutes), the current ones first, then those no
/// longer listed, so the usage booked with them keeps its costs. Long requests cost more
/// ([`LONG`]). Sources, checked on [`SHIPPED_AS_OF`]:
/// <https://platform.claude.com/docs/en/about-claude/pricing> and
/// <https://developers.openai.com/api/docs/pricing>.
const SHIPPED: &[(&str, f64, f64, f64, f64)] = &[
    ("claude-opus-5-6", 4.0, 20.0, 0.20, 5.0),
    ("claude-sonnet-5-6", 2.0, 10.0, 0.10, 2.50),
    ("claude-haiku-5-5", 0.10, 0.50, 0.01, 0.125),
    ("claude-fable-5-2", 8.0, 40.0, 0.20, 10.0),
    ("gpt-6.2-sol", 2.0, 10.0, 0.10, 2.50),
    ("gpt-6.1-terra", 1.0, 5.0, 0.05, 1.25),
    ("gpt-6-luna", 0.10, 0.50, 0.01, 0.125),
    ("gpt-6.3-astra", 8.0, 40.0, 0.40, 10.0),
    ("claude-opus-5-5", 4.0, 20.0, 0.20, 5.0),
    ("claude-sonnet-5-5", 2.0, 10.0, 0.10, 2.50),
    ("claude-fable-5-1", 10.0, 50.0, 0.25, 12.50),
    ("gpt-5", 1.25, 10.0, 0.125, 1.25),
    ("gpt-5-mini", 0.25, 2.0, 0.025, 0.25),
    ("gpt-5-nano", 0.05, 0.40, 0.005, 0.05),
];

/// The higher price of a long request: a request whose input, the cached tokens included, has
/// more than the tokens named here costs these prices as a whole.
const LONG: &[(&str, u64, LongPrice)] = &[
    (
        "claude-haiku-5-5",
        100_000,
        LongPrice::new(0.50, 2.50, 0.05, 0.625),
    ),
    ("gpt-6.2-sol", 272_000, LongPrice::new(4.0, 15.0, 0.20, 5.0)),
    (
        "gpt-6.1-terra",
        272_000,
        LongPrice::new(2.0, 7.50, 0.10, 2.50),
    ),
    (
        "gpt-6-luna",
        272_000,
        LongPrice::new(0.20, 0.75, 0.02, 0.25),
    ),
    (
        "gpt-6.3-astra",
        272_000,
        LongPrice::new(16.0, 60.0, 0.80, 20.0),
    ),
];

/// The four prices of a long request.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct LongPrice {
    input: f64,
    output: f64,
    cache_read: f64,
    cache_write: f64,
}

impl LongPrice {
    const fn new(input: f64, output: f64, cache_read: f64, cache_write: f64) -> Self {
        Self {
            input,
            output,
            cache_read,
            cache_write,
        }
    }
}

/// What a million tokens of a model cost.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Price {
    /// For a million tokens of the request.
    input: f64,
    /// For a million tokens of the answer.
    output: f64,
    /// For a million tokens of the request read from the cache.
    cache_read: f64,
    /// For a million tokens of the request written to the cache.
    cache_write: f64,
    /// The price of a long request, if it differs.
    long: Option<LongPrice>,
}

/// A price the user set, as the file keeps it; a price saved before #516 names none for the
/// cache.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct UserPrice {
    input: f64,
    output: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_read: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_write: Option<f64>,
}

impl UserPrice {
    /// The price of `model`: a price of the cache the user never set keeps the share of the
    /// price in that it has in the shipped list, else it is the price in. A price that differs
    /// from the shipped one counts for requests of every length; the shipped one keeps its
    /// higher price of a long request.
    fn price(self, model: &str) -> Price {
        let shipped = shipped(model).filter(|shipped| shipped.input > 0.0);
        let share = |cache: fn(Price) -> f64| {
            shipped.map_or(self.input, |shipped| {
                self.input * cache(shipped) / shipped.input
            })
        };
        let price = Price {
            input: self.input,
            output: self.output,
            cache_read: self.cache_read.unwrap_or_else(|| share(|p| p.cache_read)),
            cache_write: self.cache_write.unwrap_or_else(|| share(|p| p.cache_write)),
            long: None,
        };
        match self::shipped(model) {
            Some(shipped)
                if price
                    == (Price {
                        long: None,
                        ..shipped
                    }) =>
            {
                shipped
            }
            _ => price,
        }
    }
}

/// What the user changed.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct PriceFile {
    /// The price by the ID of the model.
    models: BTreeMap<String, UserPrice>,
}

/// A model of the price list.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPrice {
    /// The provider's ID of the model.
    pub model: String,
    /// The name for the user; the ID if no adapter lists the model.
    pub name: String,
    /// USD for a million tokens of the request.
    pub input: f64,
    /// USD for a million tokens of the answer.
    pub output: f64,
    /// USD for a million tokens of the request read from the provider's cache (#516).
    pub cache_read: f64,
    /// USD for a million tokens of the request written to the provider's cache.
    pub cache_write: f64,
    /// Whether the user changed this price from the shipped one.
    pub changed: bool,
    /// The price of a long request; the list shows the one of a short request.
    #[serde(skip)]
    long: Option<LongPrice>,
}

/// The price list as *Konten* shows it.
#[derive(Debug, Clone, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiPriceList {
    /// The day the shipped prices were last checked, `YYYY-MM-DD`.
    pub as_of: String,
    /// The currency of the prices.
    pub currency: String,
    /// The models with a shipped price, then the ones the adapters list, then the ones the
    /// user priced.
    pub prices: Vec<AiPrice>,
}

fn shipped(model: &str) -> Option<Price> {
    SHIPPED.iter().find(|(id, ..)| *id == model).map(
        |&(_, input, output, cache_read, cache_write)| Price {
            input,
            output,
            cache_read,
            cache_write,
            long: long(model).map(|(_, long)| long),
        },
    )
}

/// The tokens of the input above which a request of `model` is long, and its price then.
fn long(model: &str) -> Option<(u64, LongPrice)> {
    LONG.iter()
        .find(|(id, ..)| *id == model)
        .map(|&(_, above, price)| (above, price))
}

/// Whether the request with `tokens` to `model` is a long one.
pub(super) fn is_long(model: &str, tokens: TokenUsage) -> bool {
    long(model).is_some_and(|(above, _)| tokens.input > above)
}

impl Orchestrator {
    /// The price list: the shipped prices and the ones the user changed.
    pub fn ai_prices(&self) -> AiPriceList {
        let file: PriceFile = self.ai_store().read(PRICES_FILE);
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut order: Vec<String> = SHIPPED.iter().map(|(id, ..)| id.to_string()).collect();
        for provider in self.ai_providers() {
            for model in provider.models {
                names.entry(model.id.clone()).or_insert(model.name);
                if !order.contains(&model.id) {
                    order.push(model.id);
                }
            }
        }
        for id in file.models.keys() {
            if !order.contains(id) {
                order.push(id.clone());
            }
        }
        let prices = order
            .into_iter()
            .map(|model| {
                let user = file.models.get(&model).map(|user| user.price(&model));
                let price = user.or_else(|| shipped(&model)).unwrap_or_default();
                AiPrice {
                    name: names.get(&model).cloned().unwrap_or_else(|| model.clone()),
                    changed: user.is_some_and(|user| Some(user) != shipped(&model)),
                    input: price.input,
                    output: price.output,
                    cache_read: price.cache_read,
                    cache_write: price.cache_write,
                    long: price.long,
                    model,
                }
            })
            .collect();
        AiPriceList {
            as_of: SHIPPED_AS_OF.to_string(),
            currency: CURRENCY.to_string(),
            prices,
        }
    }

    /// Sets the price of `model` (USD for a million tokens in, out, read from the cache and
    /// written to it) in the store of the user and returns the list. An error for a price that is no number of at least 0, or
    /// if the store cannot be written.
    pub fn set_ai_price(
        &mut self,
        model: &str,
        input: f64,
        output: f64,
        cache_read: f64,
        cache_write: f64,
    ) -> Result<AiPriceList, OrchestratorError> {
        let model = model.trim();
        let valid = |price: f64| price.is_finite() && price >= 0.0;
        let prices = [input, output, cache_read, cache_write];
        if model.is_empty() || !prices.into_iter().all(valid) {
            return Err(OrchestratorError::Ai {
                message: "Ein Preis ist eine Zahl ab 0, für ein Modell.".to_string(),
            });
        }
        let store = self.ai_store();
        let mut file: PriceFile = store.read(PRICES_FILE);
        file.models.insert(
            model.to_string(),
            UserPrice {
                input,
                output,
                cache_read: Some(cache_read),
                cache_write: Some(cache_write),
            },
        );
        store.write(PRICES_FILE, &file)?;
        Ok(self.ai_prices())
    }

    /// Takes every change of the user back, so the shipped prices count again.
    pub fn reset_ai_prices(&mut self) -> Result<AiPriceList, OrchestratorError> {
        self.ai_store().write(PRICES_FILE, &PriceFile::default())?;
        Ok(self.ai_prices())
    }

    /// The price of `model` now: the user's, else the shipped one, else nothing (0).
    pub(super) fn ai_price(&self, model: &str) -> Price {
        let file: PriceFile = self.ai_store().read(PRICES_FILE);
        file.models
            .get(model)
            .map(|user| user.price(model))
            .or_else(|| shipped(model))
            .unwrap_or_default()
    }
}

/// The estimate of the costs of one request with `tokens` to `model` at `price`, in USD.
pub(super) fn cost(price: Price, model: &str, tokens: TokenUsage) -> f64 {
    let long = if is_long(model, tokens) {
        tokens
    } else {
        TokenUsage::default()
    };
    cost_of_sum(price, tokens, long)
}

/// The estimate of the costs of many requests with `tokens` in all, of which `long` were
/// those of long ones, at `price`, in USD.
pub(super) fn cost_of_sum(price: Price, tokens: TokenUsage, long: TokenUsage) -> f64 {
    let short = TokenUsage {
        input: tokens.input.saturating_sub(long.input),
        output: tokens.output.saturating_sub(long.output),
        cache_read: tokens.cache_read.saturating_sub(long.cache_read),
        cache_write: tokens.cache_write.saturating_sub(long.cache_write),
    };
    let base = LongPrice::new(
        price.input,
        price.output,
        price.cache_read,
        price.cache_write,
    );
    at(base, short) + at(price.long.unwrap_or(base), long)
}

/// `tokens` at `price`. The tokens of the cache are a part of the input and cost their own
/// price instead of the price in.
fn at(price: LongPrice, tokens: TokenUsage) -> f64 {
    let uncached = tokens
        .input
        .saturating_sub(tokens.cache_read + tokens.cache_write);
    (uncached as f64 * price.input
        + tokens.cache_read as f64 * price.cache_read
        + tokens.cache_write as f64 * price.cache_write
        + tokens.output as f64 * price.output)
        / 1_000_000.0
}

impl AiPrice {
    /// What one request with `tokens` costs at this price, in USD, as the usage counts it.
    pub fn cost(&self, tokens: TokenUsage) -> f64 {
        let price = Price {
            input: self.input,
            output: self.output,
            cache_read: self.cache_read,
            cache_write: self.cache_write,
            long: self.long,
        };
        cost(price, &self.model, tokens)
    }
}
