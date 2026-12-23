use axum::http::{header, HeaderMap};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

const COOKIE: &str = "tm_admin";
const PBKDF2_ITERATIONS: u32 = 100_000;

pub const DEFAULT_ADMIN_PASSWORD: &str = "TripleM";

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let mut mac =
        HmacSha256::new_from_slice(password).expect("hmac accepts any key length");
    mac.update(salt);
    mac.update(&1u32.to_be_bytes());
    let mut u: [u8; 32] = mac.finalize().into_bytes().into();
    let mut out = u;
    for _ in 1..iterations {
        let mut step =
            HmacSha256::new_from_slice(password).expect("hmac accepts any key length");
        step.update(&u);
        u = step.finalize().into_bytes().into();
        for (dst, src) in out.iter_mut().zip(u.iter()) {
            *dst ^= *src;
        }
    }
    out
}

pub fn hash_password(password: &str) -> String {
    let salt = *Uuid::new_v4().as_bytes();
    let dk = pbkdf2_hmac_sha256(password.as_bytes(), &salt, PBKDF2_ITERATIONS);
    format!(
        "pbkdf2_sha256${PBKDF2_ITERATIONS}${}${}",
        hex::encode(salt),
        hex::encode(dk)
    )
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    let mut parts = stored.split('$');
    let (Some(scheme), Some(iters_str), Some(salt_hex), Some(hash_hex), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return false;
    };
    if scheme != "pbkdf2_sha256" {
        return false;
    }
    let Ok(iters) = iters_str.parse::<u32>() else {
        return false;
    };
    if iters == 0 || iters > 1_000_000 {
        return false;
    }
    let Ok(salt) = hex::decode(salt_hex) else {
        return false;
    };
    let Ok(expected) = hex::decode(hash_hex) else {
        return false;
    };
    if expected.len() != 32 {
        return false;
    }
    let computed = pbkdf2_hmac_sha256(password.as_bytes(), &salt, iters);
    computed.ct_eq(expected.as_slice()).unwrap_u8() == 1
}

pub fn generate_session_secret() -> String {
    let mut bytes = [0u8; 32];
    bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
    bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
    hex::encode(bytes)
}

pub fn issue_token(secret: &str, user_id: Uuid, ttl_secs: i64) -> String {
    let exp = chrono::Utc::now().timestamp() + ttl_secs;
    let payload = format!("{user_id}.{exp}");
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("hmac accepts any key length");
    mac.update(payload.as_bytes());
    let sig = hex::encode(mac.finalize().into_bytes());
    format!("{payload}.{sig}")
}

pub fn verify_token(secret: &str, token: &str) -> Option<Uuid> {
    let mut parts = token.split('.');
    let (Some(uid_str), Some(exp_str), Some(sig_hex), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    let user_id = uid_str.parse::<Uuid>().ok()?;
    let exp = exp_str.parse::<i64>().ok()?;
    if exp < chrono::Utc::now().timestamp() {
        return None;
    }
    let sig_bytes = hex::decode(sig_hex).ok()?;
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).ok()?;
    let payload = format!("{uid_str}.{exp_str}");
    mac.update(payload.as_bytes());
    mac.verify_slice(&sig_bytes).ok()?;
    Some(user_id)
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

pub fn admin_user_id(headers: &HeaderMap, secret: &str) -> Option<Uuid> {
    cookie_token(headers).and_then(|token| verify_token(secret, &token))
}

pub fn set_cookie_header(token: &str, max_age: i64) -> String {
    format!("{COOKIE}={token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pbkdf2_matches_rfc6070_vectors() {
        let dk1 = pbkdf2_hmac_sha256(b"password", b"salt", 1);
        assert_eq!(
            hex::encode(dk1),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        let dk2 = pbkdf2_hmac_sha256(b"password", b"salt", 2);
        assert_eq!(
            hex::encode(dk2),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
    }

    #[test]
    fn hash_and_verify_password_checks_match_and_malformed() {
        let stored = hash_password(DEFAULT_ADMIN_PASSWORD);
        assert!(verify_password(DEFAULT_ADMIN_PASSWORD, &stored));
        assert!(!verify_password("wrong-password", &stored));
        assert!(!verify_password(DEFAULT_ADMIN_PASSWORD, "not-a-hash"));
        assert!(!verify_password(DEFAULT_ADMIN_PASSWORD, "pbkdf2_sha256$0$aa$bb"));
    }

    #[test]
    fn issue_and_verify_token_enforces_user_expiry_and_signature() {
        let user_id = Uuid::new_v4();
        let token = issue_token("secret-a", user_id, 60);
        assert_eq!(verify_token("secret-a", &token), Some(user_id));
        assert_eq!(verify_token("secret-b", &token), None);

        let expired = issue_token("secret-a", user_id, -10);
        assert_eq!(verify_token("secret-a", &expired), None);

        let other_id = Uuid::new_v4();
        let tampered = token.replace(&user_id.to_string(), &other_id.to_string());
        assert_eq!(verify_token("secret-a", &tampered), None);

        // Legacy 2-part token rejected
        assert_eq!(verify_token("secret-a", "1999999999.deadbeef"), None);
    }

    #[test]
    fn cookie_token_reads_tm_admin_from_multiple_cookies() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            "foo=bar; tm_admin=tok123; baz=qux".parse().unwrap(),
        );
        assert_eq!(cookie_token(&headers), Some("tok123".to_string()));
    }
}
