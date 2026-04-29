use std::collections::HashMap;
use std::sync::Mutex;
use thiserror::Error;

use crate::config::KEYRING_SERVICE;

#[derive(Debug, Error)]
pub enum TokenStoreError {
    #[error("no token stored for {email}")]
    NotFound { email: String },
    #[error("backend error: {0}")]
    Backend(String),
}

pub trait TokenStore: Send + Sync {
    fn put_refresh_token(&self, email: &str, token: &str) -> Result<(), TokenStoreError>;
    fn get_refresh_token(&self, email: &str) -> Result<String, TokenStoreError>;
    fn delete_refresh_token(&self, email: &str) -> Result<(), TokenStoreError>;
}

/// In-memory store for tests. Not exposed in production.
pub struct MemoryTokenStore {
    inner: Mutex<HashMap<String, String>>,
}

impl Default for MemoryTokenStore {
    fn default() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }
}

impl TokenStore for MemoryTokenStore {
    fn put_refresh_token(&self, email: &str, token: &str) -> Result<(), TokenStoreError> {
        self.inner
            .lock()
            .unwrap()
            .insert(email.to_string(), token.to_string());
        Ok(())
    }

    fn get_refresh_token(&self, email: &str) -> Result<String, TokenStoreError> {
        self.inner
            .lock()
            .unwrap()
            .get(email)
            .cloned()
            .ok_or_else(|| TokenStoreError::NotFound {
                email: email.to_string(),
            })
    }

    fn delete_refresh_token(&self, email: &str) -> Result<(), TokenStoreError> {
        self.inner.lock().unwrap().remove(email);
        Ok(())
    }
}

/// Keyring-backed store. Production default.
pub struct KeyringTokenStore;

impl TokenStore for KeyringTokenStore {
    fn put_refresh_token(&self, email: &str, token: &str) -> Result<(), TokenStoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_user(email))
            .map_err(|e| TokenStoreError::Backend(e.to_string()))?;
        entry
            .set_password(token)
            .map_err(|e| TokenStoreError::Backend(e.to_string()))
    }

    fn get_refresh_token(&self, email: &str) -> Result<String, TokenStoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_user(email))
            .map_err(|e| TokenStoreError::Backend(e.to_string()))?;
        match entry.get_password() {
            Ok(s) => Ok(s),
            Err(keyring::Error::NoEntry) => Err(TokenStoreError::NotFound {
                email: email.to_string(),
            }),
            Err(e) => Err(TokenStoreError::Backend(e.to_string())),
        }
    }

    fn delete_refresh_token(&self, email: &str) -> Result<(), TokenStoreError> {
        let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_user(email))
            .map_err(|e| TokenStoreError::Backend(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) => Ok(()),
            Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(TokenStoreError::Backend(e.to_string())),
        }
    }
}

fn keyring_user(email: &str) -> String {
    format!("{email}:refresh-token")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_store_round_trip() {
        let s = MemoryTokenStore::default();
        s.put_refresh_token("a@b.com", "tok").unwrap();
        assert_eq!(s.get_refresh_token("a@b.com").unwrap(), "tok");
        s.delete_refresh_token("a@b.com").unwrap();
        assert!(matches!(
            s.get_refresh_token("a@b.com").unwrap_err(),
            TokenStoreError::NotFound { .. }
        ));
    }

    #[test]
    fn memory_store_overwrite() {
        let s = MemoryTokenStore::default();
        s.put_refresh_token("a@b.com", "tok1").unwrap();
        s.put_refresh_token("a@b.com", "tok2").unwrap();
        assert_eq!(s.get_refresh_token("a@b.com").unwrap(), "tok2");
    }
}
