//! The price list of the models (#231): what a million tokens cost, in and out, so the usage
//! of the user turns into an estimate of the costs. Formwerk ships a list with the day it
//! was checked; the user may change a price in *Einstellungen › Konten* and take every
//! change back. Only what the user changed lies in `prices.json` of the user-local store,
//! never in the project, so a newer shipped list reaches every price the user left alone.
//!
//! A model without a price (a model typed in, a local server) costs nothing.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Orchestrator, OrchestratorError};

/// Name of the file with the prices the user changed in the store.
const PRICES_FILE: &str = "prices.json";

/// The day the shipped prices were last checked, `YYYY-MM-DD`.
const SHIPPED_AS_OF: &str = "2026-10-24";

/// The currency of every price.
const CURRENCY: &str = "USD";

/// The shipped prices: the model's ID, USD per million tokens in and out. List prices of
/// the models of the adapter `ai-claude`, and of the models of `ai-openai` (estimates: the
/// list prices OpenAI published for them in August 2025, not checked again on
/// [`SHIPPED_AS_OF`]).
const SHIPPED: &[(&str, f64, f64)] = &[
    ("claude-opus-5-5", 4.0, 20.0),
    ("claude-sonnet-5-5", 2.0, 10.0),
    ("claude-haiku-5-5", 0.10, 0.50),
    ("claude-fable-5-1", 10.0, 50.0),
    ("gpt-5", 1.25, 10.0),
    ("gpt-5-mini", 0.25, 2.0),
    ("gpt-5-nano", 0.05, 0.40),
];

/// What a million tokens of a model cost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Price {
    /// For a million tokens of the request.
    pub(super) input: f64,
    /// For a million tokens of the answer.
    pub(super) output: f64,
}

/// What the user changed.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct PriceFile {
    /// The price by the ID of the model.
    models: BTreeMap<String, Price>,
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
    /// Whether the user changed this price from the shipped one.
    pub changed: bool,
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
    SHIPPED
        .iter()
        .find(|(id, _, _)| *id == model)
        .map(|&(_, input, output)| Price { input, output })
}

impl Orchestrator {
    /// The price list: the shipped prices and the ones the user changed.
    pub fn ai_prices(&self) -> AiPriceList {
        let file: PriceFile = self.ai_store().read(PRICES_FILE);
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut order: Vec<String> = SHIPPED.iter().map(|(id, _, _)| id.to_string()).collect();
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
                let user = file.models.get(&model).copied();
                let price = user.or_else(|| shipped(&model)).unwrap_or_default();
                AiPrice {
                    name: names.get(&model).cloned().unwrap_or_else(|| model.clone()),
                    changed: user.is_some_and(|user| Some(user) != shipped(&model)),
                    input: price.input,
                    output: price.output,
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

    /// Sets the price of `model` (USD for a million tokens in and out) in the store of the
    /// user and returns the list. An error for a price that is no number of at least 0, or
    /// if the store cannot be written.
    pub fn set_ai_price(
        &mut self,
        model: &str,
        input: f64,
        output: f64,
    ) -> Result<AiPriceList, OrchestratorError> {
        let model = model.trim();
        let valid = |price: f64| price.is_finite() && price >= 0.0;
        if model.is_empty() || !valid(input) || !valid(output) {
            return Err(OrchestratorError::Ai {
                message: "Ein Preis ist eine Zahl ab 0, für ein Modell.".to_string(),
            });
        }
        let store = self.ai_store();
        let mut file: PriceFile = store.read(PRICES_FILE);
        file.models
            .insert(model.to_string(), Price { input, output });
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
            .copied()
            .or_else(|| shipped(model))
            .unwrap_or_default()
    }
}

/// The estimate of the costs of `input` and `output` tokens at `price`, in USD.
pub(super) fn cost(price: Price, input: u64, output: u64) -> f64 {
    (input as f64 * price.input + output as f64 * price.output) / 1_000_000.0
}
