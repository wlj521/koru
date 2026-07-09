use chrono::{Duration, NaiveDate, Utc};
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::task::store::TaskStore;

const PRODUCT_ID: &str = "koru";
const PLAN_PRO: &str = "pro";
const TRIAL_DAYS: i64 = 7;
const TRIAL_COMPLETED_DOWNLOADS: u32 = 50;
const PUBLIC_KEY_BASE58: &str = include_str!("public_key.txt");

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LicenseState {
    Trial,
    TrialEnded,
    Activated,
    Expired,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct LicenseStatus {
    pub state: LicenseState,
    pub trial_started_at: String,
    pub trial_days_used: i64,
    pub trial_days_remaining: i64,
    pub trial_completed_downloads: u32,
    pub trial_completed_downloads_remaining: u32,
    pub plan: Option<String>,
    pub order: Option<String>,
    pub expires_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
struct LicenseClaims {
    p: String,
    t: String,
    o: String,
    iat: String,
    exp: Option<String>,
}

pub(crate) fn get_license_status(store: &TaskStore) -> Result<LicenseStatus, String> {
    get_license_status_at(store, Utc::now().date_naive())
}

fn get_license_status_at(store: &TaskStore, today: NaiveDate) -> Result<LicenseStatus, String> {
    let trial_started_at = ensure_trial_started_at(store, today)?;
    let completed = read_u32(store, "trial_completed_downloads")?;

    if let Some(payload) = store.get_setting("license_payload")? {
        let claims: LicenseClaims = serde_json::from_str(&payload)
            .map_err(|error| format!("read license payload: {error}"))?;
        if is_expired(&claims, today)? {
            return Ok(status(LicenseState::Expired, trial_started_at, completed, Some(claims), today));
        }
        return Ok(status(LicenseState::Activated, trial_started_at, completed, Some(claims), today));
    }

    let state = if trial_ended(&trial_started_at, completed, today)? {
        LicenseState::TrialEnded
    } else {
        LicenseState::Trial
    };
    Ok(status(state, trial_started_at, completed, None, today))
}

fn ensure_trial_started_at(store: &TaskStore, today: NaiveDate) -> Result<String, String> {
    if let Some(value) = store.get_setting("trial_started_at")? {
        return Ok(value);
    }
    let value = today.to_string();
    store.set_setting("trial_started_at", &value)?;
    Ok(value)
}

fn read_u32(store: &TaskStore, key: &str) -> Result<u32, String> {
    match store.get_setting(key)? {
        Some(value) => value
            .parse::<u32>()
            .map_err(|error| format!("parse setting {key}: {error}")),
        None => Ok(0),
    }
}

fn parse_date(value: &str, field: &str) -> Result<NaiveDate, String> {
    NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|error| format!("parse {field}: {error}"))
}

fn trial_ended(started_at: &str, completed: u32, today: NaiveDate) -> Result<bool, String> {
    let started = parse_date(started_at, "trial_started_at")?;
    Ok(today >= started + Duration::days(TRIAL_DAYS) || completed >= TRIAL_COMPLETED_DOWNLOADS)
}

fn is_expired(claims: &LicenseClaims, today: NaiveDate) -> Result<bool, String> {
    match claims.exp.as_deref() {
        Some(value) => Ok(today > parse_date(value, "exp")?),
        None => Ok(false),
    }
}

fn status(
    state: LicenseState,
    trial_started_at: String,
    completed: u32,
    claims: Option<LicenseClaims>,
    today: NaiveDate,
) -> LicenseStatus {
    let started = parse_date(&trial_started_at, "trial_started_at").unwrap_or(today);
    let days_used = (today - started).num_days().max(0);
    let days_remaining = (TRIAL_DAYS - days_used).max(0);
    let downloads_remaining = TRIAL_COMPLETED_DOWNLOADS.saturating_sub(completed);

    LicenseStatus {
        state,
        trial_started_at,
        trial_days_used: days_used,
        trial_days_remaining: days_remaining,
        trial_completed_downloads: completed,
        trial_completed_downloads_remaining: downloads_remaining,
        plan: claims.as_ref().map(|claims| claims.t.clone()),
        order: claims.as_ref().map(|claims| claims.o.clone()),
        expires_at: claims.and_then(|claims| claims.exp),
    }
}

pub(crate) fn activate_license(store: &TaskStore, code: &str) -> Result<LicenseStatus, String> {
    let normalized = normalize_code(code);
    let claims = verify_code(&normalized, Utc::now().date_naive())?;
    let payload = serde_json::to_string(&claims).map_err(|error| format!("store license payload: {error}"))?;

    store.set_setting("license_code", &normalized)?;
    store.set_setting("license_payload", &payload)?;
    store.set_setting("license_activated_at", &Utc::now().to_rfc3339())?;

    get_license_status(store)
}

fn normalize_code(code: &str) -> String {
    code.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .collect()
}

fn verify_code(code: &str, today: NaiveDate) -> Result<LicenseClaims, String> {
    let parts: Vec<&str> = code.split('.').collect();
    if parts.len() != 3 || parts[0] != "KORU1" {
        return Err("激活码格式不正确".to_string());
    }

    let payload_bytes = bs58::decode(parts[1])
        .into_vec()
        .map_err(|_| "激活码内容无法解析".to_string())?;
    let signature_bytes = bs58::decode(parts[2])
        .into_vec()
        .map_err(|_| "激活码签名无法解析".to_string())?;
    let signature = Signature::from_slice(&signature_bytes)
        .map_err(|_| "激活码签名长度不正确".to_string())?;
    let public_key_bytes = bs58::decode(PUBLIC_KEY_BASE58.trim())
        .into_vec()
        .map_err(|_| "内置授权公钥无法解析".to_string())?;
    let public_key_array: [u8; 32] = public_key_bytes
        .try_into()
        .map_err(|_| "内置授权公钥长度不正确".to_string())?;
    let public_key = VerifyingKey::from_bytes(&public_key_array)
        .map_err(|_| "内置授权公钥无效".to_string())?;

    public_key
        .verify(&payload_bytes, &signature)
        .map_err(|_| "激活码签名验证失败".to_string())?;

    let claims: LicenseClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| "激活码内容格式不正确".to_string())?;
    validate_claims(&claims, today)?;
    Ok(claims)
}

fn validate_claims(claims: &LicenseClaims, today: NaiveDate) -> Result<(), String> {
    if claims.p != PRODUCT_ID {
        return Err("激活码不适用于 Koru".to_string());
    }
    if claims.t != PLAN_PRO {
        return Err("激活码授权类型不受支持".to_string());
    }
    parse_date(&claims.iat, "iat")?;
    if is_expired(claims, today)? {
        return Err("激活码已过期".to_string());
    }
    Ok(())
}

pub(crate) fn ensure_can_create_download(store: &TaskStore) -> Result<(), String> {
    let status = get_license_status(store)?;
    match status.state {
        LicenseState::Activated => Ok(()),
        LicenseState::Trial => Ok(()),
        LicenseState::Expired => Err("授权已过期，请重新激活 Koru 后继续创建下载任务".to_string()),
        LicenseState::TrialEnded => Err("试用已结束，请激活 Koru 后继续创建下载任务".to_string()),
    }
}

pub(crate) fn record_completed_trial_download(store: &TaskStore) -> Result<(), String> {
    let status = get_license_status(store)?;
    if status.state == LicenseState::Activated {
        return Ok(());
    }

    let completed = status.trial_completed_downloads.saturating_add(1);
    store.set_setting("trial_completed_downloads", &completed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn trial_ends_after_seven_days() {
        let store = TaskStore::open_in_memory().unwrap();
        store.set_setting("trial_started_at", "2026-07-01").unwrap();

        let status = get_license_status_at(&store, NaiveDate::from_ymd_opt(2026, 7, 8).unwrap()).unwrap();

        assert_eq!(status.state, LicenseState::TrialEnded);
        assert_eq!(status.trial_days_remaining, 0);
    }

    #[test]
    fn trial_ends_after_fifty_completed_downloads() {
        let store = TaskStore::open_in_memory().unwrap();
        store.set_setting("trial_started_at", "2026-07-09").unwrap();
        store.set_setting("trial_completed_downloads", "50").unwrap();

        let status = get_license_status_at(&store, NaiveDate::from_ymd_opt(2026, 7, 9).unwrap()).unwrap();

        assert_eq!(status.state, LicenseState::TrialEnded);
        assert_eq!(status.trial_completed_downloads_remaining, 0);
    }

    #[test]
    fn record_completed_download_does_not_increment_activated_license() {
        let store = TaskStore::open_in_memory().unwrap();
        store.set_setting("trial_started_at", "2026-07-09").unwrap();
        store.set_setting("trial_completed_downloads", "7").unwrap();
        store.set_setting("license_payload", r#"{"p":"koru","t":"pro","o":"order-1","iat":"2026-07-09","exp":null}"#).unwrap();

        record_completed_trial_download(&store).unwrap();

        assert_eq!(store.get_setting("trial_completed_downloads").unwrap(), Some("7".to_string()));
    }
}
