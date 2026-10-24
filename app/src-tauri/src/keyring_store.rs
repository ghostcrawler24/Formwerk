//! The [`SecretStore`] of the app (#218): the API keys of the AI providers in the keychain
//! of the operating system (Windows: Anmeldeinformationsverwaltung, macOS: Schlüsselbund),
//! never in a file of Formwerk. Without logic worth testing; the tests of the orchestrator
//! use the store in memory (ADR 0001, Seam B), none touches the real keychain.

use ai_provider::{ApiKey, SecretStore, SecretStoreError};

/// The service under which the keys lie in the keychain, one entry per provider by its ID.
const SERVICE: &str = "de.formwerk.desktop.ai";

/// The keychain of the operating system as a [`SecretStore`].
pub struct KeyringStore;

impl KeyringStore {
    fn entry(provider: &str) -> Result<keyring::Entry, SecretStoreError> {
        keyring::Entry::new(SERVICE, provider).map_err(error)
    }
}

impl SecretStore for KeyringStore {
    fn read(&self, provider: &str) -> Result<Option<ApiKey>, SecretStoreError> {
        match Self::entry(provider)?.get_password() {
            Ok(key) => Ok(Some(ApiKey::new(key))),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(other) => Err(error(other)),
        }
    }

    fn write(&self, provider: &str, key: &ApiKey) -> Result<(), SecretStoreError> {
        Self::entry(provider)?
            .set_password(key.expose())
            .map_err(error)
    }

    fn delete(&self, provider: &str) -> Result<(), SecretStoreError> {
        match Self::entry(provider)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(other) => Err(error(other)),
        }
    }
}

fn error(error: keyring::Error) -> SecretStoreError {
    SecretStoreError::new(error.to_string())
}
