use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use curve25519_dalek::montgomery::MontgomeryPoint;
use pvac_handler::Context;
use serde_json::{json, Value};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, Notify};

use super::carrier::{self, Advert, Iface};
use super::jobs::{self, Fail, PubkeyCache};
use super::wire::{self, equal, hex, unhex, Message, Sealer, TO_DESKTOP, TO_PHONE};
use super::{
    clean_phone_name, emit, lock, now_secs, save, set_net, with_store, Net, Session, Stage,
    TOKEN_TTL,
};
use crate::state::AppState;
use crate::tlog;
use crate::ws::ws_auth::{is_id, random32, x25519_keypair, x25519_shared};

const HANDSHAKE: Duration = Duration::from_secs(5);
const SILENCE: Duration = Duration::from_secs(45);
const TICK: Duration = Duration::from_secs(5);
const TXT: &[u8] = b"\x03v=2";

pub async fn run(state: Arc<AppState>, stop: Arc<Notify>) {
    loop {
        let Some(iface) = carrier::pick(&carrier::interfaces()) else {
            set_net(&state, Net::NoWifi, None);
            tokio::select! {
                _ = stop.notified() => return,
                _ = tokio::time::sleep(TICK) => continue,
            }
        };
        let listener = match TcpListener::bind((iface.addr, 0)).await {
            Ok(l) => l,
            Err(e) => {
                tlog!("[brace] Could not listen on {}: {}", iface.name, e);
                set_net(&state, Net::NoWifi, None);
                tokio::select! {
                    _ = stop.notified() => return,
                    _ = tokio::time::sleep(TICK) => continue,
                }
            }
        };
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        tlog!("[brace] Listening on {} port {}", iface.name, port);
        set_net(&state, Net::Listening, Some(iface.name.clone()));
        let mut adverts: HashMap<String, Advert> = HashMap::new();
        loop {
            super::sweep(&state);
            sync_adverts(&state, &iface, port, &mut adverts);
            tokio::select! {
                _ = stop.notified() => {
                    tlog!("[brace] Listener closed");
                    return;
                }
                _ = state.brace.names_changed.notified() => {}
                _ = tokio::time::sleep(TICK) => {
                    if carrier::pick(&carrier::interfaces()).as_ref() != Some(&iface) {
                        tlog!("[brace] {} changed, listening again", iface.name);
                        break;
                    }
                }
                accepted = listener.accept() => {
                    if let Ok((stream, peer)) = accepted {
                        admit(&state, &iface, stream, peer);
                    }
                }
            }
        }
    }
}

fn wanted_names(state: &AppState) -> Vec<String> {
    let now = Instant::now();
    let mut names: Vec<String> = lock(&state.brace.pending)
        .as_ref()
        .filter(|p| p.live(now))
        .map(|p| wire::pair_name(&p.token))
        .into_iter()
        .collect();
    let w = wire::window(now_secs());
    with_store(state, |s| {
        names.extend(
            s.phones
                .iter()
                .filter_map(|p| p.secret())
                .map(|secret| wire::session_name(&secret, w)),
        );
    });
    names
}

fn sync_adverts(state: &AppState, iface: &Iface, port: u16, adverts: &mut HashMap<String, Advert>) {
    let wanted = wanted_names(state);
    adverts.retain(|name, _| wanted.contains(name));
    for name in wanted {
        if adverts.contains_key(&name) {
            continue;
        }
        match carrier::advertise(iface, &name, wire::SERVICE, port, TXT) {
            Some(a) => {
                adverts.insert(name, a);
            }
            None => tlog!("[brace] Could not register a service name"),
        }
    }
}

fn admit(state: &Arc<AppState>, iface: &Iface, stream: TcpStream, peer: SocketAddr) {
    let inside = matches!(peer.ip(), IpAddr::V4(v4) if iface.holds(v4));
    if !inside || lock(&state.brace.backoff).blocked(Instant::now()) {
        return;
    }
    let _ = stream.set_nodelay(true);
    let st = state.clone();
    tauri::async_runtime::spawn(async move {
        let outcome = conn(&st, stream).await;
        if outcome == Err(Refused) {
            lock(&st.brace.backoff).fail(Instant::now());
        }
    });
}

#[derive(Debug, PartialEq, Eq)]
struct Refused;

async fn read_frame<R: AsyncRead + Unpin>(r: &mut R, max: usize) -> Option<Vec<u8>> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len).await.ok()?;
    let n = u32::from_be_bytes(len) as usize;
    if n > max {
        return None;
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf).await.ok()?;
    Some(buf)
}

async fn read_plain<R: AsyncRead + Unpin>(r: &mut R) -> Option<Value> {
    let bytes = read_frame(r, wire::MAX_HANDSHAKE).await?;
    serde_json::from_slice::<Value>(&bytes)
        .ok()
        .filter(Value::is_object)
}

async fn write_plain<W: AsyncWrite + Unpin>(w: &mut W, v: &Value) -> Option<()> {
    let body = serde_json::to_vec(v).ok()?;
    let mut frame = (body.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(&body);
    w.write_all(&frame).await.ok()
}

async fn read_sealed<R: AsyncRead + Unpin>(r: &mut R, rx: &mut Sealer) -> Option<Message> {
    let payload = read_frame(r, wire::MAX_FRAME).await?;
    Message::decode(&rx.open(&payload)?)
}

async fn write_sealed<W: AsyncWrite + Unpin>(
    w: &mut W,
    tx: &mut Sealer,
    m: &Message,
) -> Option<()> {
    let frame = tx.seal(&m.encode()?)?;
    w.write_all(&frame).await.ok()
}

async fn conn(state: &Arc<AppState>, mut stream: TcpStream) -> Result<(), Refused> {
    let deadline = tokio::time::Instant::now() + HANDSHAKE;
    let permit = tokio::time::timeout_at(deadline, state.brace.handshake.acquire())
        .await
        .map_err(|_| Refused)?
        .map_err(|_| Refused)?;
    let first = tokio::time::timeout_at(deadline, read_plain(&mut stream))
        .await
        .ok()
        .flatten()
        .ok_or(Refused)?;
    if first.get("v").and_then(Value::as_u64) != Some(2) {
        return Err(Refused);
    }
    match first.get("t").and_then(Value::as_str) {
        Some("pair_hello") => pair(state, stream, &first, deadline, permit).await,
        Some("hello") => session(state, stream, &first, deadline, permit).await,
        _ => Err(Refused),
    }
}

fn set_stage(state: &AppState, stage: Stage) {
    if let Some(p) = lock(&state.brace.pending).as_mut() {
        p.stage = stage;
    }
    emit(state);
}

async fn pair(
    state: &Arc<AppState>,
    mut stream: TcpStream,
    hello: &Value,
    deadline: tokio::time::Instant,
    permit: tokio::sync::SemaphorePermit<'_>,
) -> Result<(), Refused> {
    let (desktop_id, sd) = with_store(state, |s| (s.desktop_id.clone(), s.static_sk()));
    let field = |k: &str| hello.get(k).and_then(Value::as_str).unwrap_or("");
    let phone_id = field("phone").to_string();
    let ep = unhex::<32>(field("epk")).ok_or(Refused)?;
    let proof = unhex::<32>(field("proof")).ok_or(Refused)?;
    if field("d") != desktop_id || !is_id(&phone_id) {
        return Err(Refused);
    }
    let (token, cancel) = {
        let mut pending = lock(&state.brace.pending);
        let p = pending
            .as_mut()
            .filter(|p| p.live(Instant::now()))
            .ok_or(Refused)?;
        if !equal(&wire::token_proof(&p.token, &ep), &proof) {
            return Err(Refused);
        }
        p.used = true;
        (p.token, p.cancel.clone())
    };
    state.brace.names_changed.notify_one();
    let (ed_sk, ed) = x25519_keypair();
    let s1 = x25519_shared(sd, ep).ok_or(Refused)?;
    let s2 = x25519_shared(ed_sk, ep).ok_or(Refused)?;
    let kd = MontgomeryPoint::mul_base_clamped(sd).to_bytes();
    tokio::time::timeout_at(
        deadline,
        write_plain(
            &mut stream,
            &json!({ "t": "pair_hello_ok", "epk": hex(&ed) }),
        ),
    )
    .await
    .ok()
    .flatten()
    .ok_or(Refused)?;
    drop(permit);
    lock(&state.brace.backoff).ok();

    let t = wire::transcript(&desktop_id, &phone_id, &kd, &ep, &ed, &token);
    let keys = wire::paired(&s1, &s2, &t, &ep, &ed);
    let mut rx = Sealer::new(&keys.to_desktop, TO_DESKTOP);
    let mut tx = Sealer::new(&keys.to_phone, TO_PHONE);
    let (mut rd, mut wr) = stream.into_split();
    set_stage(
        state,
        Stage::Code {
            code: keys.code.clone(),
        },
    );

    let picked = tokio::select! {
        m = tokio::time::timeout(TOKEN_TTL, read_sealed(&mut rd, &mut rx)) => m.ok().flatten(),
        _ = cancel.notified() => None,
    };
    let name = match picked {
        Some(m) if m.str("t") == Some("pair_picked") => {
            clean_phone_name(m.str("name").unwrap_or(""))
        }
        _ => {
            let _ =
                write_sealed(&mut wr, &mut tx, &Message::new(json!({ "t": "pair_stop" }))).await;
            set_stage(state, Stage::Stopped);
            return Ok(());
        }
    };

    let (decide_tx, decide_rx) = oneshot::channel();
    if let Some(p) = lock(&state.brace.pending).as_mut() {
        p.decide = Some(decide_tx);
    }
    set_stage(
        state,
        Stage::Review {
            code: keys.code.clone(),
            name: name.clone(),
        },
    );
    let braced = tokio::select! {
        d = decide_rx => d.unwrap_or(false),
        _ = cancel.notified() => false,
        _ = tokio::time::sleep(TOKEN_TTL) => false,
        _ = read_sealed(&mut rd, &mut rx) => false,
    };
    if !braced {
        let _ = write_sealed(&mut wr, &mut tx, &Message::new(json!({ "t": "pair_stop" }))).await;
        set_stage(state, Stage::Stopped);
        return Ok(());
    }
    let done = Message::new(json!({ "t": "pair_done", "name": super::computer_name() }));
    if write_sealed(&mut wr, &mut tx, &done).await.is_none() {
        set_stage(state, Stage::Stopped);
        return Ok(());
    }
    with_store(state, |s| {
        s.add(&phone_id, &name, &keys.secret, now_secs());
        save(state, s);
    });
    tlog!("[brace] Braced {}", name);
    set_stage(state, Stage::Braced { name });
    super::refresh(state);
    Ok(())
}

async fn session(
    state: &Arc<AppState>,
    mut stream: TcpStream,
    hello: &Value,
    deadline: tokio::time::Instant,
    permit: tokio::sync::SemaphorePermit<'_>,
) -> Result<(), Refused> {
    let field = |k: &str| hello.get(k).and_then(Value::as_str).unwrap_or("");
    let who = unhex::<16>(field("who")).ok_or(Refused)?;
    let np = unhex::<32>(field("n")).ok_or(Refused)?;
    let phone = with_store(state, |s| s.by_who(&who, &np).cloned()).ok_or(Refused)?;
    let secret = phone.secret().ok_or(Refused)?;
    let nd = random32();
    let hello_ok = json!({ "t": "hello_ok", "n": hex(&nd), "proof": hex(&wire::auth(&secret, "desktop", &np, &nd)) });
    tokio::time::timeout_at(deadline, write_plain(&mut stream, &hello_ok))
        .await
        .ok()
        .flatten()
        .ok_or(Refused)?;
    let prove = tokio::time::timeout_at(deadline, read_plain(&mut stream))
        .await
        .ok()
        .flatten()
        .ok_or(Refused)?;
    let proof = prove
        .get("proof")
        .and_then(Value::as_str)
        .and_then(unhex::<32>)
        .ok_or(Refused)?;
    if prove.get("t").and_then(Value::as_str) != Some("prove")
        || !equal(&proof, &wire::auth(&secret, "phone", &np, &nd))
    {
        return Err(Refused);
    }
    drop(permit);
    lock(&state.brace.backoff).ok();
    with_store(state, |s| {
        if s.touch(&phone.phone_id, now_secs()) {
            save(state, s);
        }
    });

    let (to_desktop, to_phone) = wire::session_keys(&secret, &np, &nd);
    let id = state.brace.conn_id();
    let close = Arc::new(Notify::new());
    lock(&state.brace.sessions).insert(
        id,
        Session {
            phone_id: phone.phone_id.clone(),
            close: close.clone(),
            busy: None,
        },
    );
    tlog!("[brace] {} connected", phone.name);
    emit(state);
    serve(
        state,
        stream,
        &phone.phone_id,
        id,
        close,
        Sealer::new(&to_desktop, TO_DESKTOP),
        Sealer::new(&to_phone, TO_PHONE),
    )
    .await;
    lock(&state.brace.sessions).remove(&id);
    tlog!("[brace] {} disconnected", phone.name);
    emit(state);
    Ok(())
}

struct Live {
    ctx: Option<Arc<Context>>,
    keys: PubkeyCache,
    running: Option<String>,
}

type Done = (String, Message);

#[allow(clippy::too_many_arguments)]
async fn serve(
    state: &Arc<AppState>,
    stream: TcpStream,
    phone_id: &str,
    id: u64,
    close: Arc<Notify>,
    mut rx: Sealer,
    mut tx: Sealer,
) {
    let (mut rd, mut wr) = stream.into_split();
    let (in_tx, mut in_rx) = mpsc::channel::<Message>(4);
    let (out_tx, mut out_rx) = mpsc::channel::<Message>(8);
    let (done_tx, mut done_rx) = mpsc::channel::<Done>(2);
    let reader = tauri::async_runtime::spawn(async move {
        while let Some(m) = read_sealed(&mut rd, &mut rx).await {
            if in_tx.send(m).await.is_err() {
                break;
            }
        }
    });
    let writer = tauri::async_runtime::spawn(async move {
        while let Some(m) = out_rx.recv().await {
            if write_sealed(&mut wr, &mut tx, &m).await.is_none() {
                break;
            }
        }
    });

    let mut live = Live {
        ctx: None,
        keys: PubkeyCache::default(),
        running: None,
    };
    let mut last = tokio::time::Instant::now();
    loop {
        let idle = live.running.is_none();
        tokio::select! {
            _ = close.notified() => break,
            m = in_rx.recv() => {
                let Some(m) = m else { break };
                last = tokio::time::Instant::now();
                match handle(state, phone_id, id, &mut live, m, &done_tx).await {
                    Next::Reply(reply) => {
                        if out_tx.send(reply).await.is_err() {
                            break;
                        }
                    }
                    Next::Later => {}
                    Next::Bye => break,
                }
            }
            done = done_rx.recv() => {
                let Some((job, reply)) = done else { break };
                if live.running.as_deref() == Some(job.as_str()) {
                    live.running = None;
                    set_busy(state, id, None);
                }
                last = tokio::time::Instant::now();
                if out_tx.send(reply).await.is_err() {
                    break;
                }
            }
            _ = tokio::time::sleep_until(last + SILENCE), if idle => break,
        }
    }
    live.ctx = None;
    reader.abort();
    drop(out_tx);
    let _ = writer.await;
}

fn set_busy(state: &AppState, id: u64, busy: Option<&'static str>) {
    if let Some(s) = lock(&state.brace.sessions).get_mut(&id) {
        s.busy = busy;
    }
    if let Some(handle) = state.app_handle.get() {
        let _ = tauri::Emitter::emit(handle, "brace-computing-changed", super::busy_phone(state));
    }
    emit(state);
}

enum Next {
    Reply(Message),
    Later,
    Bye,
}

async fn handle(
    state: &Arc<AppState>,
    phone_id: &str,
    conn: u64,
    live: &mut Live,
    m: Message,
    done: &mpsc::Sender<Done>,
) -> Next {
    let id = m.json.get("id").and_then(Value::as_u64).unwrap_or(0);
    match m.str("t").unwrap_or("") {
        "ping" => Next::Reply(jobs::ok(
            id,
            json!({ "version": env!("CARGO_PKG_VERSION") }),
            Vec::new(),
        )),
        "bye" => Next::Bye,
        "init" => {
            live.ctx = None;
            let Some(master) = m
                .blob("master")
                .filter(|b| b.len() == 32)
                .map(|b| b.to_vec())
            else {
                return Next::Reply(jobs::err(id, Fail::BadRequest.code()));
            };
            let made = tauri::async_runtime::spawn_blocking(move || jobs::context(&master))
                .await
                .ok()
                .flatten();
            match made {
                Some(ctx) => {
                    let fp = jobs::fingerprint(&ctx);
                    live.ctx = Some(Arc::new(ctx));
                    Next::Reply(jobs::ok(id, json!({ "pubkey_fp": fp }), Vec::new()))
                }
                None => Next::Reply(jobs::err(id, Fail::Failed.code())),
            }
        }
        "put_pubkey" => {
            let Some(bytes) = m.blob("pubkey").map(|b| b.to_vec()) else {
                return Next::Reply(jobs::err(id, Fail::BadRequest.code()));
            };
            let (bytes, good) = tauri::async_runtime::spawn_blocking(move || {
                let good = jobs::checks_pubkey(&bytes);
                (bytes, good)
            })
            .await
            .unwrap_or((Vec::new(), false));
            if !good {
                return Next::Reply(jobs::err(id, Fail::BadRequest.code()));
            }
            let hash = jobs::pubkey_hash(&bytes);
            if let Some(disk) = super::disk_keys(state) {
                disk.put(&hash, &bytes);
            }
            live.keys.put(bytes);
            Next::Reply(jobs::ok(id, json!({ "pubkey_hash": hash }), Vec::new()))
        }
        "fetch" => {
            let job = m.str("job").unwrap_or("");
            Next::Reply(
                lock(&state.brace.results)
                    .get(phone_id, job, Instant::now())
                    .unwrap_or_else(|| jobs::err(id, "unknown_job")),
            )
        }
        kind @ ("prove" | "key_owner" | "migration") => {
            let job = m.str("job").filter(|j| jobs::is_job(j)).map(str::to_string);
            let Some(job) = job else {
                return Next::Reply(jobs::err(id, Fail::BadRequest.code()));
            };
            if let Some(kept) = lock(&state.brace.results).get(phone_id, &job, Instant::now()) {
                return Next::Reply(kept);
            }
            if live.running.is_some() {
                return Next::Reply(jobs::err(id, "busy"));
            }
            let Some(ctx) = live.ctx.clone() else {
                return Next::Reply(keep(
                    state,
                    phone_id,
                    &job,
                    jobs::err(id, Fail::NoContext.code()),
                ));
            };
            let wants_key = kind == "migration" || m.json.get("pubkey_hash").is_some();
            let registered = if wants_key {
                let Some(hash) = m.str("pubkey_hash").map(str::to_string) else {
                    return Next::Reply(keep(
                        state,
                        phone_id,
                        &job,
                        jobs::err(id, Fail::BadRequest.code()),
                    ));
                };
                match registered_key(state, live, &hash) {
                    Some(bytes) => Some(bytes),
                    None => return Next::Reply(jobs::err(id, Fail::NeedPubkey.code())),
                }
            } else {
                None
            };
            live.running = Some(job.clone());
            set_busy(state, conn, Some(job_label(kind, &m)));
            start(
                state.clone(),
                phone_id.to_string(),
                job,
                kind.to_string(),
                id,
                ctx,
                m,
                registered,
                done.clone(),
            );
            Next::Later
        }
        _ => Next::Reply(jobs::err(id, Fail::BadRequest.code())),
    }
}

fn job_label(kind: &str, m: &Message) -> &'static str {
    match (kind, m.json.get("kind").and_then(Value::as_i64)) {
        ("key_owner", _) => "key_owner",
        ("migration", _) => "migration",
        (_, Some(1)) => "refresh",
        (_, Some(2)) => "range",
        (_, Some(3)) => "history",
        _ => "amount",
    }
}

fn keep(state: &AppState, phone_id: &str, job: &str, reply: Message) -> Message {
    lock(&state.brace.results).keep(phone_id, job, reply.clone(), Instant::now());
    reply
}

fn registered_key(state: &AppState, live: &mut Live, hash: &str) -> Option<Arc<Vec<u8>>> {
    if let Some(bytes) = live.keys.get(hash) {
        return Some(bytes);
    }
    let bytes = super::disk_keys(state)?.get(hash)?;
    live.keys.put(bytes);
    live.keys.get(hash)
}

#[allow(clippy::too_many_arguments)]
fn start(
    state: Arc<AppState>,
    phone_id: String,
    job: String,
    kind: String,
    id: u64,
    ctx: Arc<Context>,
    m: Message,
    registered: Option<Arc<Vec<u8>>>,
    done: mpsc::Sender<Done>,
) {
    state.begin_compute();
    tauri::async_runtime::spawn(async move {
        let t0 = Instant::now();
        let reply = tauri::async_runtime::spawn_blocking(move || {
            crate::pvac::proof_pool::install(|| {
                let key = registered.as_deref().map(|b| b.as_slice());
                match kind.as_str() {
                    "prove" => jobs::prove(&ctx, &m, key)
                        .map(|proof| jobs::ok(id, json!({ "proof": { "$b": 0 } }), vec![proof])),
                    "key_owner" => jobs::key_owner(&ctx, &m)
                        .map(|r| jobs::ok(id, json!({ "result": r }), Vec::new())),
                    _ => match key {
                        Some(k) => jobs::migration(&ctx, &m, k)
                            .map(|r| jobs::ok(id, json!({ "result": r }), Vec::new())),
                        None => Err(Fail::BadRequest),
                    },
                }
                .unwrap_or_else(|f| jobs::err(id, f.code()))
            })
        })
        .await
        .unwrap_or_else(|_| jobs::err(id, Fail::Failed.code()));
        state.end_compute();
        tlog!("[brace] Job done in {} ms", t0.elapsed().as_millis());
        lock(&state.brace.results).keep(&phone_id, &job, reply.clone(), Instant::now());
        let _ = done.send((job, reply)).await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn frames_over_the_limit_are_refused_before_reading() {
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(&((wire::MAX_HANDSHAKE as u32) + 1).to_be_bytes())
            .await
            .unwrap();
        assert!(read_plain(&mut b).await.is_none());
    }

    #[tokio::test]
    async fn sealed_messages_cross_a_stream() {
        let (mut a, mut b) = tokio::io::duplex(1 << 16);
        let key = [4u8; 32];
        let mut tx = Sealer::new(&key, TO_PHONE);
        let mut rx = Sealer::new(&key, TO_PHONE);
        let m = Message {
            json: json!({ "t": "ok", "id": 1, "proof": { "$b": 0 } }),
            blobs: vec![vec![9; 1000]],
        };
        write_sealed(&mut a, &mut tx, &m).await.unwrap();
        write_sealed(&mut a, &mut tx, &m).await.unwrap();
        assert_eq!(read_sealed(&mut b, &mut rx).await, Some(m.clone()));
        assert_eq!(read_sealed(&mut b, &mut rx).await, Some(m));
    }

    #[test]
    fn the_txt_record_is_v2() {
        assert_eq!(TXT, b"\x03v=2");
    }

    async fn served(state: &Arc<AppState>) -> TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let st = state.clone();
        tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let _ = conn(&st, stream).await;
        });
        TcpStream::connect(addr).await.unwrap()
    }

    async fn stage_becomes(state: &AppState, want: impl Fn(&Stage) -> bool) -> Stage {
        for _ in 0..200 {
            if let Some(s) = lock(&state.brace.pending)
                .as_ref()
                .map(|p| p.stage.clone())
                .filter(|s| want(s))
            {
                return s;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("stage never came");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_phone_pairs_then_proves_over_a_session() {
        let state = AppState::new();
        let (desktop_id, sd) = with_store(&state, |s| (s.desktop_id.clone(), s.static_sk()));
        let kd = MontgomeryPoint::mul_base_clamped(sd).to_bytes();
        let token = random32();
        *lock(&state.brace.pending) = Some(super::super::Pending {
            token,
            created: Instant::now(),
            used: false,
            stage: Stage::Waiting,
            decide: None,
            cancel: Arc::new(Notify::new()),
        });

        let mut s = served(&state).await;
        let phone_id = hex(&random32()[..16]);
        let (ep_sk, ep) = x25519_keypair();
        let hello = json!({ "t": "pair_hello", "v": 2, "d": desktop_id, "phone": phone_id, "epk": hex(&ep), "proof": hex(&wire::token_proof(&token, &ep)) });
        write_plain(&mut s, &hello).await.unwrap();
        let ok = read_plain(&mut s).await.unwrap();
        let ed = unhex::<32>(ok["epk"].as_str().unwrap()).unwrap();
        let t = wire::transcript(&desktop_id, &phone_id, &kd, &ep, &ed, &token);
        let keys = wire::paired(
            &x25519_shared(ep_sk, kd).unwrap(),
            &x25519_shared(ep_sk, ed).unwrap(),
            &t,
            &ep,
            &ed,
        );
        assert_eq!(
            stage_becomes(&state, |s| matches!(s, Stage::Code { .. })).await,
            Stage::Code {
                code: keys.code.clone()
            }
        );
        let mut tx = Sealer::new(&keys.to_desktop, TO_DESKTOP);
        let mut rx = Sealer::new(&keys.to_phone, TO_PHONE);
        write_sealed(
            &mut s,
            &mut tx,
            &Message::new(json!({ "t": "pair_picked", "name": "iPhone 15" })),
        )
        .await
        .unwrap();
        stage_becomes(&state, |s| matches!(s, Stage::Review { .. })).await;
        lock(&state.brace.pending)
            .as_mut()
            .unwrap()
            .decide
            .take()
            .unwrap()
            .send(true)
            .unwrap();
        let done = read_sealed(&mut s, &mut rx).await.unwrap();
        assert_eq!(done.str("t"), Some("pair_done"));
        let secret = with_store(&state, |st| st.phones[0].secret().unwrap());
        assert_eq!(secret, keys.secret);
        assert!(with_store(&state, |st| st.phones[0].name == "iPhone 15"));

        let reuse = {
            let mut s2 = served(&state).await;
            write_plain(&mut s2, &hello).await.unwrap();
            read_plain(&mut s2).await
        };
        assert!(reuse.is_none(), "a used token pairs once");
        lock(&state.brace.backoff).ok();

        let mut s = served(&state).await;
        let np = random32();
        write_plain(
            &mut s,
            &json!({ "t": "hello", "v": 2, "who": hex(&wire::who(&secret, &np)), "n": hex(&np) }),
        )
        .await
        .unwrap();
        let ok = read_plain(&mut s).await.unwrap();
        let nd = unhex::<32>(ok["n"].as_str().unwrap()).unwrap();
        assert_eq!(
            ok["proof"].as_str().unwrap(),
            hex(&wire::auth(&secret, "desktop", &np, &nd))
        );
        write_plain(
            &mut s,
            &json!({ "t": "prove", "proof": hex(&wire::auth(&secret, "phone", &np, &nd)) }),
        )
        .await
        .unwrap();
        let (to_desktop, to_phone) = wire::session_keys(&secret, &np, &nd);
        let mut tx = Sealer::new(&to_desktop, TO_DESKTOP);
        let mut rx = Sealer::new(&to_phone, TO_PHONE);
        let ask = |m: Value, blobs: Vec<Vec<u8>>| Message { json: m, blobs };

        let job = hex(&random32()[..16]);
        let master = [6u8; 32];
        let early = ask(
            json!({ "t": "key_owner", "id": 1, "job": hex(&random32()[..16]), "address": "oct1", "policy": 0 }),
            vec![],
        );
        write_sealed(&mut s, &mut tx, &early).await.unwrap();
        assert_eq!(
            read_sealed(&mut s, &mut rx).await.unwrap().str("code"),
            Some("no_context")
        );

        write_sealed(
            &mut s,
            &mut tx,
            &ask(
                json!({ "t": "init", "id": 2, "master": { "$b": 0 } }),
                vec![master.to_vec()],
            ),
        )
        .await
        .unwrap();
        let init = read_sealed(&mut s, &mut rx).await.unwrap();
        let (local, _) = Context::from_master(&master);
        assert_eq!(
            init.str("pubkey_fp"),
            Some(jobs::fingerprint(&local).as_str())
        );

        let cipher = pvac_rs::serialize::format::serialize_cipher(
            &pvac_rs::ops::encrypt::enc_value(&local.pk, &local.sk, 7),
        );
        let prove = ask(
            json!({ "t": "prove", "id": 3, "job": job, "kind": 0, "policy": 0, "amount": "7", "cipher": { "$b": 0 }, "blinding": { "$b": 1 } }),
            vec![cipher, vec![2u8; 32]],
        );
        write_sealed(&mut s, &mut tx, &prove).await.unwrap();
        let proved = read_sealed(&mut s, &mut rx).await.unwrap();
        assert_eq!(proved.str("t"), Some("ok"));
        assert!(!proved.blob("proof").unwrap().is_empty());

        write_sealed(
            &mut s,
            &mut tx,
            &ask(json!({ "t": "fetch", "id": 4, "job": job }), vec![]),
        )
        .await
        .unwrap();
        assert_eq!(read_sealed(&mut s, &mut rx).await.unwrap(), proved);

        let missing = ask(
            json!({ "t": "prove", "id": 5, "job": hex(&random32()[..16]), "kind": 0, "policy": 0, "amount": "7", "pubkey_hash": "00".repeat(32), "cipher": { "$b": 0 }, "blinding": { "$b": 1 } }),
            vec![vec![0], vec![2u8; 32]],
        );
        write_sealed(&mut s, &mut tx, &missing).await.unwrap();
        assert_eq!(
            read_sealed(&mut s, &mut rx).await.unwrap().str("code"),
            Some("need_pubkey")
        );

        write_sealed(
            &mut s,
            &mut tx,
            &ask(json!({ "t": "ping", "id": 6 }), vec![]),
        )
        .await
        .unwrap();
        assert_eq!(
            read_sealed(&mut s, &mut rx).await.unwrap().str("version"),
            Some(env!("CARGO_PKG_VERSION"))
        );
        assert_eq!(lock(&state.brace.sessions).len(), 1);
        write_sealed(
            &mut s,
            &mut tx,
            &ask(json!({ "t": "bye", "id": 7 }), vec![]),
        )
        .await
        .unwrap();
        assert!(read_sealed(&mut s, &mut rx).await.is_none());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_wrong_session_proof_is_refused() {
        let state = AppState::new();
        with_store(&state, |s| {
            s.add(&"ab".repeat(16), "iPhone", &[5; 32], now_secs())
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let st = state.clone();
        let served = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            conn(&st, stream).await
        });
        let mut s = TcpStream::connect(addr).await.unwrap();
        let np = random32();
        write_plain(
            &mut s,
            &json!({ "t": "hello", "v": 2, "who": hex(&wire::who(&[5; 32], &np)), "n": hex(&np) }),
        )
        .await
        .unwrap();
        read_plain(&mut s).await.unwrap();
        write_plain(&mut s, &json!({ "t": "prove", "proof": "00".repeat(32) }))
            .await
            .unwrap();
        assert_eq!(served.await.unwrap(), Err(Refused));
        assert!(lock(&state.brace.sessions).is_empty());
    }
}
