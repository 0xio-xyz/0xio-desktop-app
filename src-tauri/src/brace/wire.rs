// Protocol 0xio-phone-v2, mirrored in 0xio-app-ios; both test against tests/brace-vectors.json.

use aes_gcm::aead::{Aead, Payload};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

pub const PROTOCOL: &str = "0xio-phone-v2";
pub const SERVICE: &str = "_0xio-brace._tcp";
pub const WINDOW_SECS: u64 = 600;
pub const MAX_HANDSHAKE: usize = 4096;
pub const MAX_FRAME: usize = 8 << 20;
pub const MAX_JSON: usize = 64 << 10;
pub const MAX_BLOBS: usize = 4;
pub const MAX_BLOB: usize = 6 << 20;
const TAG: usize = 16;

pub fn hmac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut m = <HmacSha256 as Mac>::new_from_slice(key).expect("hmac takes any key length");
    for p in parts {
        m.update(p);
    }
    m.finalize().into_bytes().into()
}

pub fn equal(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub fn hkdf(ikm: &[u8], salt: &[u8], info: &[u8], len: usize) -> Vec<u8> {
    let prk = hmac(salt, &[ikm]);
    let mut out = Vec::with_capacity(len);
    let mut block: Vec<u8> = Vec::new();
    let mut i = 1u8;
    while out.len() < len {
        block = hmac(&prk, &[&block, info, &[i]]).to_vec();
        out.extend_from_slice(&block);
        i += 1;
    }
    out.truncate(len);
    out
}

fn split64(bytes: Vec<u8>) -> ([u8; 32], [u8; 32]) {
    let mut a = [0u8; 32];
    let mut b = [0u8; 32];
    a.copy_from_slice(&bytes[..32]);
    b.copy_from_slice(&bytes[32..64]);
    (a, b)
}

pub fn token_proof(token: &[u8; 32], epk: &[u8; 32]) -> [u8; 32] {
    hmac(token, &[b"0xio-brace-token-v1", &[0], epk])
}

pub fn pair_name(token: &[u8; 32]) -> String {
    hex(&hmac(token, &[b"0xio-brace-pair-name-v1"])[..16])
}

pub fn window(unix_secs: u64) -> u64 {
    unix_secs / WINDOW_SECS
}

pub fn session_name(secret: &[u8; 32], w: u64) -> String {
    hex(&hmac(secret, &[b"0xio-brace-name-v1", &[0], &w.to_be_bytes()])[..16])
}

pub fn transcript(
    desktop_id: &str,
    phone_id: &str,
    kd: &[u8; 32],
    ep: &[u8; 32],
    ed: &[u8; 32],
    token: &[u8; 32],
) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(PROTOCOL.as_bytes());
    h.update([0]);
    h.update(desktop_id.as_bytes());
    h.update([0]);
    h.update(phone_id.as_bytes());
    h.update([0]);
    h.update(kd);
    h.update(ep);
    h.update(ed);
    h.update(token);
    h.finalize().into()
}

pub struct Paired {
    pub code: String,
    pub secret: [u8; 32],
    pub to_desktop: [u8; 32],
    pub to_phone: [u8; 32],
}

pub fn paired(s1: &[u8; 32], s2: &[u8; 32], t: &[u8; 32], ep: &[u8; 32], ed: &[u8; 32]) -> Paired {
    let ikm = [s1.as_slice(), s2.as_slice()].concat();
    let c = hmac(&ikm, &[b"0xio-brace-code-v1", &[0], t]);
    let n = u32::from_be_bytes([c[0], c[1], c[2], c[3]]) % 1_000_000;
    let digits = format!("{:06}", n);
    let secret = hmac(&ikm, &[b"0xio-brace-secret-v1", &[0], t]);
    let salt = [ep.as_slice(), ed.as_slice()].concat();
    let (to_desktop, to_phone) = split64(hkdf(&secret, &salt, b"0xio-brace-pair-v1", 64));
    Paired {
        code: format!("{} {}", &digits[..3], &digits[3..]),
        secret,
        to_desktop,
        to_phone,
    }
}

pub fn who(secret: &[u8; 32], np: &[u8; 32]) -> [u8; 16] {
    let mut out = [0u8; 16];
    out.copy_from_slice(&hmac(secret, &[b"0xio-brace-who-v1", &[0], np])[..16]);
    out
}

pub fn auth(secret: &[u8; 32], role: &str, np: &[u8; 32], nd: &[u8; 32]) -> [u8; 32] {
    hmac(
        secret,
        &[b"0xio-brace-auth-v1", &[0], role.as_bytes(), &[0], np, nd],
    )
}

pub fn session_keys(secret: &[u8; 32], np: &[u8; 32], nd: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let salt = [np.as_slice(), nd.as_slice()].concat();
    split64(hkdf(secret, &salt, b"0xio-brace-session-v1", 64))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{:02x}", b)).collect()
}

pub fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    crate::ws::ws_auth::unhex::<N>(s)
}

pub const TO_DESKTOP: u8 = 0x01;
pub const TO_PHONE: u8 = 0x02;

pub struct Sealer {
    cipher: Aes256Gcm,
    dir: u8,
    counter: u64,
}

impl Sealer {
    pub fn new(key: &[u8; 32], dir: u8) -> Self {
        Self {
            cipher: Aes256Gcm::new(key.into()),
            dir,
            counter: 0,
        }
    }

    #[cfg(test)]
    fn at(key: &[u8; 32], dir: u8, counter: u64) -> Self {
        Self {
            cipher: Aes256Gcm::new(key.into()),
            dir,
            counter,
        }
    }

    fn nonce(&self) -> [u8; 12] {
        let mut n = [0u8; 12];
        n[0] = self.dir;
        n[4..].copy_from_slice(&self.counter.to_be_bytes());
        n
    }

    pub fn seal(&mut self, body: &[u8]) -> Option<Vec<u8>> {
        let n = body.len() + TAG;
        if n > MAX_FRAME {
            return None;
        }
        let len = (n as u32).to_be_bytes();
        let nonce = self.nonce();
        let sealed = self
            .cipher
            .encrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: body,
                    aad: &len,
                },
            )
            .ok()?;
        self.counter += 1;
        let mut frame = Vec::with_capacity(4 + n);
        frame.extend_from_slice(&len);
        frame.extend_from_slice(&sealed);
        Some(frame)
    }

    /// `payload` is the frame without its length prefix.
    pub fn open(&mut self, payload: &[u8]) -> Option<Vec<u8>> {
        if payload.len() < TAG || payload.len() > MAX_FRAME {
            return None;
        }
        let len = (payload.len() as u32).to_be_bytes();
        let nonce = self.nonce();
        let body = self
            .cipher
            .decrypt(
                Nonce::from_slice(&nonce),
                Payload {
                    msg: payload,
                    aad: &len,
                },
            )
            .ok()?;
        self.counter += 1;
        Some(body)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub json: Value,
    pub blobs: Vec<Vec<u8>>,
}

impl Message {
    pub fn new(json: Value) -> Self {
        Self {
            json,
            blobs: Vec::new(),
        }
    }

    pub fn blob(&self, field: &str) -> Option<&[u8]> {
        let i = self.json.get(field)?.get("$b")?.as_u64()? as usize;
        self.blobs.get(i).map(|b| b.as_slice())
    }

    pub fn str(&self, field: &str) -> Option<&str> {
        self.json.get(field)?.as_str()
    }

    pub fn encode(&self) -> Option<Vec<u8>> {
        let json = serde_json::to_vec(&self.json).ok()?;
        if json.len() > MAX_JSON
            || self.blobs.len() > MAX_BLOBS
            || self.blobs.iter().any(|b| b.len() > MAX_BLOB)
        {
            return None;
        }
        let mut out = Vec::with_capacity(
            4 + json.len() + self.blobs.iter().map(|b| 4 + b.len()).sum::<usize>(),
        );
        out.extend_from_slice(&(json.len() as u32).to_be_bytes());
        out.extend_from_slice(&json);
        for b in &self.blobs {
            out.extend_from_slice(&(b.len() as u32).to_be_bytes());
            out.extend_from_slice(b);
        }
        Some(out)
    }

    pub fn decode(body: &[u8]) -> Option<Self> {
        let take = |at: usize| -> Option<usize> {
            let b = body.get(at..at + 4)?;
            Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
        };
        let j = take(0)?;
        if j > MAX_JSON {
            return None;
        }
        let json: Value = serde_json::from_slice(body.get(4..4 + j)?).ok()?;
        if !json.is_object() {
            return None;
        }
        let mut at = 4 + j;
        let mut blobs = Vec::new();
        while at < body.len() {
            if blobs.len() == MAX_BLOBS {
                return None;
            }
            let m = take(at)?;
            if m > MAX_BLOB {
                return None;
            }
            blobs.push(body.get(at + 4..at + 4 + m)?.to_vec());
            at += 4 + m;
        }
        Some(Self { json, blobs })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ws::ws_auth::x25519_shared;
    use curve25519_dalek::montgomery::MontgomeryPoint;

    fn vectors() -> Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/brace-vectors.json");
        serde_json::from_slice(&std::fs::read(path).expect("vectors")).expect("json")
    }

    fn b32(v: &Value, path: &[&str]) -> [u8; 32] {
        unhex::<32>(at(v, path)).expect("32 bytes")
    }

    fn at<'a>(v: &'a Value, path: &[&str]) -> &'a str {
        path.iter().fold(v, |v, k| &v[*k]).as_str().expect("string")
    }

    fn bytes(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    fn pk(sk: [u8; 32]) -> [u8; 32] {
        MontgomeryPoint::mul_base_clamped(sk).to_bytes()
    }

    #[test]
    fn pairing_matches_the_vectors() {
        let v = vectors();
        let sd = b32(&v, &["keys", "desktop_static_sk"]);
        let ep_sk = b32(&v, &["keys", "phone_ephemeral_sk"]);
        let ed_sk = b32(&v, &["keys", "desktop_ephemeral_sk"]);
        let (kd, ep, ed) = (pk(sd), pk(ep_sk), pk(ed_sk));
        assert_eq!(hex(&kd), at(&v, &["keys", "desktop_static_pk"]));
        assert_eq!(hex(&ep), at(&v, &["keys", "phone_ephemeral_pk"]));
        assert_eq!(hex(&ed), at(&v, &["keys", "desktop_ephemeral_pk"]));

        let token = b32(&v, &["pairing", "token"]);
        assert_eq!(pair_name(&token), at(&v, &["pairing", "pair_service_name"]));
        assert_eq!(
            hex(&token_proof(&token, &ep)),
            at(&v, &["pairing", "token_proof"])
        );

        let s1 = x25519_shared(sd, ep).unwrap();
        let s2 = x25519_shared(ed_sk, ep).unwrap();
        assert_eq!(s1, x25519_shared(ep_sk, kd).unwrap());
        assert_eq!(hex(&s1), at(&v, &["pairing", "shared_static"]));
        assert_eq!(hex(&s2), at(&v, &["pairing", "shared_ephemeral"]));

        let t = transcript(
            at(&v, &["pairing", "desktop_id"]),
            at(&v, &["pairing", "phone_id"]),
            &kd,
            &ep,
            &ed,
            &token,
        );
        assert_eq!(hex(&t), at(&v, &["pairing", "transcript"]));
        let p = paired(&s1, &s2, &t, &ep, &ed);
        assert_eq!(p.code, at(&v, &["pairing", "code"]));
        assert_eq!(hex(&p.secret), at(&v, &["pairing", "secret"]));
        assert_eq!(
            hex(&p.to_desktop),
            at(&v, &["pairing", "pair_key_phone_to_desktop"])
        );
        assert_eq!(
            hex(&p.to_phone),
            at(&v, &["pairing", "pair_key_desktop_to_phone"])
        );
    }

    #[test]
    fn session_matches_the_vectors() {
        let v = vectors();
        let secret = b32(&v, &["pairing", "secret"]);
        let w = v["session"]["window"].as_u64().unwrap();
        assert_eq!(
            session_name(&secret, w),
            at(&v, &["session", "service_name_window"])
        );
        assert_eq!(
            session_name(&secret, w - 1),
            at(&v, &["session", "service_name_prev"])
        );
        assert_eq!(
            session_name(&secret, w + 1),
            at(&v, &["session", "service_name_next"])
        );
        let np = b32(&v, &["session", "nonce_phone"]);
        let nd = b32(&v, &["session", "nonce_desktop"]);
        assert_eq!(hex(&who(&secret, &np)), at(&v, &["session", "who"]));
        assert_eq!(
            hex(&auth(&secret, "desktop", &np, &nd)),
            at(&v, &["session", "proof_desktop"])
        );
        assert_eq!(
            hex(&auth(&secret, "phone", &np, &nd)),
            at(&v, &["session", "proof_phone"])
        );
        let (to_desktop, to_phone) = session_keys(&secret, &np, &nd);
        assert_eq!(
            hex(&to_desktop),
            at(&v, &["session", "key_phone_to_desktop"])
        );
        assert_eq!(hex(&to_phone), at(&v, &["session", "key_desktop_to_phone"]));
    }

    #[test]
    fn frames_match_the_vectors() {
        let v = vectors();
        for f in v["frames"].as_array().unwrap() {
            let key = b32(&v, &["session", f["key"].as_str().unwrap()]);
            let dir = f["dir"].as_u64().unwrap() as u8;
            let counter = f["counter"].as_u64().unwrap();
            let body = bytes(f["body"].as_str().unwrap());
            let frame = bytes(f["frame"].as_str().unwrap());
            let sealer = Sealer::at(&key, dir, counter);
            assert_eq!(hex(&sealer.nonce()), f["nonce"].as_str().unwrap());
            assert_eq!(Sealer::at(&key, dir, counter).seal(&body).unwrap(), frame);
            assert_eq!(
                Sealer::at(&key, dir, counter).open(&frame[4..]).unwrap(),
                body
            );
            assert!(Sealer::at(&key, dir, counter + 1)
                .open(&frame[4..])
                .is_none());
            let msg = Message::decode(&body).unwrap();
            assert_eq!(Message::decode(&msg.encode().unwrap()).unwrap(), msg);
        }
        let blobs = Message::decode(&bytes(v["frames"][1]["body"].as_str().unwrap())).unwrap();
        assert_eq!(blobs.blobs.len(), 2);
        assert_eq!(blobs.blob("cipher"), Some(blobs.blobs[0].as_slice()));
        assert_eq!(blobs.blob("blinding"), Some(blobs.blobs[1].as_slice()));
        assert_eq!(blobs.str("amount"), Some("1000000"));
    }

    #[test]
    fn the_pubkey_hash_matches() {
        let v = vectors();
        let digest = Sha256::digest(bytes(at(&v, &["pubkey_hash", "pubkey"])));
        assert_eq!(hex(&digest), at(&v, &["pubkey_hash", "sha256"]));
        assert_eq!(hex(&digest[..8]), at(&v, &["pubkey_hash", "fp8"]));
    }

    #[test]
    fn a_tampered_or_oversized_frame_is_refused() {
        let key = [7u8; 32];
        let mut frame = Sealer::new(&key, TO_PHONE).seal(b"hello").unwrap();
        let last = frame.len() - 1;
        frame[last] ^= 1;
        assert!(Sealer::new(&key, TO_PHONE).open(&frame[4..]).is_none());
        assert!(Sealer::new(&key, TO_DESKTOP)
            .open(&Sealer::new(&key, TO_PHONE).seal(b"x").unwrap()[4..])
            .is_none());
        let mut too_many = Message::new(serde_json::json!({}));
        too_many.blobs = vec![vec![0]; MAX_BLOBS + 1];
        assert!(too_many.encode().is_none());
        assert!(Message::decode(&[0, 0, 0, 2, b'[', b']']).is_none());
    }

    #[test]
    fn hkdf_matches_rfc_5869_case_1() {
        let okm = hkdf(
            &[0x0b; 22],
            &bytes("000102030405060708090a0b0c"),
            &bytes("f0f1f2f3f4f5f6f7f8f9"),
            42,
        );
        assert_eq!(
            hex(&okm),
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        );
    }
}
