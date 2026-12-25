use serde::{Deserialize, Serialize};

use crate::vault::{CredentialStore, DeleteOutcome, Existence, Interaction, Secret, VaultError};
use crate::{
    accept_key, device_id, launch_step, now_secs, status_age, status_binds, status_document,
    validate_online, Launch, LicenseError, GRACE_SECS,
};

pub const SERVICE: &str = "app.spiral";
pub const LICENSE_ACCOUNT: &str = "license";
pub const STATUS_ACCOUNT: &str = "license-status";
pub const CLEANUP_ACCOUNT: &str = "wallpaper-cleanup";
pub const CLEARED_ACCOUNT: &str = "license-cleared";
const CLEARED_MARK: &str = "cleared";
const CLEANUP_PENDING: &str = "pending";
const LEGACY_PROVIDER_SERVICE: &str = "app.spiral.resume";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LegacyApp {
    Wallpaper,
    Resume,
    Clean,
    Slim,
}

impl LegacyApp {
    pub fn service(self) -> &'static str {
        match self {
            Self::Wallpaper => "app.spiral.wallpaper",
            Self::Resume => "app.spiral.resume",
            Self::Clean => "app.spiral.clean",
            Self::Slim => "app.spiral.slim",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Probe {
    Ready,
    Adopted(LegacyApp),
    NeedsConsent(LegacyApp),
    Nothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderId {
    Anthropic,
    OpenAI,
    Compatible,
}

impl ProviderId {
    fn legacy_account(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAI => "openai",
            Self::Compatible => "compatible",
        }
    }

    pub fn account(self) -> &'static str {
        match self {
            Self::Anthropic => "provider:anthropic",
            Self::OpenAI => "provider:openai",
            Self::Compatible => "provider:compatible",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderProbe {
    Ready,
    Adopted,
    NeedsPaste,
    Absent,
}

pub struct Ensured {
    pub grace: bool,
    pub key: String,
}

impl std::fmt::Debug for Ensured {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ensured")
            .field("grace", &self.grace)
            .field("key_len", &self.key.len())
            .finish()
    }
}

enum FoundKey {
    Value(Secret),
    Locked,
    Absent,
}

pub fn migrate(store: &impl CredentialStore) -> Result<Probe, LicenseError> {
    match store.exists(SERVICE, LICENSE_ACCOUNT)? {
        Existence::Present | Existence::NeedsInteraction => {
            finish_wallpaper_cleanup(store)?;
            return Ok(Probe::Ready);
        }
        Existence::Absent => {}
    }
    if cleared_mark(store)? {
        return probe_foreign(store);
    }
    match read_key(store, LegacyApp::Wallpaper.service(), Interaction::Silent)? {
        FoundKey::Value(key) => {
            stage_wallpaper_copy(store, &key)?;
            Ok(Probe::Adopted(LegacyApp::Wallpaper))
        }
        FoundKey::Locked => Ok(Probe::NeedsConsent(LegacyApp::Wallpaper)),
        FoundKey::Absent => probe_foreign(store),
    }
}

pub fn adopt_with_consent(
    store: &impl CredentialStore,
    app: LegacyApp,
) -> Result<(), LicenseError> {
    let key = match read_key(store, app.service(), Interaction::User)? {
        FoundKey::Value(key) => key,
        FoundKey::Locked => return Err(LicenseError::NeedsInteraction),
        FoundKey::Absent => return Err(LicenseError::EmptyKey),
    };
    copy_verified(store, app.service(), &key, Interaction::User)
}

/// Launch check. `Interaction::User` lets macOS ask for a license it will not hand over silently.
pub async fn ensure_licensed(
    store: &impl CredentialStore,
    validator_url: &str,
    interaction: Interaction,
) -> Result<Ensured, LicenseError> {
    let Some(secret) = store.get(SERVICE, LICENSE_ACCOUNT, interaction)? else {
        return Err(LicenseError::EmptyKey);
    };
    let key = secret.expose().to_string();
    let age = match store.get(SERVICE, STATUS_ACCOUNT, interaction) {
        Ok(status) => status.and_then(|status| status_age(status.expose(), &key, now_secs())),
        Err(VaultError::NeedsInteraction | VaultError::Denied) => None,
        Err(err) => return Err(err.into()),
    };
    if launch_step(accept_key(&key), age)? == Launch::Licensed {
        return Ok(Ensured { grace: false, key });
    }
    match validate_online(&key, &device_id(), validator_url).await {
        Ok(signed) => {
            accept_key(&signed)?;
            let _ = write_status(store, &key, Interaction::Silent);
            Ok(Ensured { grace: false, key })
        }
        Err(LicenseError::Network(_)) if age.is_some_and(|age| age <= GRACE_SECS) => {
            Ok(Ensured { grace: true, key })
        }
        Err(err) => {
            if matches!(
                err,
                LicenseError::InvalidKey | LicenseError::NoAccess | LicenseError::DeviceMismatch
            ) {
                // Without a last good check, a later outage gets no grace.
                let _ = store.delete(SERVICE, STATUS_ACCOUNT);
            }
            Err(err)
        }
    }
}

pub async fn activate(
    store: &impl CredentialStore,
    key: &str,
    validator_url: &str,
) -> Result<String, LicenseError> {
    let key = crate::normalize_key(key);
    if key.is_empty() {
        return Err(LicenseError::EmptyKey);
    }
    accept_key(&key)?;
    let signed = validate_online(&key, &device_id(), validator_url).await?;
    accept_key(&signed)?;
    store_signed(store, signed)
}

fn store_signed(store: &impl CredentialStore, signed: String) -> Result<String, LicenseError> {
    let secret = Secret::new(signed);
    write_back(store, LICENSE_ACCOUNT, &secret, Interaction::User)?;
    write_status(store, secret.expose(), Interaction::User)?;
    Ok(secret.expose().to_string())
}

pub fn clear_license(store: &impl CredentialStore) -> Result<(), LicenseError> {
    write_back(
        store,
        CLEARED_ACCOUNT,
        &Secret::new(CLEARED_MARK),
        Interaction::User,
    )?;
    for account in [LICENSE_ACCOUNT, STATUS_ACCOUNT, CLEANUP_ACCOUNT] {
        match store.delete(SERVICE, account)? {
            DeleteOutcome::Removed | DeleteOutcome::Absent => {}
            DeleteOutcome::NeedsInteraction => return Err(LicenseError::NeedsInteraction),
        }
    }
    let wallpaper = LegacyApp::Wallpaper.service();
    for account in [LICENSE_ACCOUNT, STATUS_ACCOUNT] {
        store.delete(wallpaper, account)?;
    }
    Ok(())
}

fn cleared_mark(store: &impl CredentialStore) -> Result<bool, LicenseError> {
    match store.exists(SERVICE, CLEARED_ACCOUNT)? {
        Existence::Present | Existence::NeedsInteraction => Ok(true),
        Existence::Absent => Ok(false),
    }
}

pub fn provider_set(
    store: &impl CredentialStore,
    provider: ProviderId,
    key: &str,
) -> Result<(), LicenseError> {
    let key = key.trim();
    if key.is_empty() {
        return Err(LicenseError::ProviderKeyEmpty);
    }
    write_back(
        store,
        provider.account(),
        &Secret::new(key),
        Interaction::User,
    )
}

pub fn provider_clear(
    store: &impl CredentialStore,
    provider: ProviderId,
) -> Result<(), LicenseError> {
    match store.delete(SERVICE, provider.account())? {
        DeleteOutcome::Removed | DeleteOutcome::Absent => Ok(()),
        DeleteOutcome::NeedsInteraction => Err(LicenseError::NeedsInteraction),
    }
}

pub fn migrate_provider(
    store: &impl CredentialStore,
    provider: ProviderId,
) -> Result<ProviderProbe, LicenseError> {
    match store.exists(SERVICE, provider.account())? {
        Existence::Present | Existence::NeedsInteraction => return Ok(ProviderProbe::Ready),
        Existence::Absent => {}
    }
    match store.get(
        LEGACY_PROVIDER_SERVICE,
        provider.legacy_account(),
        Interaction::Silent,
    ) {
        Ok(Some(secret)) => {
            write_back(store, provider.account(), &secret, Interaction::Silent)?;
            Ok(ProviderProbe::Adopted)
        }
        Ok(None) => Ok(ProviderProbe::Absent),
        Err(VaultError::NeedsInteraction) | Err(VaultError::Denied) => {
            Ok(ProviderProbe::NeedsPaste)
        }
        Err(err) => Err(err.into()),
    }
}

fn probe_foreign(store: &impl CredentialStore) -> Result<Probe, LicenseError> {
    for app in [LegacyApp::Resume, LegacyApp::Clean, LegacyApp::Slim] {
        if foreign_item(store, app)? {
            return Ok(Probe::NeedsConsent(app));
        }
    }
    Ok(Probe::Nothing)
}

fn foreign_item(store: &impl CredentialStore, app: LegacyApp) -> Result<bool, LicenseError> {
    match store.exists(app.service(), LICENSE_ACCOUNT) {
        Ok(Existence::Present | Existence::NeedsInteraction) => Ok(true),
        Ok(Existence::Absent) | Err(VaultError::Denied) => Ok(false),
        Err(err) => Err(err.into()),
    }
}

fn read_key(
    store: &impl CredentialStore,
    service: &str,
    interaction: Interaction,
) -> Result<FoundKey, LicenseError> {
    match store.get(service, LICENSE_ACCOUNT, interaction) {
        Ok(Some(secret)) => Ok(FoundKey::Value(secret)),
        Ok(None) => Ok(FoundKey::Absent),
        Err(VaultError::NeedsInteraction | VaultError::Denied) => Ok(FoundKey::Locked),
        Err(err) => Err(err.into()),
    }
}

fn copy_verified(
    store: &impl CredentialStore,
    source: &str,
    key: &Secret,
    interaction: Interaction,
) -> Result<(), LicenseError> {
    if let Some(status) = matching_status(store, source, key.expose(), interaction)? {
        write_back(store, STATUS_ACCOUNT, &status, interaction)?;
    }
    write_back(store, LICENSE_ACCOUNT, key, interaction)
}

fn matching_status(
    store: &impl CredentialStore,
    service: &str,
    key: &str,
    interaction: Interaction,
) -> Result<Option<Secret>, LicenseError> {
    match store.get(service, STATUS_ACCOUNT, interaction) {
        Ok(status) => Ok(status.filter(|status| status_binds(status.expose(), key))),
        Err(VaultError::NeedsInteraction | VaultError::Denied) => Ok(None),
        Err(err) => Err(err.into()),
    }
}

fn write_back(
    store: &impl CredentialStore,
    account: &str,
    secret: &Secret,
    interaction: Interaction,
) -> Result<(), LicenseError> {
    store.set(SERVICE, account, secret, interaction)?;
    let Some(back) = store.get(SERVICE, account, interaction)? else {
        return Err(VaultError::Mismatch.into());
    };
    if back.expose() != secret.expose() {
        return Err(VaultError::Mismatch.into());
    }
    Ok(())
}

fn stage_wallpaper_copy(store: &impl CredentialStore, key: &Secret) -> Result<(), LicenseError> {
    let source = LegacyApp::Wallpaper.service();
    if let Some(status) = matching_status(store, source, key.expose(), Interaction::Silent)? {
        write_back(store, STATUS_ACCOUNT, &status, Interaction::Silent)?;
    }
    write_back(
        store,
        CLEANUP_ACCOUNT,
        &Secret::new(CLEANUP_PENDING),
        Interaction::Silent,
    )?;
    if let Err(err) = write_back(store, LICENSE_ACCOUNT, key, Interaction::Silent) {
        let _ = store.delete(SERVICE, CLEANUP_ACCOUNT);
        return Err(err);
    }
    finish_wallpaper_cleanup(store)
}

pub async fn activate_with_code(
    store: &impl CredentialStore,
    email: &str,
    code: &str,
    validator_url: &str,
) -> Result<String, LicenseError> {
    let signed = crate::signed_key_for_code(email, code, validator_url).await?;
    store_signed(store, signed)
}

fn write_status(
    store: &impl CredentialStore,
    key: &str,
    interaction: Interaction,
) -> Result<(), LicenseError> {
    let status = Secret::new(status_document(key)?);
    write_back(store, STATUS_ACCOUNT, &status, interaction)
}

fn finish_wallpaper_cleanup(store: &impl CredentialStore) -> Result<(), LicenseError> {
    let pending = match store.get(SERVICE, CLEANUP_ACCOUNT, Interaction::Silent) {
        Ok(Some(secret)) => secret.expose() == CLEANUP_PENDING,
        Ok(None) => false,
        Err(VaultError::NeedsInteraction) => return Ok(()),
        Err(err) => return Err(err.into()),
    };
    if !pending {
        return Ok(());
    }
    match store.get(SERVICE, LICENSE_ACCOUNT, Interaction::Silent) {
        Ok(Some(_)) => {}
        Ok(None) | Err(VaultError::NeedsInteraction) => return Ok(()),
        Err(err) => return Err(err.into()),
    }
    let mut blocked = false;
    for account in [LICENSE_ACCOUNT, STATUS_ACCOUNT] {
        match store.delete(LegacyApp::Wallpaper.service(), account)? {
            DeleteOutcome::Removed | DeleteOutcome::Absent => {}
            DeleteOutcome::NeedsInteraction => blocked = true,
        }
    }
    if !blocked {
        store.delete(SERVICE, CLEANUP_ACCOUNT)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::{Read, Write};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::Arc;

    use super::*;
    use crate::vault::{Access, MemoryStore};

    fn open(service: &str, account: &str, value: &str, store: &MemoryStore) {
        store.insert(service, account, value, Access::Open);
    }

    #[test]
    fn status_written_without_the_key_is_overwritten_on_the_next_run() {
        let store = MemoryStore::new();
        let key = "LIC1.buyer";
        open(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT, key, &store);
        open(
            LegacyApp::Wallpaper.service(),
            STATUS_ACCOUNT,
            &status_document(key).unwrap(),
            &store,
        );
        open(
            SERVICE,
            STATUS_ACCOUNT,
            &status_document("other-key").unwrap(),
            &store,
        );
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::Adopted(LegacyApp::Wallpaper)
        );
        assert_eq!(store.value(SERVICE, LICENSE_ACCOUNT).as_deref(), Some(key));
        let status = store.value(SERVICE, STATUS_ACCOUNT).unwrap();
        assert!(status_binds(&status, key), "{status}");
        assert!(!status_binds(&status, "other-key"));
    }

    #[test]
    fn a_readable_new_key_returns_ready_without_a_second_copy() {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.kept", &store);
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.old",
            &store,
        );
        store.clear_ops();
        assert_eq!(migrate(&store).unwrap(), Probe::Ready);
        assert_eq!(store.set_count(), 0);
        assert_eq!(store.delete_count(), 0);
        assert_eq!(store.secret_gets(LegacyApp::Wallpaper.service()), 0);
        assert_eq!(
            store
                .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("LIC1.old")
        );
    }

    #[test]
    fn pending_cleanup_deletes_wallpaper_items_and_the_next_ready_does_not() {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.kept", &store);
        open(SERVICE, CLEANUP_ACCOUNT, CLEANUP_PENDING, &store);
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.old",
            &store,
        );
        open(
            LegacyApp::Wallpaper.service(),
            STATUS_ACCOUNT,
            "status",
            &store,
        );
        assert_eq!(migrate(&store).unwrap(), Probe::Ready);
        assert!(store
            .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
            .is_none());
        assert!(store
            .value(LegacyApp::Wallpaper.service(), STATUS_ACCOUNT)
            .is_none());
        assert!(store.value(SERVICE, CLEANUP_ACCOUNT).is_none());
        store.clear_ops();
        assert_eq!(migrate(&store).unwrap(), Probe::Ready);
        assert_eq!(store.set_count(), 0);
        assert_eq!(store.delete_count(), 0);
    }

    #[test]
    fn wallpaper_delete_is_skipped_when_the_store_needs_interaction() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.buyer",
            &store,
        );
        store.lock_delete(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT);
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::Adopted(LegacyApp::Wallpaper)
        );
        assert_eq!(
            store
                .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("LIC1.buyer")
        );
        assert_eq!(
            store.value(SERVICE, CLEANUP_ACCOUNT).as_deref(),
            Some(CLEANUP_PENDING)
        );
        store.clear_ops();
        assert_eq!(migrate(&store).unwrap(), Probe::Ready);
        assert!(store.delete_count() > 0);
        assert_eq!(
            store
                .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("LIC1.buyer")
        );
    }

    #[test]
    fn a_second_ready_after_a_finished_copy_does_not_write_or_delete() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.once",
            &store,
        );
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::Adopted(LegacyApp::Wallpaper)
        );
        store.clear_ops();
        assert_eq!(migrate(&store).unwrap(), Probe::Ready);
        assert_eq!(store.set_count(), 0);
        assert_eq!(store.delete_count(), 0);
        assert_eq!(store.user_gets(), 0);
    }

    #[test]
    fn a_status_whose_hash_does_not_match_is_not_copied() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.buyer",
            &store,
        );
        open(
            LegacyApp::Wallpaper.service(),
            STATUS_ACCOUNT,
            &status_document("someone-else").unwrap(),
            &store,
        );
        migrate(&store).unwrap();
        assert!(store.value(SERVICE, STATUS_ACCOUNT).is_none());
        assert_eq!(
            store.value(SERVICE, LICENSE_ACCOUNT).as_deref(),
            Some("LIC1.buyer")
        );
    }

    #[test]
    fn a_permissive_resume_item_is_not_read_or_deleted_before_consent() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Resume.service(),
            LICENSE_ACCOUNT,
            "resume-secret",
            &store,
        );
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::NeedsConsent(LegacyApp::Resume)
        );
        assert_eq!(store.secret_gets(LegacyApp::Resume.service()), 0);
        assert_eq!(store.user_gets(), 0);
        assert_eq!(store.delete_count(), 0);
        assert_eq!(
            store
                .value(LegacyApp::Resume.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("resume-secret")
        );
        assert!(store.value(SERVICE, LICENSE_ACCOUNT).is_none());
        assert_eq!(store.secret_gets(LegacyApp::Clean.service()), 0);
        assert_eq!(store.secret_gets(LegacyApp::Slim.service()), 0);
    }

    #[test]
    fn a_locked_foreign_item_is_not_treated_as_absent() {
        let store = MemoryStore::new();
        store.insert(
            LegacyApp::Resume.service(),
            LICENSE_ACCOUNT,
            "resume-secret",
            Access::Locked,
        );
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::NeedsConsent(LegacyApp::Resume)
        );
        assert_eq!(store.secret_gets(LegacyApp::Resume.service()), 0);
        assert_eq!(store.delete_count(), 0);
        assert_eq!(
            store
                .value(LegacyApp::Resume.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("resume-secret")
        );
    }

    #[test]
    fn foreign_probe_stops_at_the_first_service() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Clean.service(),
            LICENSE_ACCOUNT,
            "clean-secret",
            &store,
        );
        open(
            LegacyApp::Slim.service(),
            LICENSE_ACCOUNT,
            "slim-secret",
            &store,
        );
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::NeedsConsent(LegacyApp::Clean)
        );
        assert_eq!(store.secret_gets(LegacyApp::Clean.service()), 0);
        assert!(store
            .ops()
            .iter()
            .all(|op| !matches!(op, crate::vault::StoreOp::Exists { service, .. } if service == LegacyApp::Slim.service())));
    }

    #[test]
    fn adopt_reads_with_consent_and_does_not_delete_the_source() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Resume.service(),
            LICENSE_ACCOUNT,
            "resume-secret",
            &store,
        );
        let status = status_document("resume-secret").unwrap();
        open(LegacyApp::Resume.service(), STATUS_ACCOUNT, &status, &store);
        adopt_with_consent(&store, LegacyApp::Resume).unwrap();
        assert!(store.user_gets() > 0);
        assert_eq!(store.delete_count(), 0);
        assert_eq!(
            store.value(SERVICE, LICENSE_ACCOUNT).as_deref(),
            Some("resume-secret")
        );
        assert_eq!(
            store
                .value(LegacyApp::Resume.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("resume-secret")
        );
        assert!(status_binds(
            &store.value(SERVICE, STATUS_ACCOUNT).unwrap(),
            "resume-secret"
        ));
    }

    #[test]
    fn provider_copy_reads_back_and_leaves_the_source() {
        let store = MemoryStore::new();
        open(LEGACY_PROVIDER_SERVICE, "anthropic", "sk-ant-test", &store);
        assert_eq!(
            migrate_provider(&store, ProviderId::Anthropic).unwrap(),
            ProviderProbe::Adopted
        );
        assert_eq!(
            store
                .value(SERVICE, ProviderId::Anthropic.account())
                .as_deref(),
            Some("sk-ant-test")
        );
        assert_eq!(
            store.value(LEGACY_PROVIDER_SERVICE, "anthropic").as_deref(),
            Some("sk-ant-test")
        );
        store.clear_ops();
        assert_eq!(
            migrate_provider(&store, ProviderId::Anthropic).unwrap(),
            ProviderProbe::Ready
        );
        assert_eq!(store.set_count(), 0);
        assert_eq!(store.delete_count(), 0);
        assert_eq!(store.secret_gets(LEGACY_PROVIDER_SERVICE), 0);
    }

    #[test]
    fn a_locked_provider_key_asks_for_a_paste_and_does_not_prompt() {
        let store = MemoryStore::new();
        store.insert(
            LEGACY_PROVIDER_SERVICE,
            "openai",
            "sk-openai",
            Access::Locked,
        );
        assert_eq!(
            migrate_provider(&store, ProviderId::OpenAI).unwrap(),
            ProviderProbe::NeedsPaste
        );
        assert_eq!(store.user_gets(), 0);
        assert!(store.value(SERVICE, ProviderId::OpenAI.account()).is_none());
    }

    #[test]
    fn provider_set_and_clear_report_presence_and_hide_the_secret() {
        let store = MemoryStore::new();
        let secret = "sk-ant-super-secret-value";
        provider_set(&store, ProviderId::Anthropic, secret).unwrap();
        assert_eq!(
            store
                .value(SERVICE, ProviderId::Anthropic.account())
                .as_deref(),
            Some(secret)
        );
        let err = provider_set(&store, ProviderId::Anthropic, "  ").unwrap_err();
        assert!(!err.user_message().contains(secret));
        assert!(!format!("{err:?}").contains(secret));
        provider_clear(&store, ProviderId::Anthropic).unwrap();
        assert!(store
            .value(SERVICE, ProviderId::Anthropic.account())
            .is_none());
    }

    #[test]
    fn a_denied_wallpaper_key_is_offered_and_a_denied_foreign_probe_is_skipped() {
        let wallpaper = MemoryStore::new();
        wallpaper.insert(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "wall-secret",
            Access::Denied,
        );
        assert_eq!(
            migrate(&wallpaper).unwrap(),
            Probe::NeedsConsent(LegacyApp::Wallpaper)
        );
        assert_eq!(wallpaper.secret_gets(LegacyApp::Wallpaper.service()), 1);

        let foreign = MemoryStore::new();
        foreign.insert(
            LegacyApp::Resume.service(),
            LICENSE_ACCOUNT,
            "resume-secret",
            Access::Denied,
        );
        foreign.insert(
            LegacyApp::Clean.service(),
            LICENSE_ACCOUNT,
            "clean-secret",
            Access::Open,
        );
        assert_eq!(
            migrate(&foreign).unwrap(),
            Probe::NeedsConsent(LegacyApp::Clean)
        );
        assert_eq!(foreign.secret_gets(LegacyApp::Resume.service()), 0);
    }

    #[test]
    fn clear_license_drops_wallpaper_and_a_blocked_delete_stays_cleared() {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.here", &store);
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "wall-secret",
            &store,
        );
        clear_license(&store).unwrap();
        assert!(store.value(SERVICE, LICENSE_ACCOUNT).is_none());
        assert!(store
            .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
            .is_none());
        assert_eq!(migrate(&store).unwrap(), Probe::Nothing);
        assert!(store.value(SERVICE, LICENSE_ACCOUNT).is_none());

        let blocked = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.here", &blocked);
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "wall-secret",
            &blocked,
        );
        blocked.lock_delete(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT);
        clear_license(&blocked).unwrap();
        assert_eq!(
            blocked
                .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("wall-secret")
        );
        assert_eq!(migrate(&blocked).unwrap(), Probe::Nothing);
        assert!(blocked.value(SERVICE, LICENSE_ACCOUNT).is_none());
    }

    #[test]
    fn a_partial_clear_marks_cleared_before_it_deletes_the_key() {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.here", &store);
        open(SERVICE, STATUS_ACCOUNT, "status-doc", &store);
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "wall-secret",
            &store,
        );
        store.lock_delete(SERVICE, STATUS_ACCOUNT);
        let err = clear_license(&store).unwrap_err();
        assert!(matches!(err, LicenseError::NeedsInteraction));
        assert!(store.value(SERVICE, LICENSE_ACCOUNT).is_none());
        assert_eq!(
            store.value(SERVICE, STATUS_ACCOUNT).as_deref(),
            Some("status-doc")
        );
        assert_eq!(
            store.value(SERVICE, CLEARED_ACCOUNT).as_deref(),
            Some(CLEARED_MARK)
        );
        assert_eq!(
            store
                .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("wall-secret")
        );
        assert_eq!(migrate(&store).unwrap(), Probe::Nothing);
        let ops = store.ops();
        let marked = ops.iter().position(|op| {
            matches!(op, crate::vault::StoreOp::Set { account, .. } if account == CLEARED_ACCOUNT)
        });
        let deleted = ops.iter().position(|op| {
            matches!(
                op,
                crate::vault::StoreOp::Delete { service, account, .. }
                    if service == SERVICE && account == LICENSE_ACCOUNT
            )
        });
        let (Some(marked), Some(deleted)) = (marked, deleted) else {
            panic!("missing mark or delete: {ops:?}");
        };
        assert!(marked < deleted);
    }

    #[test]
    fn clear_license_does_not_delete_a_foreign_item() {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.here", &store);
        open(
            LegacyApp::Resume.service(),
            LICENSE_ACCOUNT,
            "resume-secret",
            &store,
        );
        clear_license(&store).unwrap();
        assert!(store.value(SERVICE, LICENSE_ACCOUNT).is_none());
        assert_eq!(
            store
                .value(LegacyApp::Resume.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("resume-secret")
        );
    }

    #[test]
    fn the_cleanup_receipt_is_written_before_the_key_and_delete_follows_it() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.buyer",
            &store,
        );
        migrate(&store).unwrap();
        let ops = store.ops();
        let receipt = ops.iter().position(|op| {
            matches!(op, crate::vault::StoreOp::Set { account, .. } if account == CLEANUP_ACCOUNT)
        });
        let key = ops.iter().position(|op| {
            matches!(op, crate::vault::StoreOp::Set { account, .. } if account == LICENSE_ACCOUNT)
        });
        let deleted = ops.iter().position(|op| {
            matches!(
                op,
                crate::vault::StoreOp::Delete { service, .. }
                    if service == LegacyApp::Wallpaper.service()
            )
        });
        let (Some(receipt), Some(key), Some(deleted)) = (receipt, key, deleted) else {
            panic!("missing receipt, key, or delete: {ops:?}");
        };
        assert!(receipt < key);
        assert!(key < deleted);
    }

    #[test]
    fn a_failed_key_write_leaves_the_wallpaper_item() {
        let store = FailFirstLicenseWrite::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.buyer",
            &store.inner,
        );
        assert!(migrate(&store).is_err());
        assert_eq!(
            store
                .inner
                .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
                .as_deref(),
            Some("LIC1.buyer")
        );
        assert!(store.inner.value(SERVICE, LICENSE_ACCOUNT).is_none());
        assert!(store.inner.ops().iter().all(|op| {
            !matches!(
                op,
                crate::vault::StoreOp::Delete { service, .. }
                    if service == LegacyApp::Wallpaper.service()
            )
        }));
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::Adopted(LegacyApp::Wallpaper)
        );
        assert_eq!(
            store.inner.value(SERVICE, LICENSE_ACCOUNT).as_deref(),
            Some("LIC1.buyer")
        );
        assert!(store
            .inner
            .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
            .is_none());
    }

    #[test]
    fn a_pending_receipt_without_a_key_still_copies() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.buyer",
            &store,
        );
        open(SERVICE, CLEANUP_ACCOUNT, CLEANUP_PENDING, &store);
        assert_eq!(
            migrate(&store).unwrap(),
            Probe::Adopted(LegacyApp::Wallpaper)
        );
        assert_eq!(
            store.value(SERVICE, LICENSE_ACCOUNT).as_deref(),
            Some("LIC1.buyer")
        );
        assert!(store
            .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
            .is_none());
    }

    #[test]
    fn cleanup_does_not_delete_resume_clean_or_slim() {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, "LIC1.kept", &store);
        open(SERVICE, CLEANUP_ACCOUNT, CLEANUP_PENDING, &store);
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "LIC1.old",
            &store,
        );
        for app in [LegacyApp::Resume, LegacyApp::Clean, LegacyApp::Slim] {
            open(app.service(), LICENSE_ACCOUNT, "foreign-secret", &store);
        }
        assert_eq!(migrate(&store).unwrap(), Probe::Ready);
        assert!(store
            .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
            .is_none());
        for app in [LegacyApp::Resume, LegacyApp::Clean, LegacyApp::Slim] {
            assert_eq!(
                store.value(app.service(), LICENSE_ACCOUNT).as_deref(),
                Some("foreign-secret")
            );
            assert_eq!(store.secret_gets(app.service()), 0);
        }
    }

    struct FailFirstLicenseWrite {
        inner: MemoryStore,
        armed: AtomicBool,
    }

    impl FailFirstLicenseWrite {
        fn new() -> Self {
            Self {
                inner: MemoryStore::new(),
                armed: AtomicBool::new(true),
            }
        }
    }

    impl CredentialStore for FailFirstLicenseWrite {
        fn get(
            &self,
            service: &str,
            account: &str,
            interaction: Interaction,
        ) -> Result<Option<Secret>, VaultError> {
            self.inner.get(service, account, interaction)
        }

        fn exists(&self, service: &str, account: &str) -> Result<Existence, VaultError> {
            self.inner.exists(service, account)
        }

        fn set(
            &self,
            service: &str,
            account: &str,
            secret: &Secret,
            interaction: Interaction,
        ) -> Result<(), VaultError> {
            if service == SERVICE
                && account == LICENSE_ACCOUNT
                && self.armed.swap(false, Ordering::SeqCst)
            {
                return Err(VaultError::Unavailable("the key was not saved".into()));
            }
            self.inner.set(service, account, secret, interaction)
        }

        fn delete(&self, service: &str, account: &str) -> Result<DeleteOutcome, VaultError> {
            self.inner.delete(service, account)
        }
    }

    struct ClearHook;

    impl Drop for ClearHook {
        fn drop(&mut self) {
            crate::set_verify_hook(None);
        }
    }

    pub(crate) fn serve(status: u16, body: &'static str) -> (String, Arc<AtomicUsize>) {
        let hits = Arc::new(AtomicUsize::new(0));
        let count = Arc::clone(&hits);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            for _ in 0..4 {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                count.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 1024];
                let mut total = Vec::new();
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            total.extend_from_slice(&buf[..n]);
                            if total.windows(4).any(|window| window == b"\r\n\r\n") {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let header = format!(
                    "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        (format!("http://{addr}/activate"), hits)
    }

    fn accept_test_key(key: &str) -> Result<(), LicenseError> {
        if key == "example-signed-key" {
            Ok(())
        } else {
            Err(LicenseError::InvalidKey)
        }
    }

    const KEY: &str = "example-signed-key";
    const DAY: u64 = 24 * 60 * 60;
    const ACTIVE: &str = r#"{"ok":true,"status":"active","key":"example-signed-key"}"#;
    const DOWN: &str = r#"{"ok":false,"error":"server_error"}"#;

    fn status_at(validated_at: u64) -> String {
        serde_json::to_string(&crate::CachedStatus {
            key_hash: crate::hash_hex(KEY),
            validated_at,
        })
        .unwrap()
    }

    fn licensed_store(validated_at: u64) -> MemoryStore {
        let store = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, KEY, &store);
        open(SERVICE, STATUS_ACCOUNT, &status_at(validated_at), &store);
        store
    }

    async fn launch(store: &MemoryStore, url: &str) -> Result<bool, LicenseError> {
        ensure_licensed(store, url, Interaction::Silent)
            .await
            .map(|ensured| ensured.grace)
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_key_checked_this_week_opens_without_the_network() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let (url, hits) = serve(500, DOWN);
        let store = licensed_store(now_secs() - 6 * DAY);
        assert_eq!(launch(&store, &url).await, Ok(false));
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_good_weekly_check_starts_a_new_week() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let (url, hits) = serve(200, ACTIVE);
        let store = licensed_store(now_secs() - 8 * DAY);
        assert_eq!(launch(&store, &url).await, Ok(false));
        assert_eq!(launch(&store, &url).await, Ok(false));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn an_outage_keeps_the_app_open_for_thirty_days_after_a_good_check() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let (url, _) = serve(500, DOWN);
        let inside = licensed_store(now_secs() - GRACE_SECS + 60);
        assert_eq!(launch(&inside, &url).await, Ok(true));
        let outside = licensed_store(now_secs() - GRACE_SECS - 60);
        assert!(matches!(
            launch(&outside, &url).await,
            Err(LicenseError::Network(_))
        ));
        let never_checked = MemoryStore::new();
        open(SERVICE, LICENSE_ACCOUNT, KEY, &never_checked);
        assert!(matches!(
            launch(&never_checked, &url).await,
            Err(LicenseError::Network(_))
        ));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_definite_no_is_remembered_through_a_later_outage() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        for (body, want) in [
            (r#"{"ok":false,"error":"refunded"}"#, LicenseError::NoAccess),
            (
                r#"{"ok":false,"error":"invalid_key"}"#,
                LicenseError::InvalidKey,
            ),
            (
                r#"{"ok":false,"error":"device_limit"}"#,
                LicenseError::DeviceMismatch,
            ),
        ] {
            let store = licensed_store(now_secs() - 8 * DAY);
            let (refuses, _) = serve(403, body);
            assert_eq!(launch(&store, &refuses).await, Err(want));
            let (down, _) = serve(500, DOWN);
            assert!(matches!(
                launch(&store, &down).await,
                Err(LicenseError::Network(_))
            ));
            // The key stays, so a restored license opens again by itself.
            let (active, _) = serve(200, ACTIVE);
            assert_eq!(launch(&store, &active).await, Ok(false));
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn an_answer_that_is_not_about_the_key_keeps_the_grace_window() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let store = licensed_store(now_secs() - 8 * DAY);
        let (odd, _) = serve(404, r#"{"ok":false,"error":"not_found"}"#);
        assert!(matches!(
            launch(&store, &odd).await,
            Err(LicenseError::Other(_))
        ));
        let (down, _) = serve(500, DOWN);
        assert_eq!(launch(&store, &down).await, Ok(true));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_check_dated_in_the_future_is_due_now_and_keeps_the_grace_window() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let store = licensed_store(now_secs() + 365 * DAY);
        let (down, hits) = serve(500, DOWN);
        assert_eq!(launch(&store, &down).await, Ok(true));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
        let (active, hits) = serve(200, ACTIVE);
        assert_eq!(launch(&store, &active).await, Ok(false));
        assert_eq!(launch(&store, &active).await, Ok(false));
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_locked_license_opens_once_macos_may_ask() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let (url, hits) = serve(500, DOWN);
        let store = MemoryStore::new();
        store.insert(SERVICE, LICENSE_ACCOUNT, KEY, Access::Locked);
        store.insert(
            SERVICE,
            STATUS_ACCOUNT,
            &status_at(now_secs()),
            Access::Locked,
        );
        assert_eq!(
            launch(&store, &url).await,
            Err(LicenseError::NeedsInteraction)
        );
        assert_eq!(store.user_gets(), 0);
        let ensured = ensure_licensed(&store, &url, Interaction::User)
            .await
            .unwrap();
        assert!(!ensured.grace);
        assert_eq!(ensured.key, KEY);
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn activation_replaces_a_locked_license() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let (url, _) = serve(200, ACTIVE);
        let store = MemoryStore::new();
        store.insert(SERVICE, LICENSE_ACCOUNT, "LIC1.old", Access::Locked);
        store.insert(SERVICE, STATUS_ACCOUNT, "old", Access::Locked);
        assert_eq!(activate(&store, KEY, &url).await.as_deref(), Ok(KEY));
        assert_eq!(launch(&store, &url).await, Ok(false));
    }

    #[tokio::test]
    async fn a_mem_key_asks_for_activation_without_the_network() {
        let store = MemoryStore::new();
        open(
            LegacyApp::Wallpaper.service(),
            LICENSE_ACCOUNT,
            "mem_buyer",
            &store,
        );
        let (url, hits) = serve(500, DOWN);
        migrate(&store).unwrap();
        for _ in 0..2 {
            assert_eq!(migrate(&store).unwrap(), Probe::Ready);
            assert_eq!(launch(&store, &url).await, Err(LicenseError::InvalidKey));
        }
        assert_eq!(
            activate(&store, "mem_buyer", &url).await,
            Err(LicenseError::InvalidKey)
        );
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_denied_status_does_not_cancel_the_adoption() {
        let store = MemoryStore::new();
        let resume = LegacyApp::Resume.service();
        open(resume, LICENSE_ACCOUNT, "resume-secret", &store);
        store.insert(resume, STATUS_ACCOUNT, "status", Access::Denied);
        adopt_with_consent(&store, LegacyApp::Resume).unwrap();
        assert_eq!(
            store.value(SERVICE, LICENSE_ACCOUNT).as_deref(),
            Some("resume-secret")
        );
        assert!(store.value(SERVICE, STATUS_ACCOUNT).is_none());
    }

    #[tokio::test(flavor = "current_thread")]
    async fn email_activation_stores_the_signed_key_on_the_new_service() {
        crate::set_verify_hook(Some(accept_test_key));
        let _hook = ClearHook;
        let store = MemoryStore::new();
        let (url, _) = serve(
            200,
            r#"{"ok":true,"status":"active","key":"example-signed-key"}"#,
        );
        activate_with_code(&store, "a@b.co", "123456", &url)
            .await
            .unwrap();
        assert_eq!(
            store.value(SERVICE, LICENSE_ACCOUNT).as_deref(),
            Some("example-signed-key")
        );
        assert!(status_binds(
            &store.value(SERVICE, STATUS_ACCOUNT).unwrap(),
            "example-signed-key"
        ));
        assert!(store
            .value(LegacyApp::Wallpaper.service(), LICENSE_ACCOUNT)
            .is_none());
        assert!(store
            .value(LegacyApp::Resume.service(), LICENSE_ACCOUNT)
            .is_none());
    }
}
