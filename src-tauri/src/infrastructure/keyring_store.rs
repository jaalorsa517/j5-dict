use crate::application::ports::{AppError, SecretStorePort};

const KEYRING_SERVICE: &str = "com.j5.dict";
const KEYRING_USER: &str = "omlx_lan_api_key";

/// Almacena la API Key de oMLX exclusivamente en la bóveda cifrada nativa del SO:
/// - Windows: Windows Credential Manager (DPAPI)
/// - macOS: macOS Keychain
/// - Linux: Secret Service
pub struct OsKeyringSecretAdapter;

impl OsKeyringSecretAdapter {
    pub fn new() -> Self {
        Self
    }

    fn entry() -> Result<keyring::Entry, AppError> {
        keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER)
            .map_err(|e| AppError::SecretStore(format!("No se pudo abrir bóveda del SO: {e}")))
    }
}

impl Default for OsKeyringSecretAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretStorePort for OsKeyringSecretAdapter {
    fn get_api_key(&self) -> Result<Option<String>, AppError> {
        let entry = Self::entry()?;
        match entry.get_password() {
            Ok(secret) if secret.trim().is_empty() => Ok(None),
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(AppError::SecretStore(format!(
                "Error leyendo credencial del SO: {err}"
            ))),
        }
    }

    fn set_api_key(&self, api_key: &str) -> Result<(), AppError> {
        let entry = Self::entry()?;
        entry
            .set_password(api_key.trim())
            .map_err(|e| AppError::SecretStore(format!("Error guardando credencial en el SO: {e}")))
    }

    fn delete_api_key(&self) -> Result<(), AppError> {
        let entry = Self::entry()?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(AppError::SecretStore(format!(
                "Error eliminando credencial del SO: {err}"
            ))),
        }
    }
}
