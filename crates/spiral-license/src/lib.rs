//! License gate for Spiral.
//!
//! Keys are signed (`LIC1.<payload>.<sig>`,
//! Ed25519) by Spiral's licensing Worker, so a launch verifies offline against the
//! public keys below. The online check (refunds, revocations, device limit) runs on
//! activation and then about once a week, with a 30-day grace when the server cannot
//! be reached. The signing key never ships in an app.

use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[cfg(target_os = "macos")]
pub mod macos;
pub mod migrate;
pub mod vault;
#[cfg(target_os = "windows")]
pub mod windows;

/// Licensing Worker. Override at run time with `SPIRAL_LICENSE_URL` (full URL including `/activate`).
pub const DEFAULT_VALIDATOR_URL: &str = "https://licensing.cohencool.workers.dev/activate";

/// The app id Spiral licenses are sold under.
pub const LICENSE_APP_ID: &str = "spiral";

pub(crate) const RECHECK_SECS: u64 = 7 * 24 * 60 * 60;
pub(crate) const GRACE_SECS: u64 = 30 * 24 * 60 * 60;

/// Public keys that sign license keys, by kid. Same set as the Swift LicenseKit.
const PRODUCTION_KEYS: &[(&str, &str)] = &[("k1", "kuCXGSc9gcqvCGvRT7ggcpVi1LaEB5o5pg2Z1xyV528=")];
/// Debug builds also trust the local `wrangler dev` key (licensing/scripts/keygen.mjs dev).
#[cfg(debug_assertions)]
const DEV_KEYS: &[(&str, &str)] = &[("dev", "EcUKGHuyX1qA/dYwuaCfFE/zmydB9oqqdzk7g7iwYUw=")];
#[cfg(not(debug_assertions))]
const DEV_KEYS: &[(&str, &str)] = &[];

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct KeyPayload {
    pub v: u8,
    pub kid: String,
    pub app: String,
    pub lid: String,
    pub eh: String,
    pub iat: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedStatus {
    key_hash: String,
    validated_at: u64,
}

#[derive(Debug, Deserialize)]
struct ActivateResponse {
    ok: bool,
    key: Option<String>,
    error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseError {
    EmptyKey,
    Keychain(String),
    Network(String),
    InvalidKey,
    NoAccess,
    DeviceMismatch,
    InvalidEmail,
    InvalidCode,
    RateLimited,
    NeedsInteraction,
    Denied,
    ProviderKeyEmpty,
    Other(String),
}

impl LicenseError {
    pub fn user_message(&self) -> String {
        match self {
            Self::EmptyKey => "Paste the license key from your purchase email.".into(),
            Self::Keychain(e) => format!("Could not reach this machine's keychain: {e}."),
            Self::Network(_) => {
                "Could not reach the license server. Check the network and try again.".into()
            }
            Self::InvalidKey => {
                "That license key is not valid. Copy it again from your purchase email.".into()
            }
            Self::NoAccess => {
                "That key is no longer active (refunded or revoked). Reply to your receipt email for help.".into()
            }
            Self::DeviceMismatch => {
                "This key is active on too many computers. Reply to your receipt email to move it.".into()
            }
            Self::InvalidEmail => "Enter the email you paid with.".into(),
            Self::InvalidCode => "That code is wrong or has expired.".into(),
            Self::RateLimited => "Too many tries. Wait a few minutes and try again.".into(),
            Self::NeedsInteraction => "macOS will ask to let Spiral read it.".into(),
            Self::Denied => "Spiral could not read that key. Use email instead.".into(),
            Self::ProviderKeyEmpty => "That key is empty. Paste it again.".into(),
            Self::Other(e) => e.clone(),
        }
    }
}

fn trusted_keys() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    PRODUCTION_KEYS.iter().chain(DEV_KEYS.iter())
}

/// Strict base64url: canonical spelling only, so one key has one text form.
fn b64url_decode(text: &str) -> Option<Vec<u8>> {
    let bytes = URL_SAFE_NO_PAD.decode(text).ok()?;
    (URL_SAFE_NO_PAD.encode(&bytes) == text).then_some(bytes)
}

/// Trimmed and lowercased; a basic shape check only, the server decides the rest.
fn normalize_email(raw: &str) -> Result<String, LicenseError> {
    let email = raw.trim().to_lowercase();
    let valid = email.len() <= 254
        && !email.chars().any(char::is_whitespace)
        && email.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && !domain.contains('@')
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
        });
    if valid {
        Ok(email)
    } else {
        Err(LicenseError::InvalidEmail)
    }
}

/// Codes arrive typed or pasted: drop whitespace, then require exactly six digits.
fn normalize_code(raw: &str) -> Result<String, LicenseError> {
    let code: String = raw.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
        Ok(code)
    } else {
        Err(LicenseError::InvalidCode)
    }
}

/// `…/activate` becomes `…/activate/request` and `…/activate/verify`.
fn email_endpoint(validator_url: &str, step: &str) -> String {
    format!("{}/{step}", validator_url.trim_end_matches('/'))
}

/// Keys arrive pasted from email: drop every whitespace character.
pub fn normalize_key(raw: &str) -> String {
    raw.chars().filter(|c| !c.is_whitespace()).collect()
}

/// Offline check: format, known kid, signature, app.
pub fn verify_key(raw: &str) -> Result<KeyPayload, LicenseError> {
    verify_key_with(raw, trusted_keys().copied())
}

fn verify_key_with<'a>(
    raw: &str,
    keys: impl IntoIterator<Item = (&'a str, &'a str)>,
) -> Result<KeyPayload, LicenseError> {
    let key = normalize_key(raw);
    let parts: Vec<&str> = key.split('.').collect();
    if parts.len() != 3 || parts[0] != "LIC1" {
        return Err(LicenseError::InvalidKey);
    }
    let payload_bytes = b64url_decode(parts[1]).ok_or(LicenseError::InvalidKey)?;
    let sig_bytes: [u8; 64] = b64url_decode(parts[2])
        .and_then(|b| b.try_into().ok())
        .ok_or(LicenseError::InvalidKey)?;
    let payload: KeyPayload =
        serde_json::from_slice(&payload_bytes).map_err(|_| LicenseError::InvalidKey)?;
    if payload.v != 1 {
        return Err(LicenseError::InvalidKey);
    }
    let public = keys
        .into_iter()
        .find(|(kid, _)| *kid == payload.kid)
        .and_then(|(_, b64)| STANDARD.decode(b64).ok())
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .and_then(|b| VerifyingKey::from_bytes(&b).ok())
        .ok_or(LicenseError::InvalidKey)?;
    let message = format!("{}.{}", parts[0], parts[1]);
    public
        .verify_strict(message.as_bytes(), &Signature::from_bytes(&sig_bytes))
        .map_err(|_| LicenseError::InvalidKey)?;
    if payload.app != LICENSE_APP_ID {
        return Err(LicenseError::InvalidKey);
    }
    Ok(payload)
}

pub(crate) fn hash_hex(value: &str) -> String {
    hex::encode(Sha256::digest(value.as_bytes()))
}

pub(crate) fn status_document(key: &str) -> Result<String, LicenseError> {
    let status = CachedStatus {
        key_hash: hash_hex(key),
        validated_at: now_secs(),
    };
    serde_json::to_string(&status).map_err(|err| LicenseError::Other(err.to_string()))
}

pub(crate) fn status_binds(raw: &str, key: &str) -> bool {
    status_age(raw, key, 0).is_some()
}

/// A check dated in the future means the clock moved back: due again now, grace still open.
pub(crate) fn status_age(raw: &str, key: &str, now: u64) -> Option<u64> {
    let status: CachedStatus = serde_json::from_str(raw).ok()?;
    (status.key_hash == hash_hex(key))
        .then(|| now.checked_sub(status.validated_at).unwrap_or(RECHECK_SECS))
}

pub(crate) fn accept_key(raw: &str) -> Result<(), LicenseError> {
    #[cfg(test)]
    if let Some(hook) = VERIFY_HOOK.with(|cell| cell.get()) {
        return hook(raw);
    }
    verify_key(raw).map(|_| ())
}

#[cfg(test)]
type VerifyHook = fn(&str) -> Result<(), LicenseError>;

#[cfg(test)]
thread_local! {
    static VERIFY_HOOK: std::cell::Cell<Option<VerifyHook>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn set_verify_hook(hook: Option<VerifyHook>) {
    VERIFY_HOOK.with(|cell| cell.set(hook));
}

pub(crate) fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Stable-enough machine id. Not a secret; only its SHA-256 leaves the machine.
pub fn machine_id() -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
        {
            let text = String::from_utf8_lossy(&output.stdout);
            for line in text.lines() {
                if let Some(rest) = line.split("IOPlatformUUID").nth(1) {
                    let id = rest
                        .chars()
                        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
                        .collect::<String>();
                    if !id.is_empty() {
                        return id;
                    }
                }
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        if let Ok(output) = std::process::Command::new("powershell")
            .creation_flags(CREATE_NO_WINDOW)
            .args([
                "-NoProfile",
                "-Command",
                "(Get-CimInstance Win32_ComputerSystemProduct).UUID",
            ])
            .output()
        {
            let id = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !id.is_empty() {
                return id;
            }
        }
    }

    // Last resort — still binds the key to this user+host pair.
    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "unknown-host".into());
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "unknown-user".into());
    hash_hex(&format!("{host}:{user}"))
}

/// What the server sees and counts devices by, so an install's hash must never change.
pub(crate) fn device_id() -> String {
    hash_hex(&machine_id())
}

pub fn device_label() -> String {
    let short: String = device_id().chars().take(8).collect();
    format!("This computer · {short}")
}

fn http_client() -> Result<reqwest::Client, LicenseError> {
    reqwest::Client::builder()
        .user_agent(concat!("SpiralLicense/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| LicenseError::Network(e.to_string()))
}

/// A definite "no" fails closed; outages are `Network` so the grace window applies.
fn classify_validator(
    ok: bool,
    http_success: bool,
    http_server_error: bool,
    http_429: bool,
    error: Option<&str>,
) -> Result<(), LicenseError> {
    if ok && http_success {
        return Ok(());
    }
    let code = error.unwrap_or("unknown");
    match code {
        "invalid_key" | "wrong_app" => Err(LicenseError::InvalidKey),
        "refunded" | "revoked" | "disputed" | "expired" => Err(LicenseError::NoAccess),
        "device_limit" => Err(LicenseError::DeviceMismatch),
        "rate_limited" | "server_error" => Err(LicenseError::Network(code.into())),
        other if http_server_error || http_429 => Err(LicenseError::Network(other.into())),
        other => Err(LicenseError::Other(format!(
            "License check failed ({other})."
        ))),
    }
}

/// Email unlock, step 1: ask the server to email a code. The server answers the
/// same whether or not the email bought a license.
pub async fn request_code(email: &str, validator_url: &str) -> Result<(), LicenseError> {
    let email = normalize_email(email)?;
    post_email_step(
        &email_endpoint(validator_url, "request"),
        serde_json::json!({ "app": LICENSE_APP_ID, "email": email }),
    )
    .await
    .map(|_| ())
}

/// Email unlock, step 2: trade the emailed code for the signed key.
pub(crate) async fn signed_key_for_code(
    email: &str,
    code: &str,
    validator_url: &str,
) -> Result<String, LicenseError> {
    let email = normalize_email(email)?;
    let code = normalize_code(code)?;
    let body = post_email_step(
        &email_endpoint(validator_url, "verify"),
        serde_json::json!({
            "app": LICENSE_APP_ID,
            "email": email,
            "code": code,
            "device_id": device_id(),
        }),
    )
    .await?;
    let signed = body
        .key
        .ok_or_else(|| LicenseError::Network("server returned no key".into()))?;
    accept_key(&signed)?;
    Ok(signed)
}

/// Like `classify_validator`, plus the email-step verdicts. A rate limit is a
/// message to wait here, not an outage.
fn classify_email_step(
    ok: bool,
    http_success: bool,
    http_server_error: bool,
    error: Option<&str>,
) -> Result<(), LicenseError> {
    match error {
        Some("invalid_code") => Err(LicenseError::InvalidCode),
        Some("rate_limited") => Err(LicenseError::RateLimited),
        _ => classify_validator(ok, http_success, http_server_error, false, error),
    }
}

async fn post_email_step(
    url: &str,
    payload: serde_json::Value,
) -> Result<ActivateResponse, LicenseError> {
    let res = http_client()?
        .post(url)
        .json(&payload)
        .send()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;
    let status = res.status();
    // Checked before the body: a 429 from the edge may not be JSON.
    if status.as_u16() == 429 {
        return Err(LicenseError::RateLimited);
    }
    let body: ActivateResponse = res
        .json()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;
    classify_email_step(
        body.ok,
        status.is_success(),
        status.is_server_error(),
        body.error.as_deref(),
    )?;
    Ok(body)
}

/// What a launch decides, given the stored key's offline check and its last online check.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Launch {
    Licensed,
    CheckOnline,
}

pub(crate) fn launch_step(
    offline: Result<(), LicenseError>,
    age: Option<u64>,
) -> Result<Launch, LicenseError> {
    offline?;
    match age {
        Some(age) if age < RECHECK_SECS => Ok(Launch::Licensed),
        _ => Ok(Launch::CheckOnline),
    }
}

/// POST { key, app, device } and return the signed key the server holds for it.
pub(crate) async fn validate_online(
    key: &str,
    device: &str,
    validator_url: &str,
) -> Result<String, LicenseError> {
    let client = http_client()?;
    let res = client
        .post(validator_url)
        .json(&serde_json::json!({ "key": key, "app": LICENSE_APP_ID, "device": device }))
        .send()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;

    let status = res.status();
    let body: ActivateResponse = res
        .json()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;

    classify_validator(
        body.ok,
        status.is_success(),
        status.is_server_error(),
        status.as_u16() == 429,
        body.error.as_deref(),
    )?;
    body.key
        .ok_or_else(|| LicenseError::Network("server returned no key".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate::tests::serve;

    // Signed by the licensing Worker's own code (licensing/scripts/test-vector.ts),
    // published test seed. The Swift and TypeScript tests verify the same string.
    const VECTOR_PUB: &str = "ebVWLo/mVPlAeLES6KmLp5AfhTrmlb7X4OORC60ElmQ=";
    const VECTOR_KEY: &str = "LIC1.eyJ2IjoxLCJraWQiOiJ2ZWMiLCJhcHAiOiJlbWJlciIsImxpZCI6ImxpY192ZWN0b3IwMDAwMDAwMDAwMDAwMDAwIiwiZWgiOiIwMTIzNDU2Nzg5YWJjZGVmIiwiaWF0IjoxNzYwMDAwMDAwfQ.h7YNrLu-98RX1PMmGmK1V4LmY7kvE6iQTFDhsDZFB3W84dSBjI_KyPkm63joPL1It510ZBTHPE5YV13X3rkdCg";

    struct Signer(ed25519_dalek::SigningKey);

    impl Signer {
        fn new(seed: u8) -> Self {
            Self(ed25519_dalek::SigningKey::from_bytes(&[seed; 32]))
        }
        fn public_b64(&self) -> String {
            STANDARD.encode(self.0.verifying_key().to_bytes())
        }
        fn key(&self, kid: &str, app: &str) -> String {
            use ed25519_dalek::Signer as _;
            let json =
                format!(r#"{{"v":1,"kid":"{kid}","app":"{app}","lid":"lic_t","eh":"0","iat":1}}"#);
            let body = format!("LIC1.{}", URL_SAFE_NO_PAD.encode(json));
            let sig = self.0.sign(body.as_bytes());
            format!("{body}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
        }
    }

    #[test]
    fn verifies_the_worker_signed_vector_but_only_for_its_app() {
        // The vector is an Ember key: right signature, wrong app for Spiral.
        assert_eq!(
            verify_key_with(VECTOR_KEY, [("vec", VECTOR_PUB)]),
            Err(LicenseError::InvalidKey)
        );
        let s = Signer::new(7);
        let pubkey = s.public_b64();
        let good = s.key("t1", "spiral");
        let payload = verify_key_with(&good, [("t1", pubkey.as_str())]).unwrap();
        assert_eq!(payload.app, "spiral");
        assert_eq!(payload.lid, "lic_t");
    }

    #[test]
    fn vector_signature_checks_out_with_its_payload() {
        // Re-sign the vector's payload check without the app gate: signature bytes must verify.
        let parts: Vec<&str> = VECTOR_KEY.split('.').collect();
        let key =
            VerifyingKey::from_bytes(&STANDARD.decode(VECTOR_PUB).unwrap().try_into().unwrap())
                .unwrap();
        let sig: [u8; 64] = b64url_decode(parts[2]).unwrap().try_into().unwrap();
        assert!(key
            .verify_strict(
                format!("LIC1.{}", parts[1]).as_bytes(),
                &Signature::from_bytes(&sig)
            )
            .is_ok());
    }

    #[test]
    fn rejects_forgeries() {
        let s = Signer::new(7);
        let pubkey = s.public_b64();
        let keys = [("t1", pubkey.as_str())];
        let good = s.key("t1", "spiral");
        // Wrong signer under a trusted kid, unknown kid, wrong app.
        assert!(verify_key_with(&Signer::new(8).key("t1", "spiral"), keys).is_err());
        assert!(verify_key_with(&s.key("zz", "spiral"), keys).is_err());
        assert!(verify_key_with(&s.key("t1", "ember"), keys).is_err());
        // Every single-character change.
        let alphabet: Vec<char> =
            "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
                .chars()
                .collect();
        let chars: Vec<char> = good.chars().collect();
        for i in (5..chars.len()).step_by(2) {
            if chars[i] == '.' {
                continue;
            }
            let mut m = chars.clone();
            let at = alphabet.iter().position(|c| *c == m[i]).unwrap();
            m[i] = alphabet[(at + 7) % alphabet.len()];
            let mutated: String = m.into_iter().collect();
            assert!(verify_key_with(&mutated, keys).is_err(), "position {i}");
        }
        // Malformed.
        for bad in ["", "LIC1", "mem_abc", "LIC2.a.b", "LIC1.a.b.c", "LIC1.!!.x"] {
            assert!(verify_key_with(bad, keys).is_err(), "{bad}");
        }
        // Wrapped by an email client: still fine.
        let wrapped = format!(" {}\n{} ", &good[..40], &good[40..]);
        assert!(verify_key_with(&wrapped, keys).is_ok());
    }

    #[test]
    fn release_builds_trust_production_keys() {
        assert!(!PRODUCTION_KEYS.is_empty());
        assert!(PRODUCTION_KEYS.iter().all(|(kid, _)| *kid != "dev"));
        for (_, b64) in trusted_keys() {
            assert_eq!(STANDARD.decode(b64).unwrap().len(), 32);
        }
    }

    #[test]
    fn hash_hex_is_deterministic() {
        assert_eq!(
            hash_hex("spiral"),
            "0f0e99f465a65c3cb8a7514fa35714553fc70d91c948679dc7a91fb3d79e6a06"
        );
    }

    #[test]
    fn classify_validator_fails_closed_on_verdicts() {
        for (code, want) in [
            ("invalid_key", LicenseError::InvalidKey),
            ("wrong_app", LicenseError::InvalidKey),
            ("refunded", LicenseError::NoAccess),
            ("revoked", LicenseError::NoAccess),
            ("disputed", LicenseError::NoAccess),
            ("device_limit", LicenseError::DeviceMismatch),
        ] {
            assert_eq!(
                classify_validator(false, false, false, false, Some(code)),
                Err(want)
            );
        }
    }

    #[test]
    fn classify_validator_treats_outages_as_network() {
        assert!(matches!(
            classify_validator(false, false, true, false, Some("server_error")),
            Err(LicenseError::Network(_))
        ));
        assert!(matches!(
            classify_validator(false, false, false, true, Some("rate_limited")),
            Err(LicenseError::Network(_))
        ));
        assert!(matches!(
            classify_validator(false, false, true, false, Some("unknown")),
            Err(LicenseError::Network(_))
        ));
        assert_eq!(classify_validator(true, true, false, false, None), Ok(()));
    }

    #[test]
    fn launch_is_offline_inside_the_recheck_window() {
        assert_eq!(launch_step(Ok(()), Some(0)), Ok(Launch::Licensed));
        assert_eq!(
            launch_step(Ok(()), Some(RECHECK_SECS - 1)),
            Ok(Launch::Licensed)
        );
        assert_eq!(
            launch_step(Ok(()), Some(RECHECK_SECS)),
            Ok(Launch::CheckOnline)
        );
        assert_eq!(launch_step(Ok(()), None), Ok(Launch::CheckOnline));
        assert_eq!(
            launch_step(Err(LicenseError::InvalidKey), Some(0)),
            Err(LicenseError::InvalidKey)
        );
    }

    #[tokio::test]
    async fn validate_online_refuses_a_refunded_key() {
        let (url, _) = serve(403, r#"{"ok":false,"error":"refunded"}"#);
        let err = validate_online("LIC1.x.y", "dev", &url).await.unwrap_err();
        assert_eq!(err, LicenseError::NoAccess);
    }

    #[tokio::test]
    async fn validate_online_treats_server_outage_as_network() {
        let (url, _) = serve(500, r#"{"error":"server_error"}"#);
        let err = validate_online("LIC1.x.y", "dev", &url).await.unwrap_err();
        assert!(matches!(err, LicenseError::Network(_)));
    }

    #[tokio::test]
    async fn validate_online_returns_the_signed_key() {
        let (url, _) = serve(200, r#"{"ok":true,"status":"active","key":"LIC1.a.b"}"#);
        assert_eq!(
            validate_online("LIC1.x.y", "dev", &url).await.unwrap(),
            "LIC1.a.b"
        );
    }

    #[test]
    fn email_endpoints_extend_the_validator_url() {
        let base = "https://licensing.example/activate";
        assert_eq!(
            email_endpoint(base, "request"),
            "https://licensing.example/activate/request"
        );
        assert_eq!(
            email_endpoint(base, "verify"),
            "https://licensing.example/activate/verify"
        );
        assert_eq!(
            email_endpoint("http://localhost:8787/activate/", "verify"),
            "http://localhost:8787/activate/verify"
        );
    }

    #[test]
    fn normalizes_and_checks_emails() {
        assert_eq!(
            normalize_email("  Buyer@Example.COM \n").unwrap(),
            "buyer@example.com"
        );
        assert_eq!(
            normalize_email("a.b+c@mail.co.uk").unwrap(),
            "a.b+c@mail.co.uk"
        );
        for bad in [
            "",
            "   ",
            "buyer",
            "@example.com",
            "buyer@",
            "buyer@example",
            "a@b@c.com",
            "a b@c.com",
            "a@.com",
            "a@com.",
        ] {
            assert_eq!(
                normalize_email(bad),
                Err(LicenseError::InvalidEmail),
                "{bad}"
            );
        }
        let long = format!("{}@x.io", "a".repeat(250));
        assert_eq!(normalize_email(&long), Err(LicenseError::InvalidEmail));
    }

    #[test]
    fn normalizes_and_checks_codes() {
        assert_eq!(normalize_code("123456").unwrap(), "123456");
        assert_eq!(normalize_code(" 123 456\n").unwrap(), "123456");
        for bad in ["", "12345", "1234567", "12345a", "１２３４５６", "12-456"] {
            assert_eq!(normalize_code(bad), Err(LicenseError::InvalidCode), "{bad}");
        }
    }

    #[test]
    fn classify_email_step_maps_code_and_rate_limit_verdicts() {
        assert_eq!(classify_email_step(true, true, false, None), Ok(()));
        assert_eq!(
            classify_email_step(false, false, false, Some("invalid_code")),
            Err(LicenseError::InvalidCode)
        );
        assert_eq!(
            classify_email_step(false, false, false, Some("rate_limited")),
            Err(LicenseError::RateLimited)
        );
        for (code, want) in [
            ("refunded", LicenseError::NoAccess),
            ("disputed", LicenseError::NoAccess),
            ("revoked", LicenseError::NoAccess),
            ("device_limit", LicenseError::DeviceMismatch),
        ] {
            assert_eq!(
                classify_email_step(false, false, false, Some(code)),
                Err(want)
            );
        }
        assert!(matches!(
            classify_email_step(false, false, false, Some("bad_request")),
            Err(LicenseError::Other(_))
        ));
        assert!(matches!(
            classify_email_step(false, false, true, Some("server_error")),
            Err(LicenseError::Network(_))
        ));
    }

    #[tokio::test]
    async fn bad_email_or_code_never_reaches_the_network() {
        // Nothing listens on port 9: a network call would surface as Network.
        let url = "http://127.0.0.1:9/activate";
        assert_eq!(
            request_code("nope", url).await,
            Err(LicenseError::InvalidEmail)
        );
        assert_eq!(
            signed_key_for_code("nope", "123456", url).await,
            Err(LicenseError::InvalidEmail)
        );
        assert_eq!(
            signed_key_for_code("a@b.co", "12345", url).await,
            Err(LicenseError::InvalidCode)
        );
    }

    #[tokio::test]
    async fn request_code_accepts_the_neutral_reply() {
        let (url, _) = serve(
            200,
            r#"{"ok":true,"message":"If that email bought this app, a code is on its way."}"#,
        );
        assert_eq!(request_code("Buyer@Example.com", &url).await, Ok(()));
    }

    #[tokio::test]
    async fn request_code_reports_rate_limits() {
        let (url, _) = serve(429, r#"{"ok":false,"error":"rate_limited"}"#);
        assert_eq!(
            request_code("a@b.co", &url).await,
            Err(LicenseError::RateLimited)
        );
    }

    #[tokio::test]
    async fn signed_key_for_code_refuses_a_wrong_code() {
        let (url, _) = serve(400, r#"{"ok":false,"error":"invalid_code"}"#);
        assert_eq!(
            signed_key_for_code("a@b.co", "123456", &url).await,
            Err(LicenseError::InvalidCode)
        );
    }

    #[tokio::test]
    async fn signed_key_for_code_rejects_an_unsigned_key() {
        let (url, _) = serve(200, r#"{"ok":true,"status":"active","key":"LIC1.a.b"}"#);
        assert_eq!(
            signed_key_for_code("a@b.co", "123456", &url).await,
            Err(LicenseError::InvalidKey)
        );
    }

    #[test]
    fn device_label_names_this_computer() {
        let label = device_label();
        let short = label
            .strip_prefix("This computer · ")
            .expect("device label");
        assert_eq!(short.len(), 8);
        assert!(short.chars().all(|c| c.is_ascii_hexdigit()));
    }

    /// Live check against a local `wrangler dev`, run by hand:
    /// SPIRAL_E2E_KEY=<signed spiral key> SPIRAL_LICENSE_URL=http://localhost:8787/activate cargo test live_server
    /// Skips when the variables are unset.
    #[tokio::test]
    async fn live_server_activates_a_purchased_key() {
        let (Ok(key), Ok(url)) = (
            std::env::var("SPIRAL_E2E_KEY"),
            std::env::var("SPIRAL_LICENSE_URL"),
        ) else {
            return;
        };
        verify_key(&key).expect("offline signature check");
        let signed = validate_online(&key, &"d".repeat(64), &url)
            .await
            .expect("server accepts the key");
        assert_eq!(signed, key);
        println!("spiral license ok lid={}", verify_key(&signed).unwrap().lid);
    }
}
