use std::collections::{HashMap, HashSet};
use std::sync::Mutex;

use crate::LicenseError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interaction {
    Silent,
    User,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeleteOutcome {
    Removed,
    Absent,
    NeedsInteraction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Existence {
    Present,
    Absent,
    NeedsInteraction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultError {
    NeedsInteraction,
    Denied,
    Unavailable(String),
    Mismatch,
}

impl From<VaultError> for LicenseError {
    fn from(err: VaultError) -> Self {
        match err {
            VaultError::NeedsInteraction => Self::NeedsInteraction,
            VaultError::Denied => Self::Denied,
            VaultError::Unavailable(message) => Self::Keychain(message),
            VaultError::Mismatch => Self::Keychain("the key was not saved".into()),
        }
    }
}

pub struct Secret(String);

impl Secret {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        wipe(&mut std::mem::take(&mut self.0).into_bytes());
    }
}

/// Volatile, so the compiler cannot drop the writes just before the memory is freed.
pub(crate) fn wipe(bytes: &mut [u8]) {
    for byte in bytes {
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

/// `exists` and `delete` never prompt.
pub trait CredentialStore: Send + Sync {
    fn get(
        &self,
        service: &str,
        account: &str,
        interaction: Interaction,
    ) -> Result<Option<Secret>, VaultError>;

    fn exists(&self, service: &str, account: &str) -> Result<Existence, VaultError>;

    fn set(
        &self,
        service: &str,
        account: &str,
        secret: &Secret,
        interaction: Interaction,
    ) -> Result<(), VaultError>;

    fn delete(&self, service: &str, account: &str) -> Result<DeleteOutcome, VaultError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Open,
    Locked,
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StoreOp {
    Get {
        service: String,
        account: String,
        interaction: Interaction,
    },
    Exists {
        service: String,
        account: String,
    },
    Set {
        service: String,
        account: String,
    },
    Delete {
        service: String,
        account: String,
    },
}

struct Item {
    value: String,
    access: Access,
}

#[derive(Default)]
pub struct MemoryStore {
    items: Mutex<HashMap<(String, String), Item>>,
    blocked_deletes: Mutex<HashSet<(String, String)>>,
    ops: Mutex<Vec<StoreOp>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert(&self, service: &str, account: &str, value: &str, access: Access) {
        self.items.lock().expect("memory store").insert(
            (service.to_string(), account.to_string()),
            Item {
                value: value.to_string(),
                access,
            },
        );
    }

    pub fn lock_delete(&self, service: &str, account: &str) {
        self.blocked_deletes
            .lock()
            .expect("memory store")
            .insert((service.to_string(), account.to_string()));
    }

    pub fn value(&self, service: &str, account: &str) -> Option<String> {
        self.items
            .lock()
            .expect("memory store")
            .get(&(service.to_string(), account.to_string()))
            .map(|item| item.value.clone())
    }

    pub fn ops(&self) -> Vec<StoreOp> {
        self.ops.lock().expect("memory store").clone()
    }

    pub fn clear_ops(&self) {
        self.ops.lock().expect("memory store").clear();
    }

    pub fn set_count(&self) -> usize {
        self.ops()
            .iter()
            .filter(|op| matches!(op, StoreOp::Set { .. }))
            .count()
    }

    pub fn delete_count(&self) -> usize {
        self.ops()
            .iter()
            .filter(|op| matches!(op, StoreOp::Delete { .. }))
            .count()
    }

    pub fn user_gets(&self) -> usize {
        self.ops()
            .iter()
            .filter(|op| {
                matches!(
                    op,
                    StoreOp::Get {
                        interaction: Interaction::User,
                        ..
                    }
                )
            })
            .count()
    }

    pub fn secret_gets(&self, service: &str) -> usize {
        self.ops()
            .iter()
            .filter(|op| match op {
                StoreOp::Get { service: got, .. } => got == service,
                _ => false,
            })
            .count()
    }

    fn key(service: &str, account: &str) -> (String, String) {
        (service.to_string(), account.to_string())
    }

    fn push(&self, op: StoreOp) {
        self.ops.lock().expect("memory store").push(op);
    }
}

impl CredentialStore for MemoryStore {
    fn get(
        &self,
        service: &str,
        account: &str,
        interaction: Interaction,
    ) -> Result<Option<Secret>, VaultError> {
        self.push(StoreOp::Get {
            service: service.to_string(),
            account: account.to_string(),
            interaction,
        });
        let items = self.items.lock().expect("memory store");
        let Some(item) = items.get(&Self::key(service, account)) else {
            return Ok(None);
        };
        if item.access == Access::Denied {
            return Err(VaultError::Denied);
        }
        if item.access == Access::Locked && interaction == Interaction::Silent {
            return Err(VaultError::NeedsInteraction);
        }
        Ok(Some(Secret::new(item.value.clone())))
    }

    fn exists(&self, service: &str, account: &str) -> Result<Existence, VaultError> {
        self.push(StoreOp::Exists {
            service: service.to_string(),
            account: account.to_string(),
        });
        let items = self.items.lock().expect("memory store");
        let Some(item) = items.get(&Self::key(service, account)) else {
            return Ok(Existence::Absent);
        };
        if item.access == Access::Denied {
            return Err(VaultError::Denied);
        }
        if item.access == Access::Locked {
            return Ok(Existence::NeedsInteraction);
        }
        Ok(Existence::Present)
    }

    fn set(
        &self,
        service: &str,
        account: &str,
        secret: &Secret,
        interaction: Interaction,
    ) -> Result<(), VaultError> {
        self.push(StoreOp::Set {
            service: service.to_string(),
            account: account.to_string(),
        });
        let mut items = self.items.lock().expect("memory store");
        let key = Self::key(service, account);
        if interaction == Interaction::Silent
            && items
                .get(&key)
                .is_some_and(|item| item.access == Access::Locked)
        {
            return Err(VaultError::NeedsInteraction);
        }
        items.insert(
            key,
            Item {
                value: secret.expose().to_string(),
                access: Access::Open,
            },
        );
        Ok(())
    }

    fn delete(&self, service: &str, account: &str) -> Result<DeleteOutcome, VaultError> {
        self.push(StoreOp::Delete {
            service: service.to_string(),
            account: account.to_string(),
        });
        let key = Self::key(service, account);
        if self
            .blocked_deletes
            .lock()
            .expect("memory store")
            .contains(&key)
        {
            return Ok(DeleteOutcome::NeedsInteraction);
        }
        let mut items = self.items.lock().expect("memory store");
        if items.remove(&key).is_some() {
            Ok(DeleteOutcome::Removed)
        } else {
            Ok(DeleteOutcome::Absent)
        }
    }
}

pub fn run_with_interaction<T, E>(
    interaction: Interaction,
    get: impl Fn() -> Result<bool, E>,
    set: impl Fn(bool) -> Result<(), E>,
    body: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let previous = get()?;
    if interaction == Interaction::Silent {
        set(false)?;
    }
    let _restore = InteractionRestore {
        previous,
        set: &set,
    };
    body()
}

struct InteractionRestore<'a, E, S: Fn(bool) -> Result<(), E>> {
    previous: bool,
    set: &'a S,
}

impl<E, S: Fn(bool) -> Result<(), E>> Drop for InteractionRestore<'_, E, S> {
    fn drop(&mut self) {
        let _ = (self.set)(self.previous);
    }
}

pub fn windows_credential_target(account: &str, service: &str) -> String {
    format!("{account}.{service}")
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn password_blob(text: &str) -> Vec<u8> {
    let mut blob = Vec::with_capacity(text.encode_utf16().count() * 2);
    for unit in text.encode_utf16() {
        blob.extend_from_slice(&unit.to_le_bytes());
    }
    blob
}

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub(crate) fn password_from_blob(blob: &[u8]) -> Result<String, VaultError> {
    let (pairs, rest) = blob.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(VaultError::Unavailable(
            "The credential is not a password.".into(),
        ));
    }
    let units = pairs
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .collect::<Vec<_>>();
    String::from_utf16(&units)
        .map_err(|_| VaultError::Unavailable("The credential is not a password.".into()))
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn only_silent_work_turns_prompts_off_and_the_flag_is_restored() {
        for (interaction, before, during) in [
            (Interaction::Silent, false, false),
            (Interaction::Silent, true, false),
            (Interaction::User, true, true),
        ] {
            let flag = Cell::new(before);
            let set = |value: bool| {
                flag.set(value);
                Ok::<(), ()>(())
            };
            run_with_interaction(
                interaction,
                || Ok(flag.get()),
                set,
                || {
                    assert_eq!(flag.get(), during);
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(flag.get(), before);
        }
    }

    #[test]
    fn windows_target_matches_keyring_account_dot_service() {
        assert_eq!(
            windows_credential_target("license", "app.spiral.wallpaper"),
            "license.app.spiral.wallpaper"
        );
        assert_eq!(
            windows_credential_target("provider:anthropic", "app.spiral"),
            "provider:anthropic.app.spiral"
        );
    }

    #[test]
    fn password_blob_is_utf16_le_without_a_trailing_nul() {
        assert_eq!(password_blob("Ab"), b"A\0b\0");
        assert_eq!(
            password_from_blob(&password_blob("LIC1.key")).unwrap(),
            "LIC1.key"
        );
    }

    #[test]
    fn macos_store_does_not_skip_authenticated_items_or_force_interaction_on() {
        let src = include_str!("macos.rs");
        assert!(!src.contains("skip_authenticated_items"), "{src}");
        assert!(!src.contains("disable_user_interaction"), "{src}");
        assert!(src.contains("SecKeychainGetUserInteractionAllowed"));
        assert!(src.contains("SecKeychainSetUserInteractionAllowed"));
        let probe = src
            .split("fn probe_attributes")
            .nth(1)
            .expect("probe_attributes");
        let body = probe.split("fn delete_match").next().expect("probe body");
        assert!(body.contains("load_attributes(true)"), "{body}");
        assert!(body.contains("load_data(false)"), "{body}");
        assert!(!body.contains("find_generic_password"), "{body}");
        assert!(!body.contains("load_data(true)"), "{body}");
    }

    #[test]
    fn windows_exists_does_not_ask_for_the_secret() {
        let src = include_str!("windows.rs");
        let exists = src.split("fn exists(").nth(1).expect("exists");
        let body = exists.split("fn set(").next().expect("exists body");
        assert!(body.contains(", false)"), "{body}");
        assert!(!body.contains(", true)"), "{body}");
    }
}
