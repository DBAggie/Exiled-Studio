//! The user's Anthropic API key (ADR-017 Amendment 2; plan step C3).
//!
//! Kept in the OS's protected store (Windows Credential Manager, the macOS
//! Keychain, the Linux kernel keyring, which forgets it at a restart),
//! never in a file. In memory it is a [`Secret`]: no `Debug`, `Display`,
//! `Serialize`, or `Clone`, so it cannot reach a log, a crash record, the
//! diagnostic package, or a settings file by accident; only the client
//! reads it, to send it to the fixed API host.

/// The key. Its text is readable only inside this crate.
pub struct Secret(String);

impl Secret {
    /// A key from what the user typed or pasted: trimmed, and refused
    /// when empty, too long, or holding characters a header cannot carry.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let fits =
            !text.is_empty() && text.len() <= 512 && text.bytes().all(|b| b.is_ascii_graphic());
        fits.then(|| Self(text.to_owned()))
    }

    /// The key's text, for the request header only.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }

    /// What the settings show: the key's start and last four characters,
    /// as Anthropic's console does (`sk-ant-…4f2a`); only `…` for a key
    /// too short for the tail to hide the rest.
    #[must_use]
    pub fn hint(&self) -> String {
        let chars: Vec<char> = self.0.chars().collect();
        let head: String = if self.0.starts_with("sk-ant-") {
            "sk-ant-".to_owned()
        } else {
            String::new()
        };
        let tail: String = chars
            .get(chars.len().saturating_sub(4)..)
            .unwrap_or_default()
            .iter()
            .collect();
        if chars.len() < head.len() + 12 {
            return "…".to_owned();
        }
        format!("{head}…{tail}")
    }
}

/// Where the key is kept.
pub trait KeyStore: Send + Sync {
    /// The kept key, if there is one.
    fn load(&self) -> Option<Secret>;
    /// Keeps `key`, replacing the last; whether it was kept.
    fn save(&self, key: &Secret) -> bool;
    /// Forgets the key; whether none is kept now.
    fn clear(&self) -> bool;
}

/// The store's service name in the OS's credential list.
pub const SERVICE: &str = "Exiled Studio assistant";
const ACCOUNT: &str = "anthropic-api-key";

/// The OS's protected store.
pub struct OsKeyStore {
    entry: Option<keyring::Entry>,
}

impl OsKeyStore {
    /// The OS store; one that cannot be opened keeps nothing.
    #[must_use]
    pub fn new() -> Self {
        Self::named(SERVICE)
    }

    /// The store under another service name (tests, other channels).
    #[must_use]
    pub fn named(service: &str) -> Self {
        Self {
            entry: keyring::Entry::new(service, ACCOUNT).ok(),
        }
    }
}

impl Default for OsKeyStore {
    fn default() -> Self {
        Self::new()
    }
}

impl KeyStore for OsKeyStore {
    fn load(&self) -> Option<Secret> {
        let text = self.entry.as_ref()?.get_password().ok()?;
        Secret::new(&text)
    }

    fn save(&self, key: &Secret) -> bool {
        self.entry
            .as_ref()
            .is_some_and(|e| e.set_password(key.expose()).is_ok())
    }

    fn clear(&self) -> bool {
        self.entry
            .as_ref()
            .is_none_or(|e| matches!(e.delete_credential(), Ok(()) | Err(keyring::Error::NoEntry)))
    }
}

/// A store in memory, for tests and for a session whose OS store fails.
#[derive(Default)]
pub struct MemoryKeyStore {
    key: std::sync::Mutex<Option<String>>,
}

impl KeyStore for MemoryKeyStore {
    fn load(&self) -> Option<Secret> {
        let key = self.key.lock().ok()?;
        key.as_deref().and_then(Secret::new)
    }

    fn save(&self, key: &Secret) -> bool {
        self.key
            .lock()
            .map(|mut k| *k = Some(key.expose().to_owned()))
            .is_ok()
    }

    fn clear(&self) -> bool {
        self.key.lock().map(|mut k| *k = None).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_should_be_trimmed_and_checked() {
        assert!(Secret::new("  sk-ant-api03-abcdef  ").is_some());
        assert!(Secret::new("").is_none());
        assert!(Secret::new("sk ant").is_none());
        assert!(Secret::new("sk-ant-\nx").is_none());
        assert!(Secret::new(&"a".repeat(513)).is_none());
    }

    #[test]
    fn the_hint_should_show_only_the_start_and_the_last_four() {
        let key = Secret::new("sk-ant-api03-SECRETPART-4f2a").unwrap_or_else(|| unreachable!());
        assert_eq!(key.hint(), "sk-ant-…4f2a");
        assert!(!key.hint().contains("SECRET"));
        let short = Secret::new("sk-ant-ab").unwrap_or_else(|| unreachable!());
        assert_eq!(short.hint(), "…");
    }

    #[test]
    fn the_memory_store_should_keep_and_forget() {
        let store = MemoryKeyStore::default();
        assert!(store.load().is_none());
        let key = Secret::new("sk-ant-api03-test-key-1234").unwrap_or_else(|| unreachable!());
        assert!(store.save(&key));
        assert_eq!(store.load().map(|k| k.hint()), Some("sk-ant-…1234".into()));
        assert!(store.clear());
        assert!(store.load().is_none());
    }
}
