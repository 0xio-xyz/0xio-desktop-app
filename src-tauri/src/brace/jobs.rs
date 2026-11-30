use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use curve25519_dalek::scalar::Scalar;
use pvac_handler::Context;
use pvac_rs::core::types::{Cipher, PubKey, RRule, SecKey};
use pvac_rs::ops::encrypt::attach_pedersen_commitments;
use pvac_rs::ops::verify_zero_circuit::{
    check_amount_provable, prove_amount, prove_amount_with_pubkey, ProofKind,
};
use pvac_rs::proofs::bulletproofs::ProofPolicy;
use pvac_rs::serialize::format::{
    deserialize_cipher, deserialize_pubkey, serialize_bound_range_proof, serialize_pubkey,
    serialize_zero_proof_raw,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use super::wire::{hex, Message};

pub const RESULT_TTL: Duration = Duration::from_secs(600);
const PUBKEY_CACHE: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fail {
    BadRequest,
    NoContext,
    NeedPubkey,
    Failed,
}

impl Fail {
    pub fn code(self) -> &'static str {
        match self {
            Fail::BadRequest => "bad_request",
            Fail::NoContext => "no_context",
            Fail::NeedPubkey => "need_pubkey",
            Fail::Failed => "failed",
        }
    }
}

pub fn ok(id: u64, mut fields: Value, blobs: Vec<Vec<u8>>) -> Message {
    fields["t"] = json!("ok");
    fields["id"] = json!(id);
    Message {
        json: fields,
        blobs,
    }
}

pub fn err(id: u64, code: &str) -> Message {
    Message::new(json!({ "t": "err", "id": id, "code": code }))
}

pub fn pubkey_hash(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn fingerprint(ctx: &Context) -> String {
    hex(&Sha256::digest(serialize_pubkey(&ctx.pk))[..8])
}

pub fn context(master: &[u8]) -> Option<Context> {
    let mut m: [u8; 32] = master.try_into().ok()?;
    let (ctx, _) = Context::from_master(&m);
    m.zeroize();
    Some(ctx)
}

#[derive(Default)]
pub struct PubkeyCache {
    order: Vec<String>,
    keys: HashMap<String, Arc<Vec<u8>>>,
}

impl PubkeyCache {
    pub fn get(&mut self, hash: &str) -> Option<Arc<Vec<u8>>> {
        let bytes = self.keys.get(hash)?.clone();
        self.order.retain(|h| h != hash);
        self.order.push(hash.to_string());
        Some(bytes)
    }

    pub fn put(&mut self, bytes: Vec<u8>) -> String {
        let hash = pubkey_hash(&bytes);
        self.order.retain(|h| *h != hash);
        self.order.push(hash.clone());
        self.keys.insert(hash.clone(), Arc::new(bytes));
        while self.order.len() > PUBKEY_CACHE {
            let gone = self.order.remove(0);
            self.keys.remove(&gone);
        }
        hash
    }
}

#[derive(Default)]
pub struct Results {
    done: HashMap<(String, String), (Instant, Message)>,
}

impl Results {
    pub fn keep(&mut self, phone: &str, job: &str, reply: Message, now: Instant) {
        self.sweep(now);
        self.done
            .insert((phone.to_string(), job.to_string()), (now, reply));
    }

    pub fn get(&mut self, phone: &str, job: &str, now: Instant) -> Option<Message> {
        self.sweep(now);
        self.done
            .get(&(phone.to_string(), job.to_string()))
            .map(|(_, m)| m.clone())
    }

    pub fn forget_phone(&mut self, phone: &str) {
        self.done.retain(|(p, _), _| p != phone);
    }

    fn sweep(&mut self, now: Instant) {
        self.done
            .retain(|_, (at, _)| now.duration_since(*at) < RESULT_TTL);
    }
}

pub fn is_job(s: &str) -> bool {
    crate::ws::ws_auth::is_id(s)
}

fn policy(msg: &Message) -> Result<ProofPolicy, Fail> {
    msg.json
        .get("policy")
        .and_then(Value::as_i64)
        .and_then(ProofPolicy::from_bits)
        .ok_or(Fail::BadRequest)
}

fn amount(msg: &Message) -> Result<u64, Fail> {
    msg.str("amount")
        .and_then(|s| s.parse::<u64>().ok())
        .ok_or(Fail::BadRequest)
}

fn ensure_pcs(pk: &PubKey, sk: &SecKey, ct: &mut Cipher) {
    if ct
        .l
        .iter()
        .any(|l| l.rule == RRule::Base && l.pc.len() != ct.slots)
    {
        attach_pedersen_commitments(pk, sk, ct);
    }
}

/// The bytes `pvac_prove_amount` writes for the same arguments.
pub fn prove(ctx: &Context, msg: &Message, registered: Option<&[u8]>) -> Result<Vec<u8>, Fail> {
    let kind = msg
        .json
        .get("kind")
        .and_then(Value::as_i64)
        .and_then(ProofKind::from_code)
        .ok_or(Fail::BadRequest)?;
    let policy = policy(msg)?;
    let amount = amount(msg)?;
    let cipher = msg.blob("cipher").ok_or(Fail::BadRequest)?;
    let blinding = msg
        .blob("blinding")
        .filter(|b| b.len() == 32)
        .ok_or(Fail::BadRequest)?;
    let foreign = match registered {
        Some(bytes) => Some(deserialize_pubkey(bytes).map_err(|_| Fail::BadRequest)?),
        None => None,
    };
    let proving = foreign.as_ref().unwrap_or(&ctx.pk);
    let mut ct = deserialize_cipher(cipher).map_err(|_| Fail::BadRequest)?;
    ensure_pcs(proving, &ctx.sk, &mut ct);
    let mut blind = [0u8; 32];
    blind.copy_from_slice(blinding);
    let scalar = Scalar::from_bytes_mod_order(blind);
    blind.zeroize();
    let zp = match &foreign {
        Some(pk) => {
            prove_amount_with_pubkey(pk, &ctx.pk, &ctx.sk, &ct, amount, &scalar, kind, policy)
        }
        None => check_amount_provable(&ctx.pk, &ct, kind)
            .map(|_| prove_amount(&ctx.pk, &ctx.sk, &ct, amount, &scalar, kind, policy)),
    }
    .map_err(|_| Fail::Failed)?;
    Ok(if kind == ProofKind::Range {
        serialize_bound_range_proof(&zp)
    } else {
        serialize_zero_proof_raw(&zp)
    })
}

pub fn key_owner(ctx: &Context, msg: &Message) -> Result<Value, Fail> {
    let policy = policy(msg)?;
    let address = msg
        .str("address")
        .filter(|a| !a.is_empty())
        .ok_or(Fail::BadRequest)?;
    let owner = pvac_rs::ops::migration::build_key_owner_proof(&ctx.pk, &ctx.sk, address, policy);
    serde_json::from_str(&owner.to_json()).map_err(|_| Fail::Failed)
}

pub fn migration(ctx: &Context, msg: &Message, registered: &[u8]) -> Result<Value, Fail> {
    let policy = policy(msg)?;
    let amount = amount(msg)?;
    let source = msg.str("source").ok_or(Fail::BadRequest)?;
    let old = deserialize_pubkey(registered).map_err(|_| Fail::BadRequest)?;
    let m = pvac_rs::ops::migration::build_cipher_proof_migration(
        &old, &ctx.pk, &ctx.sk, source, amount, policy,
    )
    .map_err(|_| Fail::Failed)?;
    serde_json::from_str(&m.to_json()).map_err(|_| Fail::Failed)
}

pub fn checks_pubkey(bytes: &[u8]) -> bool {
    deserialize_pubkey(bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cache_drops_the_least_recently_used() {
        let mut c = PubkeyCache::default();
        let first = c.put(vec![0]);
        for i in 1..PUBKEY_CACHE as u8 {
            c.put(vec![i]);
        }
        assert!(c.get(&first).is_some());
        c.put(vec![200]);
        assert!(c.get(&first).is_some());
        assert!(c.get(&pubkey_hash(&[1])).is_none());
        assert_eq!(c.keys.len(), PUBKEY_CACHE);
    }

    #[test]
    fn results_expire_and_go_with_the_phone() {
        let t0 = Instant::now();
        let mut r = Results::default();
        r.keep("p", "j", err(1, "failed"), t0);
        assert!(r.get("p", "j", t0 + Duration::from_secs(599)).is_some());
        assert!(r.get("p", "j", t0 + RESULT_TTL).is_none());
        r.keep("p", "j", err(1, "failed"), t0);
        r.forget_phone("p");
        assert!(r.get("p", "j", t0).is_none());
    }

    #[test]
    fn a_proof_for_a_bad_request_is_refused() {
        let msg = Message::new(json!({ "kind": 9, "policy": 0, "amount": "1" }));
        let ctx = context(&[1u8; 32]).unwrap();
        assert_eq!(prove(&ctx, &msg, None), Err(Fail::BadRequest));
        assert_eq!(
            key_owner(&ctx, &Message::new(json!({ "policy": 0, "address": "" }))),
            Err(Fail::BadRequest)
        );
    }

    #[test]
    fn a_remote_proof_matches_the_local_call() {
        use pvac_rs::ops::encrypt::enc_value;
        let ctx = context(&[3u8; 32]).unwrap();
        let ct = enc_value(&ctx.pk, &ctx.sk, 42);
        let cipher = pvac_rs::serialize::format::serialize_cipher(&ct);
        let msg = Message {
            json: json!({ "kind": 0, "policy": 0, "amount": "42", "cipher": { "$b": 0 }, "blinding": { "$b": 1 } }),
            blobs: vec![cipher, vec![5u8; 32]],
        };
        let proof = prove(&ctx, &msg, None).unwrap();
        let zp = pvac_rs::serialize::format::deserialize_zero_proof_raw(&proof).unwrap();
        let commit = pvac_rs::proofs::ristretto_map::bp_pedersen_commit(
            &Scalar::from(42u64),
            &Scalar::from_bytes_mod_order([5u8; 32]),
        )
        .compress();
        let mut ct = deserialize_cipher(&msg.blobs[0]).unwrap();
        ensure_pcs(&ctx.pk, &ctx.sk, &mut ct);
        assert!(pvac_rs::ops::verify_zero_circuit::verify_amount(
            &ctx.pk,
            &ct,
            &zp,
            &commit,
            ProofKind::Amount,
            ProofPolicy::from_bits(0).unwrap()
        ));
    }
}
