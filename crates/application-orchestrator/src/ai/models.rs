//! Model choice (#220): the providers with the models their adapters ship, and the standard
//! model per provider that the user sets in *Einstellungen › Konten*. The choice for the
//! chat in hand (provider, model, AI Interaction Mode) is the UI's and goes with each
//! order ([`super::AiOrder`]); only the standard models last, in `settings.json` of the
//! user-local store, never in the project.

use std::collections::BTreeMap;

use ai_provider::{ModelInfo, ModelList};
use serde::{Deserialize, Serialize};

use super::servers::AiServer;
use super::state::KnownProvider;
use crate::{Orchestrator, OrchestratorError};

/// Name of the file with the settings in the store.
const SETTINGS_FILE: &str = "settings.json";

/// What the user set for the AI and what is no secret.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct AiSettings {
    /// The standard model by the ID of the provider, set by the user.
    default_models: BTreeMap<String, String>,
}

/// A provider as the chat head and *Konten* show it: its models and its standard model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiProviderInfo {
    /// The ID of the provider, e.g. `claude`.
    pub id: String,
    /// Its name for the user, e.g. „Claude“.
    pub name: String,
    /// The models its adapter ships, the adapter's standard model first; none for a
    /// provider without a choice. Another model name can be typed in.
    pub models: Vec<AiModel>,
    /// The day the list of models was last checked, `YYYY-MM-DD`; empty without a list.
    pub models_as_of: String,
    /// The model a new chat starts with: the one the user set in *Konten*, else the first of
    /// the list; empty if there is neither (an order then names no model, and the provider
    /// takes its own).
    pub default_model: String,
}

/// A model of a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct AiModel {
    /// The provider's ID of the model; what an order names.
    pub id: String,
    /// The name for the user.
    pub name: String,
    /// Whether the model reads pictures.
    pub images: bool,
    /// Whether the model reads PDFs.
    pub pdfs: bool,
}

impl From<ModelInfo> for AiModel {
    fn from(model: ModelInfo) -> Self {
        Self {
            id: model.id,
            name: model.name,
            images: model.images,
            pdfs: model.pdfs,
        }
    }
}

impl Orchestrator {
    /// Every provider, in the order they were added, with its models and its standard model.
    pub fn ai_providers(&self) -> Vec<AiProviderInfo> {
        let settings: AiSettings = self.ai_store().read(SETTINGS_FILE);
        self.ai
            .providers()
            .iter()
            .map(|known| provider_info(known, &settings, self.local_server_of(known)))
            .collect()
    }

    /// Sets `model` (without spaces around it, any name) as the standard model of the
    /// provider `provider` in the store of the user, and returns the provider; `None` or an
    /// empty name takes the choice back, so the standard model of the adapter counts again.
    /// An error for an unknown provider or if the store cannot be written.
    pub fn set_default_model(
        &mut self,
        provider: &str,
        model: Option<&str>,
    ) -> Result<AiProviderInfo, OrchestratorError> {
        let known = self
            .ai
            .provider(Some(provider))
            .ok_or_else(|| OrchestratorError::Ai {
                message: format!("Den KI-Anbieter „{provider}“ gibt es nicht."),
            })?;
        let store = self.ai_store();
        let mut settings: AiSettings = store.read(SETTINGS_FILE);
        match model.map(str::trim).filter(|model| !model.is_empty()) {
            Some(model) => {
                settings
                    .default_models
                    .insert(provider.to_string(), model.to_string());
            }
            None => {
                settings.default_models.remove(provider);
            }
        }
        store.write(SETTINGS_FILE, &settings)?;
        let server = self.local_server_of(&known);
        Ok(provider_info(&known, &settings, server))
    }

    /// The model an order to the provider `provider` goes to when it names none: the
    /// standard model of [`Self::ai_providers`]; `None` if there is none, so the provider
    /// takes its own.
    pub(super) fn ai_default_model(&self, provider: &str) -> Option<String> {
        self.ai_providers()
            .into_iter()
            .find(|info| info.id == provider)
            .map(|info| info.default_model)
            .filter(|model| !model.is_empty())
    }
}

fn provider_info(
    known: &KnownProvider,
    settings: &AiSettings,
    server: Option<AiServer>,
) -> AiProviderInfo {
    let ModelList { as_of, models } = known.provider.models();
    // The model of a local server is the one the user typed for it (#219).
    let default_model = server
        .and_then(|server| server.model().map(str::to_string))
        .or_else(|| settings.default_models.get(&known.id).cloned())
        .or_else(|| models.first().map(|model| model.id.clone()))
        .unwrap_or_default();
    AiProviderInfo {
        id: known.id.clone(),
        name: known.name.clone(),
        models: models.into_iter().map(AiModel::from).collect(),
        models_as_of: as_of,
        default_model,
    }
}
