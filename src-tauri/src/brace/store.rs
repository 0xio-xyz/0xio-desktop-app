use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::wire::{equal, hex, unhex, who};
use crate::ws::ws_auth::{is_id, random32};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct BracedPhone {
    pub phone_id: String,
    pub name: String,
    /// The pairing secret, hex, in a file only this user can read (as the extension pairings).
    pub secret: String,
    pub paired_at: u64,
    #[serde(default)]
    pub last_used: Option<u64>,
}

impl BracedPhone {
    pub fn last_used(&self) -> u64 {
        self.last_used.unwrap_or(self.paired_at)
    }

    pub fn secret(&self) -> Option<[u8; 32]> {
        unhex::<32>(&self.secret)
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct BraceStore {
    #[serde(default)]
    pub desktop_id: String,
    #[serde(default)]
    pub static_key: String,
    #[serde(default)]
    pub on: bool,
    #[serde(default)]
    pub phones: Vec<BracedPhone>,
}

impl BraceStore {
    pub fn ensure_keys(&mut self) -> bool {
        let mut changed = false;
        if !is_id(&self.desktop_id) {
            self.desktop_id = hex(&random32()[..16]);
            changed = true;
        }
        if unhex::<32>(&self.static_key).is_none() {
            self.static_key = hex(&random32());
            changed = true;
        }
        changed
    }

    pub fn static_sk(&self) -> [u8; 32] {
        unhex::<32>(&self.static_key).unwrap_or([0; 32])
    }

    pub fn add(&mut self, phone_id: &str, name: &str, secret: &[u8; 32], now: u64) {
        self.phones.retain(|p| p.phone_id != phone_id);
        self.phones.push(BracedPhone {
            phone_id: phone_id.to_string(),
            name: name.to_string(),
            secret: hex(secret),
            paired_at: now,
            last_used: Some(now),
        });
    }

    pub fn by_who(&self, who_bytes: &[u8; 16], nonce: &[u8; 32]) -> Option<&BracedPhone> {
        self.phones.iter().find(|p| {
            p.secret()
                .is_some_and(|s| equal(&who(&s, nonce), who_bytes))
        })
    }

    pub fn forget(&mut self, phone_id: &str) -> bool {
        let before = self.phones.len();
        self.phones.retain(|p| p.phone_id != phone_id);
        before != self.phones.len()
    }

    pub fn touch(&mut self, phone_id: &str, now: u64) -> bool {
        match self.phones.iter_mut().find(|p| p.phone_id == phone_id) {
            Some(p) if now.saturating_sub(p.last_used()) >= crate::ws::ws_auth::TOUCH_EVERY => {
                p.last_used = Some(now);
                true
            }
            _ => false,
        }
    }

    pub fn sweep(&mut self, now: u64, window: Option<u64>) -> Vec<String> {
        let Some(window) = window else {
            return Vec::new();
        };
        let mut gone = Vec::new();
        self.phones.retain(|p| {
            let keep = now.saturating_sub(p.last_used()) <= window;
            if !keep {
                gone.push(p.phone_id.clone());
            }
            keep
        });
        gone
    }
}

pub fn read(path: &Path) -> BraceStore {
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn write(path: &Path, store: &BraceStore) {
    if let Ok(bytes) = serde_json::to_vec_pretty(store) {
        let _ = crate::system::atomic_file::write(path, &bytes);
    }
}

pub struct DiskKeys {
    dir: PathBuf,
}

const DISK_KEYS: usize = 32;

impl DiskKeys {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self, hash: &str) -> Option<PathBuf> {
        (hash.len() == 64
            && hash
                .bytes()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()))
        .then(|| self.dir.join(hash))
    }

    pub fn get(&self, hash: &str) -> Option<Vec<u8>> {
        let path = self.path(hash)?;
        let bytes = std::fs::read(&path).ok()?;
        if super::jobs::pubkey_hash(&bytes) != hash {
            let _ = std::fs::remove_file(&path);
            return None;
        }
        let _ = std::fs::File::options()
            .append(true)
            .open(&path)
            .and_then(|f| f.set_modified(std::time::SystemTime::now()));
        Some(bytes)
    }

    pub fn put(&self, hash: &str, bytes: &[u8]) {
        let Some(path) = self.path(hash) else { return };
        if std::fs::create_dir_all(&self.dir).is_err()
            || crate::system::atomic_file::write(&path, bytes).is_err()
        {
            return;
        }
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let mut files: Vec<(std::time::SystemTime, PathBuf)> = entries
            .flatten()
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
            .collect();
        if files.len() > DISK_KEYS {
            files.sort();
            for (_, old) in files.iter().take(files.len() - DISK_KEYS) {
                let _ = std::fs::remove_file(old);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_made_once() {
        let mut s = BraceStore::default();
        assert!(s.ensure_keys());
        let (id, key) = (s.desktop_id.clone(), s.static_key.clone());
        assert!(!s.ensure_keys());
        assert_eq!((s.desktop_id, s.static_key), (id, key));
    }

    #[test]
    fn a_phone_is_found_by_its_who_only() {
        let mut s = BraceStore::default();
        s.add("aa", "iPhone 15", &[1; 32], 0);
        s.add("bb", "iPhone 16", &[2; 32], 0);
        let nonce = [9u8; 32];
        assert_eq!(
            s.by_who(&who(&[2; 32], &nonce), &nonce)
                .map(|p| p.phone_id.as_str()),
            Some("bb")
        );
        assert!(s.by_who(&who(&[3; 32], &nonce), &nonce).is_none());
        assert!(s.forget("bb"));
        assert!(s.by_who(&who(&[2; 32], &nonce), &nonce).is_none());
    }

    #[test]
    fn unused_phones_are_forgotten_after_the_window() {
        let mut s = BraceStore::default();
        s.add("aa", "iPhone", &[1; 32], 0);
        assert!(s.sweep(100, None).is_empty());
        assert!(s.sweep(100, Some(100)).is_empty());
        assert_eq!(s.sweep(101, Some(100)), vec!["aa".to_string()]);
    }

    #[test]
    fn disk_keys_check_their_hash_and_stay_bounded() {
        let dir = std::env::temp_dir().join(format!("brace-keys-{}", hex(&random32()[..8])));
        let keys = DiskKeys::new(dir.clone());
        let hash = super::super::jobs::pubkey_hash(b"key");
        keys.put(&hash, b"key");
        assert_eq!(keys.get(&hash).as_deref(), Some(&b"key"[..]));
        std::fs::write(dir.join(&hash), b"other").unwrap();
        assert!(keys.get(&hash).is_none());
        assert!(keys.get("../x").is_none());
        for i in 0..(DISK_KEYS + 3) as u32 {
            let b = i.to_be_bytes();
            keys.put(&super::super::jobs::pubkey_hash(&b), &b);
        }
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), DISK_KEYS);
        let _ = std::fs::remove_dir_all(dir);
    }
}
