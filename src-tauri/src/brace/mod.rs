pub mod brace_commands;
pub mod carrier;
pub mod jobs;
pub mod link;
pub mod store;
pub mod wire;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::{Emitter, Manager};
use tokio::sync::{oneshot, Notify, Semaphore};

use crate::state::AppState;
use store::BraceStore;

pub const TOKEN_TTL: Duration = Duration::from_secs(120);
const BACKOFF_FIRST: Duration = Duration::from_secs(2);
const BACKOFF_MAX: Duration = Duration::from_secs(60);

pub(crate) fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Code {
        code: String,
    },
    Review {
        code: String,
        name: String,
    },
    Braced {
        name: String,
    },
    Stopped,
}

pub struct Pending {
    pub token: [u8; 32],
    pub created: Instant,
    pub used: bool,
    pub stage: Stage,
    pub decide: Option<oneshot::Sender<bool>>,
    pub cancel: Arc<Notify>,
}

impl Pending {
    pub fn live(&self, now: Instant) -> bool {
        !self.used && now.duration_since(self.created) < TOKEN_TTL
    }
}

pub struct Session {
    pub phone_id: String,
    pub close: Arc<Notify>,
    pub busy: Option<&'static str>,
}

#[derive(Default)]
pub struct Backoff {
    until: Option<Instant>,
    next: Option<Duration>,
}

impl Backoff {
    pub fn blocked(&self, now: Instant) -> bool {
        self.until.is_some_and(|u| now < u)
    }

    pub fn fail(&mut self, now: Instant) {
        let wait = self.next.unwrap_or(BACKOFF_FIRST);
        self.until = Some(now + wait);
        self.next = Some((wait * 2).min(BACKOFF_MAX));
    }

    pub fn ok(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Net {
    Off,
    NoWifi,
    Listening,
}

pub struct Brace {
    store: Mutex<Option<BraceStore>>,
    pub panel_open: AtomicBool,
    pub pending: Mutex<Option<Pending>>,
    pub sessions: Mutex<HashMap<u64, Session>>,
    pub results: Mutex<jobs::Results>,
    pub backoff: Mutex<Backoff>,
    pub handshake: Semaphore,
    pub listener: Mutex<Option<Arc<Notify>>>,
    pub net: Mutex<(Net, Option<String>)>,
    pub names_changed: Notify,
    next_conn: AtomicU64,
}

impl Default for Brace {
    fn default() -> Self {
        Self {
            store: Mutex::new(None),
            panel_open: AtomicBool::new(false),
            pending: Mutex::new(None),
            sessions: Mutex::new(HashMap::new()),
            results: Mutex::new(jobs::Results::default()),
            backoff: Mutex::new(Backoff::default()),
            handshake: Semaphore::new(1),
            listener: Mutex::new(None),
            net: Mutex::new((Net::Off, None)),
            names_changed: Notify::new(),
            next_conn: AtomicU64::new(1),
        }
    }
}

fn data_dir(state: &AppState) -> Option<std::path::PathBuf> {
    state.app_handle.get()?.path().app_data_dir().ok()
}

pub fn disk_keys(state: &AppState) -> Option<store::DiskKeys> {
    data_dir(state).map(|d| store::DiskKeys::new(d.join("brace-keys")))
}

impl Brace {
    pub fn conn_id(&self) -> u64 {
        self.next_conn.fetch_add(1, Ordering::Relaxed)
    }
}

pub fn with_store<T>(state: &AppState, f: impl FnOnce(&mut BraceStore) -> T) -> T {
    let mut guard = lock(&state.brace.store);
    if guard.is_none() {
        let path = data_dir(state).map(|d| d.join("brace.json"));
        let mut store = path.as_deref().map(store::read).unwrap_or_default();
        if store.ensure_keys() {
            if let Some(p) = &path {
                store::write(p, &store);
            }
        }
        *guard = Some(store);
    }
    f(guard.as_mut().expect("store loaded above"))
}

pub fn save(state: &AppState, store: &BraceStore) {
    if let Some(p) = data_dir(state).map(|d| d.join("brace.json")) {
        store::write(&p, store);
    }
}

pub fn sweep(state: &AppState) {
    let window = crate::ws::ws_server::forget_window(state);
    let gone = with_store(state, |s| {
        let gone = s.sweep(now_secs(), window);
        if !gone.is_empty() {
            save(state, s);
        }
        gone
    });
    for id in gone {
        end_phone(state, &id);
    }
}

pub fn end_phone(state: &AppState, phone_id: &str) {
    for s in lock(&state.brace.sessions)
        .values()
        .filter(|s| s.phone_id == phone_id)
    {
        s.close.notify_one();
    }
    lock(&state.brace.results).forget_phone(phone_id);
}

/// Every phone session drops its PVAC context: on lock, quit and when bracing turns off.
pub fn end_sessions(state: &AppState) {
    for s in lock(&state.brace.sessions).values() {
        s.close.notify_one();
    }
}

pub fn computer_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(read_computer_name).clone()
}

fn read_computer_name() -> String {
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output()
    {
        let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if out.status.success() && !name.is_empty() {
            return name.chars().take(64).collect();
        }
    }
    #[cfg(unix)]
    {
        let mut buf = [0u8; 256];
        if unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) } == 0 {
            let end = buf.iter().position(|b| *b == 0).unwrap_or(buf.len());
            let name = String::from_utf8_lossy(&buf[..end])
                .trim_end_matches(".local")
                .to_string();
            if !name.is_empty() {
                return name;
            }
        }
    }
    "This computer".to_string()
}

pub fn clean_phone_name(raw: &str) -> String {
    let name: String = raw
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '(' | ')' | '.'))
        .take(40)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        "Phone".to_string()
    } else {
        name.to_string()
    }
}

pub fn wanted(state: &AppState) -> bool {
    let (on, phones) = with_store(state, |s| (s.on, !s.phones.is_empty()));
    on && (state.brace.panel_open.load(Ordering::SeqCst) || phones)
}

pub fn refresh(state: &Arc<AppState>) {
    let want = wanted(state);
    let mut listener = lock(&state.brace.listener);
    match (want, listener.is_some()) {
        (true, false) => {
            let stop = Arc::new(Notify::new());
            *listener = Some(stop.clone());
            let st = state.clone();
            tauri::async_runtime::spawn(async move { link::run(st, stop).await });
        }
        (false, true) => {
            if let Some(stop) = listener.take() {
                stop.notify_one();
            }
            drop(listener);
            end_sessions(state);
            set_net(state, Net::Off, None);
        }
        _ => {
            drop(listener);
            state.brace.names_changed.notify_one();
        }
    }
    emit(state);
}

pub fn set_net(state: &AppState, net: Net, iface: Option<String>) {
    let changed = {
        let mut n = lock(&state.brace.net);
        let changed = n.0 != net || n.1 != iface;
        *n = (net, iface);
        changed
    };
    if changed {
        emit(state);
    }
}

pub fn snapshot(state: &AppState) -> Value {
    let (on, phones) = with_store(state, |s| (s.on, s.phones.clone()));
    let live: HashMap<String, Option<&str>> = lock(&state.brace.sessions)
        .values()
        .map(|s| (s.phone_id.clone(), s.busy))
        .fold(HashMap::new(), |mut m, (id, busy)| {
            let e = m.entry(id).or_insert(None);
            *e = e.or(busy);
            m
        });
    let phones: Vec<Value> = phones
        .iter()
        .map(|p| {
            json!({
                "key": p.phone_id,
                "name": p.name,
                "paired_at": p.paired_at,
                "last_used": p.last_used(),
                "nearby": live.contains_key(&p.phone_id),
                "busy": live.get(&p.phone_id).copied().flatten(),
            })
        })
        .collect();
    let (net, iface) = lock(&state.brace.net).clone();
    let pending = lock(&state.brace.pending);
    let pairing = pending.as_ref().map(|p| {
        let (stage, code, name) = match &p.stage {
            Stage::Waiting => ("waiting", None, None),
            Stage::Code { code } => ("code", Some(code.clone()), None),
            Stage::Review { code, name } => ("review", Some(code.clone()), Some(name.clone())),
            Stage::Braced { name } => ("braced", None, Some(name.clone())),
            Stage::Stopped => ("stopped", None, None),
        };
        json!({ "stage": stage, "code": code, "name": name, "expires_in": TOKEN_TTL.saturating_sub(p.created.elapsed()).as_secs() })
    });
    json!({
        "on": on,
        "phones": phones,
        "pairing": pairing,
        "network": match net { Net::Off => "off", Net::NoWifi => "no_wifi", Net::Listening => "listening" },
        "wifi": iface,
        "computer": computer_name(),
    })
}

pub fn busy_phone(state: &AppState) -> Option<String> {
    let id = lock(&state.brace.sessions)
        .values()
        .find(|s| s.busy.is_some())
        .map(|s| s.phone_id.clone())?;
    with_store(state, |s| {
        s.phones
            .iter()
            .find(|p| p.phone_id == id)
            .map(|p| p.name.clone())
    })
}

pub fn emit(state: &AppState) {
    if let Some(handle) = state.app_handle.get() {
        let _ = handle.emit("brace-changed", snapshot(state));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_to_a_minute_and_resets() {
        let t = Instant::now();
        let mut b = Backoff::default();
        assert!(!b.blocked(t));
        b.fail(t);
        assert!(b.blocked(t + Duration::from_secs(1)));
        assert!(!b.blocked(t + Duration::from_secs(2)));
        for _ in 0..10 {
            b.fail(t);
        }
        assert!(b.blocked(t + Duration::from_secs(59)));
        assert!(!b.blocked(t + Duration::from_secs(60)));
        b.ok();
        assert!(!b.blocked(t));
    }

    #[test]
    fn phone_names_are_cleaned() {
        assert_eq!(clean_phone_name("iPhone 15 Pro"), "iPhone 15 Pro");
        assert_eq!(clean_phone_name("<script>"), "script");
        assert_eq!(clean_phone_name("   "), "Phone");
        assert_eq!(clean_phone_name(&"x".repeat(80)).len(), 40);
    }

    #[test]
    fn a_token_lives_two_minutes_and_once() {
        let t = Instant::now();
        let mut p = Pending {
            token: [0; 32],
            created: t,
            used: false,
            stage: Stage::Waiting,
            decide: None,
            cancel: Arc::new(Notify::new()),
        };
        assert!(p.live(t + Duration::from_secs(119)));
        assert!(!p.live(t + TOKEN_TTL));
        p.used = true;
        assert!(!p.live(t));
    }
}
