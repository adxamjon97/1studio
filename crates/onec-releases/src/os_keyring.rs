//! One value in the OS password store (service + account). Windows and macOS — the `keyring` crate.
//!
//! Linux and other Unix — `dbus-secret-service` directly. `keyring` 3.6 can encrypt the D-Bus session only through its
//! `crypto-rust` feature, and that feature also puts `secret-service` + `zbus` 4 into Cargo.lock (never built, but
//! RUSTSEC-2026-0724, 0740 and 0741 are reported for them). The attributes are the ones `keyring` 3 writes, so passwords saved by
//! earlier versions are still found.

pub use imp::{delete, get, set};

#[cfg(any(windows, target_os = "macos"))]
mod imp {
    use keyring::{Entry, Error};

    /// `None` — the store works and has no such entry; `Err` — the store does not answer.
    pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
        match Entry::new(service, account).and_then(|e| e.get_password()) {
            Ok(v) => Ok(Some(v)),
            Err(Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    pub fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
        Entry::new(service, account)
            .and_then(|e| e.set_password(value))
            .map_err(|e| e.to_string())
    }

    /// No such entry is fine: there is nothing left to delete.
    pub fn delete(service: &str, account: &str) -> Result<(), String> {
        match Entry::new(service, account).and_then(|e| e.delete_credential()) {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use dbus_secret_service::{EncryptionType, Error, Item, SecretService};
    use std::collections::HashMap;

    const TARGET: &str = "default";
    const TEXT: &str = "text/plain";

    /// What an entry is searched by (`keyring` 3: the default target).
    pub(super) fn search<'a>(service: &'a str, account: &'a str) -> HashMap<&'a str, &'a str> {
        HashMap::from([
            ("service", service),
            ("username", account),
            ("target", TARGET),
        ])
    }

    /// What a new entry gets: `keyring` 3 adds its own mark, an older version of the program reads such an entry too.
    pub(super) fn attributes<'a>(service: &'a str, account: &'a str) -> HashMap<&'a str, &'a str> {
        let mut a = search(service, account);
        a.insert("application", "rust-keyring");
        a
    }

    /// Runs `f` on the entry, unlocked. The session is encrypted (Diffie-Hellman + AES), never `Plain`.
    fn with_item<T>(
        ss: &SecretService,
        service: &str,
        account: &str,
        f: impl Fn(&Item) -> Result<T, Error>,
    ) -> Result<Option<T>, String> {
        let found = ss
            .search_items(search(service, account))
            .map_err(|e| e.to_string())?;
        if found.unlocked.len() + found.locked.len() > 1 {
            return Err("more than one entry".into());
        }
        if let Some(item) = found.unlocked.first() {
            return f(item).map(Some).map_err(|e| e.to_string());
        }
        let Some(item) = found.locked.first() else {
            return Ok(None);
        };
        item.unlock()
            .and_then(|_| f(item))
            .map(Some)
            .map_err(|e| e.to_string())
    }

    fn connect() -> Result<SecretService, String> {
        SecretService::connect(EncryptionType::Dh).map_err(|e| e.to_string())
    }

    /// `None` — the store works and has no such entry; `Err` — the store does not answer.
    pub fn get(service: &str, account: &str) -> Result<Option<String>, String> {
        with_item(&connect()?, service, account, |i| i.get_secret())?
            .map(|v| String::from_utf8(v).map_err(|_| "not UTF-8".to_string()))
            .transpose()
    }

    pub fn set(service: &str, account: &str, value: &str) -> Result<(), String> {
        let ss = connect()?;
        let secret = value.as_bytes();
        if with_item(&ss, service, account, |i| i.set_secret(secret, TEXT))?.is_some() {
            return Ok(());
        }
        let c = ss.get_default_collection().map_err(|e| e.to_string())?;
        if c.is_locked().map_err(|e| e.to_string())? {
            c.unlock().map_err(|e| e.to_string())?;
        }
        let label = format!("{account}@{service}");
        c.create_item(&label, attributes(service, account), secret, true, TEXT)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn delete(service: &str, account: &str) -> Result<(), String> {
        with_item(&connect()?, service, account, |i| i.delete()).map(|_| ())
    }
}

#[cfg(all(test, not(any(windows, target_os = "macos"))))]
mod tests {
    use super::*;

    /// `keyring` 3.6.3, `SsCredential::new_with_target(None, service, user)`: other names would lose saved passwords.
    #[test]
    fn attributes_are_the_ones_keyring_3_wrote() {
        let mut a: Vec<_> = imp::attributes("1C_Loader", "demo").into_iter().collect();
        a.sort();
        assert_eq!(
            a,
            [
                ("application", "rust-keyring"),
                ("service", "1C_Loader"),
                ("target", "default"),
                ("username", "demo")
            ]
        );
        assert!(!imp::search("1C_Loader", "demo").contains_key("application"));
    }

    /// Needs a running Secret Service: `cargo test -p onec-releases live_secret_service -- --ignored`.
    #[test]
    #[ignore]
    fn live_secret_service() {
        let account = format!("test-{}", std::process::id());
        assert_eq!(get("1C_Loader-test", &account), Ok(None));
        set("1C_Loader-test", &account, "пароль 1").unwrap();
        set("1C_Loader-test", &account, "пароль 2").unwrap();
        assert_eq!(
            get("1C_Loader-test", &account),
            Ok(Some("пароль 2".to_string()))
        );
        delete("1C_Loader-test", &account).unwrap();
        assert_eq!(get("1C_Loader-test", &account), Ok(None));
    }
}
