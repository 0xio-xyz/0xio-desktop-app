use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Instant;

use curve25519_dalek::montgomery::MontgomeryPoint;
use serde_json::{json, Value};
use tauri::{State, Webview};
use tokio::sync::Notify;

use super::wire::hex;
use super::{computer_name, end_phone, lock, refresh, save, snapshot, with_store, Pending, Stage};
use crate::guard::ipc_guard::require_main;
use crate::state::AppState;
use crate::ws::ws_auth::random32;

pub fn qr_payload(desktop_id: &str, static_pk: &[u8; 32], token: &[u8; 32], name: &str) -> String {
    let body = json!({ "p": super::wire::PROTOCOL, "d": desktop_id, "k": hex(static_pk), "t": hex(token), "c": "wifi", "n": name });
    format!("0xio-brace:{}", body)
}

#[tauri::command]
pub fn brace_state(webview: Webview, state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    require_main(&webview)?;
    super::sweep(&state);
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn brace_set_on(
    webview: Webview,
    state: State<'_, Arc<AppState>>,
    on: bool,
) -> Result<Value, String> {
    require_main(&webview)?;
    with_store(&state, |s| {
        s.on = on;
        save(&state, s);
    });
    if !on {
        close_pairing(&state);
    }
    refresh(&state);
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn brace_pair_open(webview: Webview, state: State<'_, Arc<AppState>>) -> Result<Value, String> {
    require_main(&webview)?;
    if !with_store(&state, |s| s.on) {
        return Err("Turn on Phones can brace to this computer first".into());
    }
    let (desktop_id, sk) = with_store(&state, |s| (s.desktop_id.clone(), s.static_sk()));
    let token = random32();
    {
        let mut pending = lock(&state.brace.pending);
        if let Some(old) = pending.take() {
            old.cancel.notify_one();
        }
        *pending = Some(Pending {
            token,
            created: Instant::now(),
            used: false,
            stage: Stage::Waiting,
            decide: None,
            cancel: Arc::new(Notify::new()),
        });
    }
    state.brace.panel_open.store(true, Ordering::SeqCst);
    refresh(&state);
    let pk = MontgomeryPoint::mul_base_clamped(sk).to_bytes();
    let mut out = snapshot(&state);
    out["qr"] = json!(qr_payload(&desktop_id, &pk, &token, &computer_name()));
    Ok(out)
}

fn close_pairing(state: &AppState) {
    state.brace.panel_open.store(false, Ordering::SeqCst);
    if let Some(p) = lock(&state.brace.pending).take() {
        p.cancel.notify_one();
    }
}

#[tauri::command]
pub fn brace_pair_close(
    webview: Webview,
    state: State<'_, Arc<AppState>>,
) -> Result<Value, String> {
    require_main(&webview)?;
    close_pairing(&state);
    refresh(&state);
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn brace_pair_respond(
    webview: Webview,
    state: State<'_, Arc<AppState>>,
    approve: bool,
) -> Result<Value, String> {
    require_main(&webview)?;
    let decide = lock(&state.brace.pending)
        .as_mut()
        .and_then(|p| p.decide.take());
    match decide {
        Some(tx) => {
            let _ = tx.send(approve);
            Ok(snapshot(&state))
        }
        None => Err("This request has ended".into()),
    }
}

#[tauri::command]
pub fn brace_forget(
    webview: Webview,
    state: State<'_, Arc<AppState>>,
    key: String,
) -> Result<Value, String> {
    require_main(&webview)?;
    let gone = with_store(&state, |s| {
        let gone = s.forget(&key);
        if gone {
            save(&state, s);
        }
        gone
    });
    if gone {
        end_phone(&state, &key);
    }
    refresh(&state);
    Ok(snapshot(&state))
}

#[tauri::command]
pub fn brace_rename(
    webview: Webview,
    state: State<'_, Arc<AppState>>,
    key: String,
    name: String,
) -> Result<Value, String> {
    require_main(&webview)?;
    let name = super::clean_phone_name(&name);
    with_store(&state, |s| {
        if let Some(p) = s.phones.iter_mut().find(|p| p.phone_id == key) {
            p.name = name;
            save(&state, s);
        }
    });
    super::emit(&state);
    Ok(snapshot(&state))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_qr_carries_no_address_and_parses() {
        let qr = qr_payload(
            "00112233445566778899aabbccddeeff",
            &[7; 32],
            &[8; 32],
            "Studio Mac",
        );
        let json: Value = serde_json::from_str(qr.strip_prefix("0xio-brace:").unwrap()).unwrap();
        assert_eq!(json["p"], "0xio-phone-v2");
        assert_eq!(json["c"], "wifi");
        assert_eq!(json["t"].as_str().unwrap().len(), 64);
        assert_eq!(json.as_object().unwrap().len(), 6);
    }
}
