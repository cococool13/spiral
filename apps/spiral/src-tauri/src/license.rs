use serde::{Deserialize, Serialize};
use spiral_license::migrate::{self, Ensured, LegacyApp, Probe, ProviderId, ProviderProbe};
use spiral_license::vault::{CredentialStore, Interaction};
use spiral_license::LicenseError;
use tauri::async_runtime::block_on;
use tauri::Manager;

#[cfg(target_os = "macos")]
type PlatformStore = spiral_license::macos::MacStore;
#[cfg(target_os = "windows")]
type PlatformStore = spiral_license::windows::WinStore;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
type PlatformStore = spiral_license::vault::MemoryStore;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LicenseView {
    Licensed {
        grace: bool,
        key: String,
        device: String,
    },
    NeedsActivation {
        offer: Option<LegacyApp>,
    },
    Retry {
        message: String,
    },
    Locked {
        message: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProviderView {
    Present,
    NeedsPaste,
    Absent,
}

pub fn view_from_probe(probe: Probe) -> Option<LicenseView> {
    match probe {
        Probe::NeedsConsent(app) => Some(LicenseView::NeedsActivation { offer: Some(app) }),
        Probe::Nothing => Some(LicenseView::NeedsActivation { offer: None }),
        Probe::Ready | Probe::Adopted(_) => None,
    }
}

pub struct LicenseGate<S = PlatformStore> {
    store: S,
    /// `None` until a check settles.
    settled: tokio::sync::Mutex<Option<LicenseView>>,
}

impl LicenseGate {
    pub fn production() -> Self {
        Self::new(PlatformStore::default())
    }
}

impl<S: CredentialStore> LicenseGate<S> {
    fn new(store: S) -> Self {
        Self {
            store,
            settled: tokio::sync::Mutex::new(None),
        }
    }

    pub async fn view(&self) -> LicenseView {
        let mut settled = self.settled.lock().await;
        if let Some(view) = settled.as_ref() {
            return view.clone();
        }
        let checked = evaluate(&self.store, &validator_url(), Interaction::Silent).await;
        checked.settle(&mut settled)
    }

    /// The user asked, so macOS may prompt for a license it would not hand over silently.
    pub async fn retry(&self) -> LicenseView {
        let mut settled = self.settled.lock().await;
        let checked = evaluate(&self.store, &validator_url(), Interaction::User).await;
        checked.settle(&mut settled)
    }

    pub async fn use_legacy(&self, app: LegacyApp) -> Result<LicenseView, String> {
        let mut settled = self.settled.lock().await;
        let checked = match migrate::adopt_with_consent(&self.store, app) {
            Ok(()) => ensure_view(&self.store, &validator_url(), Interaction::User).await,
            Err(LicenseError::Denied | LicenseError::NeedsInteraction) => {
                *settled = Some(LicenseView::NeedsActivation { offer: None });
                return Err(LicenseError::Denied.user_message());
            }
            Err(err) => classify(err),
        };
        Ok(checked.settle(&mut settled))
    }

    pub async fn activate(&self, key: &str) -> Result<(), String> {
        let mut settled = self.settled.lock().await;
        let stored = migrate::activate(&self.store, key, &validator_url())
            .await
            .map_err(message)?;
        *settled = Some(licensed_view(&stored, false));
        Ok(())
    }

    pub async fn activate_email(&self, email: &str, code: &str) -> Result<(), String> {
        let mut settled = self.settled.lock().await;
        let stored = migrate::activate_with_code(&self.store, email, code, &validator_url())
            .await
            .map_err(message)?;
        *settled = Some(licensed_view(&stored, false));
        Ok(())
    }

    pub async fn clear(&self) -> Result<(), String> {
        let mut settled = self.settled.lock().await;
        *settled = None;
        migrate::clear_license(&self.store).map_err(message)?;
        *settled = Some(LicenseView::NeedsActivation { offer: None });
        Ok(())
    }

    pub fn provider(&self, provider: ProviderId) -> Result<ProviderView, String> {
        match migrate::migrate_provider(&self.store, provider).map_err(message)? {
            ProviderProbe::Ready | ProviderProbe::Adopted => Ok(ProviderView::Present),
            ProviderProbe::NeedsPaste => Ok(ProviderView::NeedsPaste),
            ProviderProbe::Absent => Ok(ProviderView::Absent),
        }
    }

    pub fn set_provider(&self, provider: ProviderId, key: &str) -> Result<ProviderView, String> {
        migrate::provider_set(&self.store, provider, key).map_err(message)?;
        Ok(ProviderView::Present)
    }

    pub fn clear_provider(&self, provider: ProviderId) -> Result<ProviderView, String> {
        migrate::provider_clear(&self.store, provider).map_err(message)?;
        Ok(ProviderView::Absent)
    }

    pub fn provider_secret(&self, provider: ProviderId) -> Result<Option<String>, String> {
        self.store
            .get(migrate::SERVICE, provider.account(), Interaction::Silent)
            .map(|secret| secret.map(|secret| secret.expose().to_string()))
            .map_err(|err| message(err.into()))
    }

    pub async fn require(&self) -> Result<(), String> {
        match self.view().await {
            LicenseView::Licensed { .. } => Ok(()),
            LicenseView::Locked { message } | LicenseView::Retry { message } => Err(message),
            LicenseView::NeedsActivation { .. } => Err(LicenseError::EmptyKey.user_message()),
        }
    }

    #[cfg(test)]
    async fn seed_licensed(&self) {
        *self.settled.lock().await = Some(LicenseView::Licensed {
            grace: false,
            key: "LIC1…wxyz".into(),
            device: "This computer · 00000000".into(),
        });
    }
}

struct Checked {
    view: LicenseView,
    settled: bool,
}

impl Checked {
    fn settle(self, slot: &mut Option<LicenseView>) -> LicenseView {
        *slot = self.settled.then(|| self.view.clone());
        self.view
    }
}

async fn evaluate(
    store: &impl CredentialStore,
    validator_url: &str,
    interaction: Interaction,
) -> Checked {
    match migrate::migrate(store) {
        Ok(probe) => match view_from_probe(probe) {
            Some(view) => Checked {
                view,
                settled: true,
            },
            None => ensure_view(store, validator_url, interaction).await,
        },
        Err(err) => classify(err),
    }
}

async fn ensure_view(
    store: &impl CredentialStore,
    validator_url: &str,
    interaction: Interaction,
) -> Checked {
    classify_result(migrate::ensure_licensed(store, validator_url, interaction).await)
}

fn licensed_view(key: &str, grace: bool) -> LicenseView {
    LicenseView::Licensed {
        grace,
        key: mask_key(key),
        device: spiral_license::device_label(),
    }
}

fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() < 12 {
        return "Key on file".into();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}…{tail}")
}

fn classify_result(result: Result<Ensured, LicenseError>) -> Checked {
    match result {
        Ok(ensured) => Checked {
            view: licensed_view(&ensured.key, ensured.grace),
            settled: true,
        },
        Err(err) => classify(err),
    }
}

fn classify(err: LicenseError) -> Checked {
    match err {
        LicenseError::InvalidKey | LicenseError::EmptyKey => Checked {
            view: LicenseView::NeedsActivation { offer: None },
            settled: true,
        },
        LicenseError::Network(_)
        | LicenseError::Keychain(_)
        | LicenseError::NeedsInteraction
        | LicenseError::Denied => Checked {
            view: LicenseView::Retry {
                message: err.user_message(),
            },
            settled: false,
        },
        err => Checked {
            view: LicenseView::Locked {
                message: err.user_message(),
            },
            settled: true,
        },
    }
}

fn message(err: LicenseError) -> String {
    err.user_message()
}

fn validator_url() -> String {
    std::env::var("SPIRAL_LICENSE_URL")
        .unwrap_or_else(|_| spiral_license::DEFAULT_VALIDATOR_URL.to_string())
}

pub async fn require(app: &tauri::AppHandle) -> Result<(), String> {
    app.state::<LicenseGate>().require().await
}

#[tauri::command]
pub async fn license_view(gate: tauri::State<'_, LicenseGate>) -> Result<LicenseView, String> {
    Ok(gate.view().await)
}

#[tauri::command]
pub async fn license_retry(app: tauri::AppHandle) -> Result<LicenseView, String> {
    spawn_vault(move || Ok(block_on(app.state::<LicenseGate>().retry()))).await
}

#[tauri::command]
pub async fn license_use_legacy(
    app: tauri::AppHandle,
    legacy: LegacyApp,
) -> Result<LicenseView, String> {
    spawn_vault(move || block_on(app.state::<LicenseGate>().use_legacy(legacy))).await
}

#[tauri::command]
pub async fn license_activate(app: tauri::AppHandle, key: String) -> Result<(), String> {
    spawn_vault(move || block_on(app.state::<LicenseGate>().activate(&key))).await
}

#[tauri::command]
pub async fn license_request_code(email: String) -> Result<(), String> {
    spiral_license::request_code(&email, &validator_url())
        .await
        .map_err(message)
}

#[tauri::command]
pub async fn license_activate_email(
    app: tauri::AppHandle,
    email: String,
    code: String,
) -> Result<(), String> {
    spawn_vault(move || block_on(app.state::<LicenseGate>().activate_email(&email, &code))).await
}

#[tauri::command]
pub async fn license_clear(app: tauri::AppHandle) -> Result<(), String> {
    spawn_vault(move || block_on(app.state::<LicenseGate>().clear())).await
}

#[tauri::command]
pub async fn provider_view(
    app: tauri::AppHandle,
    provider: ProviderId,
) -> Result<ProviderView, String> {
    spawn_vault(move || app.state::<LicenseGate>().provider(provider)).await
}

#[tauri::command]
pub async fn provider_set(
    app: tauri::AppHandle,
    provider: ProviderId,
    key: String,
) -> Result<ProviderView, String> {
    spawn_vault(move || app.state::<LicenseGate>().set_provider(provider, &key)).await
}

#[tauri::command]
pub async fn provider_clear(
    app: tauri::AppHandle,
    provider: ProviderId,
) -> Result<ProviderView, String> {
    spawn_vault(move || app.state::<LicenseGate>().clear_provider(provider)).await
}

/// A keychain prompt blocks its thread until the user answers.
async fn spawn_vault<T>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String>
where
    T: Send + 'static,
{
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|_| "Spiral could not reach this machine's keychain.".to_string())?
}

#[cfg(test)]
mod tests {
    use spiral_license::migrate::{Ensured, LegacyApp, ProviderId};
    use spiral_license::vault::{Access, MemoryStore};

    use super::*;

    #[test]
    fn a_permissive_resume_item_stays_an_offer_without_a_secret_read() {
        let store = MemoryStore::new();
        store.insert(
            LegacyApp::Resume.service(),
            "license",
            "resume-secret",
            Access::Open,
        );
        let probe = migrate::migrate(&store).unwrap();
        assert_eq!(
            view_from_probe(probe),
            Some(LicenseView::NeedsActivation {
                offer: Some(LegacyApp::Resume),
            })
        );
        assert_eq!(store.secret_gets(LegacyApp::Resume.service()), 0);
        assert_eq!(store.user_gets(), 0);
        assert_eq!(store.delete_count(), 0);
    }

    #[test]
    fn a_network_failure_can_be_retried_and_a_revoked_key_stays_locked() {
        let retry = classify(LicenseError::Network("down".into()));
        assert!(!retry.settled);
        assert!(matches!(retry.view, LicenseView::Retry { .. }));
        assert!(matches!(
            classify(LicenseError::Keychain("locked".into())).view,
            LicenseView::Retry { .. }
        ));
        assert!(!classify(LicenseError::Denied).settled);
        assert!(!classify(LicenseError::NeedsInteraction).settled);
        let locked = classify(LicenseError::NoAccess);
        assert!(locked.settled);
        assert!(matches!(locked.view, LicenseView::Locked { .. }));
        let moved = classify(LicenseError::DeviceMismatch);
        assert!(moved.settled);
        assert!(matches!(moved.view, LicenseView::Locked { .. }));
        let json = serde_json::to_string(&retry.view).unwrap();
        assert!(json.contains("\"kind\":\"retry\""));
    }

    #[test]
    fn a_licensed_view_names_this_computer_and_hides_the_key() {
        let secret = "LIC1.do-not-print-this-middle.wxyz";
        let checked = classify_result(Ok(Ensured {
            grace: false,
            key: secret.into(),
        }));
        let LicenseView::Licensed { grace, key, device } = checked.view.clone() else {
            panic!("expected a licensed view");
        };
        assert!(checked.settled);
        assert!(!grace);
        assert_eq!(key, "LIC1…wxyz");
        let short = device
            .strip_prefix("This computer · ")
            .expect("device label");
        assert_eq!(short.len(), 8);
        assert!(short.chars().all(|c| c.is_ascii_hexdigit()));
        let json = serde_json::to_string(&checked.view).unwrap();
        assert!(json.contains("\"kind\":\"licensed\""));

        let short_json = serde_json::to_string(&licensed_view("short", true)).unwrap();
        assert!(short_json.contains("Key on file"));
        assert!(!short_json.contains("short"));
    }

    #[test]
    fn provider_set_returns_presence_and_hides_the_secret() {
        let gate = LicenseGate::new(MemoryStore::new());
        let view = gate
            .set_provider(ProviderId::Anthropic, "sk-ant-do-not-leak")
            .unwrap();
        assert_eq!(view, ProviderView::Present);
        assert_eq!(
            serde_json::to_string(&view).unwrap(),
            r#"{"kind":"present"}"#
        );
        gate.set_provider(ProviderId::Anthropic, "  ").unwrap_err();
        assert_eq!(
            gate.provider(ProviderId::Anthropic).unwrap(),
            ProviderView::Present
        );
        assert_eq!(
            gate.clear_provider(ProviderId::Anthropic).unwrap(),
            ProviderView::Absent
        );
        assert_eq!(
            serde_json::to_string(&ProviderView::NeedsPaste).unwrap(),
            r#"{"kind":"needsPaste"}"#
        );
    }

    #[test]
    fn the_engine_answer_carries_the_secret_and_the_view_does_not() {
        let gate = LicenseGate::new(MemoryStore::new());
        gate.set_provider(ProviderId::Anthropic, "sk-test-secret")
            .unwrap();
        let view = gate.provider(ProviderId::Anthropic).unwrap();
        assert_eq!(
            serde_json::to_string(&view).unwrap(),
            r#"{"kind":"present"}"#
        );
        let key = gate.provider_secret(ProviderId::Anthropic).unwrap();
        assert_eq!(key.as_deref(), Some("sk-test-secret"));
        let answer = resume_proto::Answer::ProviderKey { key };
        assert!(!format!("{answer:?}").contains("sk-test-secret"));
    }

    #[tokio::test]
    async fn the_gate_keeps_a_resume_key_as_an_offer() {
        let store = MemoryStore::new();
        store.insert(
            LegacyApp::Resume.service(),
            "license",
            "resume-secret",
            Access::Open,
        );
        let gate = LicenseGate::new(store);
        let view = gate.view().await;
        assert_eq!(
            view,
            LicenseView::NeedsActivation {
                offer: Some(LegacyApp::Resume),
            }
        );
    }

    fn stored_license(key: &str, access: Access) -> LicenseGate<MemoryStore> {
        let store = MemoryStore::new();
        store.insert(migrate::SERVICE, migrate::LICENSE_ACCOUNT, key, access);
        LicenseGate::new(store)
    }

    #[tokio::test]
    async fn try_again_lets_macos_ask_for_a_locked_license() {
        // The stored key fails the offline check, so reading it ends in activation.
        let gate = stored_license("LIC1.here", Access::Locked);
        assert!(matches!(gate.view().await, LicenseView::Retry { .. }));
        assert_eq!(gate.store.user_gets(), 0);
        assert_eq!(
            gate.retry().await,
            LicenseView::NeedsActivation { offer: None }
        );
    }

    #[tokio::test]
    async fn a_stored_mem_key_opens_the_activation_screen() {
        let gate = stored_license("mem_buyer", Access::Open);
        let activation = LicenseView::NeedsActivation { offer: None };
        assert_eq!(gate.view().await, activation);
        assert_eq!(gate.retry().await, activation);
        assert_eq!(gate.view().await, activation);
        assert!(gate.require().await.is_err());
    }

    #[tokio::test]
    async fn a_partial_clear_does_not_leave_the_gate_licensed() {
        let store = MemoryStore::new();
        store.insert(
            migrate::SERVICE,
            migrate::LICENSE_ACCOUNT,
            "LIC1.here",
            Access::Open,
        );
        store.insert(
            migrate::SERVICE,
            migrate::STATUS_ACCOUNT,
            "status-doc",
            Access::Open,
        );
        store.lock_delete(migrate::SERVICE, migrate::STATUS_ACCOUNT);
        store.insert(
            LegacyApp::Wallpaper.service(),
            migrate::LICENSE_ACCOUNT,
            "wall-secret",
            Access::Open,
        );
        let gate = LicenseGate::new(store);
        gate.seed_licensed().await;
        let err = gate.clear().await.unwrap_err();
        assert_eq!(err, LicenseError::NeedsInteraction.user_message());
        assert_eq!(
            gate.view().await,
            LicenseView::NeedsActivation { offer: None }
        );
    }

    #[test]
    fn a_ready_probe_does_not_open_the_offer() {
        assert_eq!(view_from_probe(Probe::Ready), None);
        assert_eq!(view_from_probe(Probe::Adopted(LegacyApp::Wallpaper)), None);
        assert_eq!(
            view_from_probe(Probe::Nothing),
            Some(LicenseView::NeedsActivation { offer: None })
        );
    }
}
