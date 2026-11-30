use std::collections::HashSet;
use std::sync::Mutex;

use tauri::{AppHandle, Manager, Webview};

use crate::guard::ipc_guard::require_main;
use crate::tlog;

const LOCAL_HOSTS: &[&str] = &["localhost", "127.0.0.1"];
const INVALID: &str = "Invalid endpoint URL";

/// The origin a custom AI endpoint is reached at: any https host, plain http only on this computer.
fn endpoint_origin(raw: &str) -> Result<String, String> {
    let url = url::Url::parse(raw.trim()).map_err(|_| INVALID.to_string())?;
    let host = url.host_str().ok_or(INVALID)?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(INVALID.into());
    }
    match url.scheme() {
        "https" => {}
        "http" if LOCAL_HOSTS.contains(&host) => {}
        "http" => return Err("An endpoint on another computer must use https".into()),
        _ => return Err(INVALID.into()),
    }
    Ok(url.origin().ascii_serialization())
}

/// The app window's http scope lists fixed hosts only; the user's own endpoint is added here, one
/// origin at a time, for the life of the process.
#[tauri::command]
pub fn ai_allow_endpoint(webview: Webview, app: AppHandle, url: String) -> Result<(), String> {
    require_main(&webview)?;
    let origin = endpoint_origin(&url)?;
    static GRANTED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    let mut granted = GRANTED.lock().unwrap_or_else(|e| e.into_inner());
    let granted = granted.get_or_insert_with(HashSet::new);
    if granted.contains(&origin) {
        return Ok(());
    }
    app.add_capability(
        tauri::ipc::CapabilityBuilder::new(format!("ai-endpoint-{}", granted.len()))
            .window("main")
            .permission_scoped(
                "http:default",
                vec![serde_json::json!({ "url": format!("{origin}/*") })],
                vec![],
            ),
    )
    .map_err(|e| e.to_string())?;
    tlog!("[ai] custom endpoint allowed: {origin}");
    granted.insert(origin);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::endpoint_origin;

    #[test]
    fn https_anywhere_and_plain_http_only_here() {
        assert_eq!(endpoint_origin("https://llm.example/v1").as_deref(), Ok("https://llm.example"));
        assert_eq!(endpoint_origin(" https://llm.example:8443/v1/ ").as_deref(), Ok("https://llm.example:8443"));
        assert_eq!(endpoint_origin("http://localhost:8080/v1").as_deref(), Ok("http://localhost:8080"));
        assert_eq!(endpoint_origin("http://127.0.0.1:5000").as_deref(), Ok("http://127.0.0.1:5000"));
        for refused in [
            "http://llm.example/v1",
            "http://192.168.1.4:8080",
            "http://localhost.llm.example",
            "https://user:pw@llm.example",
            "file:///etc/hosts",
            "ftp://llm.example",
            "javascript:alert(1)",
            "llm.example/v1",
            "",
        ] {
            assert!(endpoint_origin(refused).is_err(), "{refused}");
        }
    }
}
