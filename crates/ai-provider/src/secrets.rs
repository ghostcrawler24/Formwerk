//! The API keys of the providers and where they are kept (#218).

use std::collections::HashMap;
use std::fmt;
use std::sync::{Mutex, MutexGuard, PoisonError};

/// The API key of an account with a provider. It goes to the provider and nowhere else: not
/// to the UI and into no file of Formwerk; `Debug` does not show it.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(key: impl Into<String>) -> Self {
        Self(key.into())
    }

    /// The key itself, for the request to the provider.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("ApiKey(…)")
    }
}

/// Where the API keys are kept, one per provider by its ID (e.g. `claude`): in the app the
/// keychain of the operating system, in tests a [`MemorySecretStore`].
pub trait SecretStore: Send + Sync {
    /// The key of the provider `provider`; `None` if none is set.
    fn read(&self, provider: &str) -> Result<Option<ApiKey>, SecretStoreError>;

    /// Sets `key` as the key of the provider `provider`, in place of the one before.
    fn write(&self, provider: &str, key: &ApiKey) -> Result<(), SecretStoreError>;

    /// Removes the key of the provider `provider`; without one, nothing happens.
    fn delete(&self, provider: &str) -> Result<(), SecretStoreError>;
}

/// The keychain could not be read or written; `message` says why, as the keychain said it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecretStoreError {
    pub message: String,
}

impl SecretStoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for SecretStoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for SecretStoreError {}

/// A [`SecretStore`] in memory, for tests: it starts empty and forgets everything when
/// dropped.
#[derive(Debug, Default)]
pub struct MemorySecretStore {
    keys: Mutex<HashMap<String, ApiKey>>,
}

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn keys(&self) -> MutexGuard<'_, HashMap<String, ApiKey>> {
        self.keys.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SecretStore for MemorySecretStore {
    fn read(&self, provider: &str) -> Result<Option<ApiKey>, SecretStoreError> {
        Ok(self.keys().get(provider).cloned())
    }

    fn write(&self, provider: &str, key: &ApiKey) -> Result<(), SecretStoreError> {
        self.keys().insert(provider.to_string(), key.clone());
        Ok(())
    }

    fn delete(&self, provider: &str) -> Result<(), SecretStoreError> {
        self.keys().remove(provider);
        Ok(())
    }
}
