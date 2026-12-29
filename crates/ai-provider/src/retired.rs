//! The models a provider shut down: what every adapter says alike of a request for one.

use crate::{AiError, AiErrorKind};

/// A model its provider shut down. Which names mean it, e.g. those of its snapshots, is up to
/// the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetiredModel {
    /// The provider's ID of the model.
    pub id: &'static str,
    /// The day it was shut down, `DD.MM.YYYY` as the user reads it.
    pub since: &'static str,
    /// The ID of the model the provider recommends instead.
    pub replacement: &'static str,
}

impl RetiredModel {
    pub const fn new(id: &'static str, since: &'static str, replacement: &'static str) -> Self {
        Self {
            id,
            since,
            replacement,
        }
    }

    /// Why a request for the model cannot be answered, under the name `asked` it was asked for.
    pub fn failure(&self, asked: &str) -> AiError {
        AiError::new(
            AiErrorKind::UnknownModel,
            format!(
                "{asked} ist seit dem {} abgeschaltet. Wähle im Chat oder unter \
                 Einstellungen › Konten ein anderes, empfohlen ist {}.",
                self.since, self.replacement
            ),
        )
    }
}
