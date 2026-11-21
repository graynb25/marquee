use std::fmt;

use keyring::Entry;

use crate::error::{AppError, AppResult};

pub const KEYRING_SERVICE: &str = "app.marquee.desktop";
pub const TMDB_KEY_USER: &str = "tmdb";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    None,
    ApiKey,
    ReadToken,
}

impl KeyKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::ApiKey => "api_key",
            Self::ReadToken => "read_token",
        }
    }
}

/// A TMDB credential held in memory only. Debug is redacted so a key can never
/// reach a log line through a derived formatter.
#[derive(Clone, PartialEq, Eq)]
pub enum Credential {
    ApiKey(String),
    Bearer(String),
}

impl Credential {
    pub fn from_key(value: &str) -> AppResult<Self> {
        let key = value.trim();
        if key.is_empty() {
            return Err(AppError::validation("Enter a TMDB key first."));
        }
        if key.len() > 4096 {
            return Err(AppError::validation("That TMDB key is too long."));
        }
        if key
            .chars()
            .any(|character| character.is_whitespace() || character.is_control())
        {
            return Err(AppError::validation(
                "A TMDB key cannot contain spaces or control characters.",
            ));
        }

        match detect_key_kind(key) {
            KeyKind::ReadToken => Ok(Self::Bearer(key.to_string())),
            KeyKind::ApiKey => {
                if key.starts_with("eyJ") {
                    return Err(AppError::validation(
                        "That looks like a malformed v4 read access token.",
                    ));
                }
                if key.len() < 8 {
                    return Err(AppError::validation("That TMDB key is too short."));
                }
                Ok(Self::ApiKey(key.to_string()))
            }
            KeyKind::None => Err(AppError::validation("Enter a TMDB key first.")),
        }
    }

    pub fn kind(&self) -> KeyKind {
        match self {
            Self::ApiKey(_) => KeyKind::ApiKey,
            Self::Bearer(_) => KeyKind::ReadToken,
        }
    }

    pub fn secret(&self) -> &str {
        match self {
            Self::ApiKey(value) | Self::Bearer(value) => value,
        }
    }
}

impl fmt::Debug for Credential {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Credential")
            .field("kind", &self.kind().as_str())
            .field("secret", &"[redacted]")
            .finish()
    }
}

/// A v4 read access token is a JWT-like string with three dot separated parts
/// beginning with `eyJ`. Everything else is treated as a v3 API key.
pub fn detect_key_kind(value: &str) -> KeyKind {
    let key = value.trim();
    if key.is_empty() {
        return KeyKind::None;
    }
    let parts: Vec<&str> = key.split('.').collect();
    if key.starts_with("eyJ") && parts.len() == 3 && parts.iter().all(|part| !part.is_empty()) {
        KeyKind::ReadToken
    } else {
        KeyKind::ApiKey
    }
}

/// Per-server user key for a media server access token. The server id is a
/// public TEXT id; the token value never leaves this module except to an
/// authenticated request header.
pub fn media_server_user(kind: &str, server_id: &str) -> String {
    format!("{kind}:{server_id}")
}

pub fn read_media_server_token(kind: &str, server_id: &str) -> AppResult<Option<String>> {
    let entry = Entry::new(KEYRING_SERVICE, &media_server_user(kind, server_id))?;
    match entry.get_password() {
        Ok(value) if value.trim().is_empty() => Ok(None),
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(AppError::keyring_unavailable()),
    }
}

pub fn write_media_server_token(kind: &str, server_id: &str, value: &str) -> AppResult<()> {
    let entry = Entry::new(KEYRING_SERVICE, &media_server_user(kind, server_id))?;
    entry
        .set_password(value)
        .map_err(|_| AppError::keyring_unavailable())
}

pub fn delete_media_server_token(kind: &str, server_id: &str) -> AppResult<()> {
    let entry = Entry::new(KEYRING_SERVICE, &media_server_user(kind, server_id))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(AppError::keyring_unavailable()),
    }
}

pub fn media_server_token_present(kind: &str, server_id: &str) -> bool {
    let entry = match Entry::new(KEYRING_SERVICE, &media_server_user(kind, server_id)) {
        Ok(entry) => entry,
        Err(_) => return false,
    };
    matches!(entry.get_password(), Ok(value) if !value.trim().is_empty())
}

pub fn read_tmdb_key() -> AppResult<Option<String>> {
    let entry = Entry::new(KEYRING_SERVICE, TMDB_KEY_USER)?;
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(AppError::keyring_unavailable()),
    }
}

pub fn write_tmdb_key(value: &str) -> AppResult<()> {
    let entry = Entry::new(KEYRING_SERVICE, TMDB_KEY_USER)?;
    entry
        .set_password(value)
        .map_err(|_| AppError::keyring_unavailable())
}

pub fn delete_tmdb_key() -> AppResult<()> {
    let entry = Entry::new(KEYRING_SERVICE, TMDB_KEY_USER)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(AppError::keyring_unavailable()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_v3_keys_and_v4_tokens() {
        assert_eq!(
            detect_key_kind("0123456789abcdef0123456789abcdef"),
            KeyKind::ApiKey
        );
        assert_eq!(
            detect_key_kind("eyJhbGciOiJIUzI1NiJ9.eyJhdWQiOiJhYmMifQ.c2lnbmF0dXJl"),
            KeyKind::ReadToken
        );
        assert_eq!(detect_key_kind("   "), KeyKind::None);
    }

    #[test]
    fn trims_whitespace_and_rejects_inside_spaces() {
        let credential =
            Credential::from_key("  0123456789abcdef0123456789abcdef  ").expect("trimmed key");
        assert_eq!(credential.kind(), KeyKind::ApiKey);
        assert!(Credential::from_key("abc def ghi").is_err());
        assert!(Credential::from_key("short").is_err());
    }

    #[test]
    fn credential_debug_never_contains_the_secret() {
        let credential =
            Credential::from_key("0123456789abcdef0123456789abcdef").expect("credential");
        let debug = format!("{credential:?}");
        assert!(debug.contains("redacted"));
        assert!(!debug.contains("0123456789abcdef"));
    }

    #[test]
    fn media_server_user_key_is_namespaced_per_server() {
        assert_eq!(media_server_user("jellyfin", "jf_1234"), "jellyfin:jf_1234");
        assert_eq!(media_server_user("plex", "px_1234"), "plex:px_1234");
        assert_ne!(
            media_server_user("jellyfin", "jf_a"),
            media_server_user("jellyfin", "jf_b")
        );
        assert_ne!(
            media_server_user("jellyfin", "shared"),
            media_server_user("plex", "shared")
        );
    }

    #[test]
    fn malformed_v4_token_is_rejected() {
        let error = Credential::from_key("eyJhbGciOiJIUzI1NiJ9.payload").expect_err("rejected");
        assert_eq!(error.code, crate::error::ErrorCode::Validation);
    }
}
