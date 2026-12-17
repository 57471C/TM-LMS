use axum::http::{header, HeaderMap};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

type HmacSha256 = Hmac<Sha256>;

const COOKIE: &str = "tm_admin";

pub fn admin_credentials_ok(username: &str, password: &str) -> bool {
    let user_ok = username.as_bytes().ct_eq(b"admin").unwrap_u8() == 1;
    let pass_ok = password.as_bytes().ct_eq(b"admin").unwrap_u8() == 1;
    user_ok && pass_ok
}

pub fn issue_token(secret: &str, ttl_secs: i64) -> String {
    let exp = chrono::Utc::now().timestamp() + ttl_secs;
    let exp_str = exp.to_string();
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac accepts any key length");
    mac.update(exp_str.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("{exp_str}.{sig}")
}

pub fn token_ok(secret: &str, token: &str) -> bool {
    let Some((exp_str, sig)) = token.split_once('.') else {
        return false;
    };
    let Ok(exp) = exp_str.parse::<i64>() else {
        return false;
    };
    if exp < chrono::Utc::now().timestamp() {
        return false;
    }
    let Ok(sig_bytes) = hex::decode(sig) else {
        return false;
    };
    let Ok(mut mac) = HmacSha256::new_from_slice(secret.as_bytes()) else {
        return false;
    };
    mac.update(exp_str.as_bytes());
    mac.verify_slice(&sig_bytes).is_ok()
}

pub fn cookie_token(headers: &HeaderMap) -> Option<String> {
    let raw = headers.get(header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&format!("{COOKIE}=")) {
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

pub fn is_admin(headers: &HeaderMap, secret: &str) -> bool {
    cookie_token(headers).is_some_and(|token| token_ok(secret, &token))
}

pub fn set_cookie_header(token: &str, max_age: i64) -> String {
    format!("{COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}")
}
