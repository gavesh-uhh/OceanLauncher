//! Native, safe-Rust GTA VI ASAV/JSAV save editor.
//!
//! No game keys are embedded in this repository. Users can fetch or import
//! keys locally into `<local_root>/save-keys.json` (verified by SHA-256 fingerprint).

use crate::catalog::Catalog;
use crate::{save_manager, store, ServiceError};
use aes::Aes256;
use ctr::cipher::{KeyIvInit, StreamCipher};
use ocean_core::settings::Settings;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

pub const EXPECTED_KEY_FINGERPRINT: &str =
    "b988fa760a79070220eefecbf274a5fc549f49d4d983a1d54cb6ac878ec09ebb";

const COMMUNITY_KEY_URL: &str =
    "https://raw.githubusercontent.com/alfizari/GTA-6-Save-decrypt/main/gta6_save_tool.py";

pub const HDR: usize = 0x170;
pub const TAG: usize = 32;
pub const JOAAT_SEED: u32 = 0x4BF6_72ED;
pub const FLAGS_EXPECTED: u32 = 0x180;
const OFF_CHECKSUM: usize = 0x160;

// JSAV section hashes
const SEC_INV: u32 = 0xD3F5_9A5E;
const SEC_STAT: u32 = 0x0635_CBD9;
const SEC_LEDGER: u32 = 0x6296_C122;
const SEC_PLAYER: u32 = 0xE528_FE31;

// Inventory item/slot hashes
const ITEM_CURRENCY_CASH: u32 = 0x7C40_7083;
const ITEM_BANK_CHECKING: u32 = 0x33D9_3B8C;
const ITEM_BANK_SAVINGS: u32 = 0x3CC1_25DE;
const SLOT_POCKET_CASH: u32 = 0xF824_8DC6;
const SLOT_POCKET_CASH_ALT: u32 = 0x187E_5E80;

const CHECKING_BOXES: &[(u32, i64)] = &[
    (0x2645_7C8E, 15_000),
    (0x3389_4998, 85_000),
    (0x00FC_0216, 400_000),
    (0xDB44_180C, 1_500_000),
];

const SAVINGS_BOXES: &[(u32, i64)] = &[
    (0xCFEF_DCF1, 5_000),
    (0xB84A_2DA6, 95_000),
    (0xA61B_8949, 400_000),
    (0x6AB8_1283, 500_000),
    (0x88E6_4EDF, 1_000_000),
];

pub const CASH_MAX: i64 = 20_000;
pub const HEALTH_MAX: f32 = 200.0;
pub const ARMOR_MAX: f32 = 100.0;

// ---------------------------------------------------------------------------
// Key management
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SaveKeys {
    pub aes_key_hex: String,
    pub aes_counter_hex: String,
    pub inner_state: [u32; 8],
    pub outer_state: [u32; 8],
}

impl SaveKeys {
    pub fn aes_key(&self) -> Result<[u8; 32], ServiceError> {
        let bytes = decode_hex(&self.aes_key_hex)?;
        bytes
            .try_into()
            .map_err(|_| ServiceError::Invalid("AES key must be 32 bytes".to_owned()))
    }

    pub fn aes_counter(&self) -> Result<[u8; 16], ServiceError> {
        let bytes = decode_hex(&self.aes_counter_hex)?;
        bytes
            .try_into()
            .map_err(|_| ServiceError::Invalid("AES counter must be 16 bytes".to_owned()))
    }
}

pub fn keys_path(local_root: &Path) -> PathBuf {
    local_root.join("save-keys.json")
}

pub fn keys_fingerprint(keys: &SaveKeys) -> Result<String, ServiceError> {
    let mut hasher = Sha256::new();
    hasher.update(b"save-garage xbox keys v1\0");
    hasher.update(keys.aes_key()?);
    hasher.update(keys.aes_counter()?);
    for w in keys.inner_state {
        hasher.update(w.to_be_bytes());
    }
    for w in keys.outer_state {
        hasher.update(w.to_be_bytes());
    }
    Ok(encode_hex(&hasher.finalize()))
}

pub fn load_keys(local_root: &Path) -> Option<SaveKeys> {
    let raw = fs::read_to_string(keys_path(local_root)).ok()?;
    let keys: SaveKeys = serde_json::from_str(raw.trim_start_matches('\u{feff}')).ok()?;
    if keys.aes_key().is_ok() && keys.aes_counter().is_ok() {
        Some(keys)
    } else {
        None
    }
}

pub fn save_keys(local_root: &Path, keys: &SaveKeys) -> Result<(), ServiceError> {
    let text = serde_json::to_string_pretty(keys).unwrap_or_else(|_| "{}".to_owned());
    store::atomic_write(&keys_path(local_root), text.as_bytes())
}

pub fn parse_keys_from_bytes(raw: &[u8]) -> Result<SaveKeys, ServiceError> {
    let text = String::from_utf8_lossy(raw);
    let trimmed = text.trim_start_matches('\u{feff}').trim();

    if trimmed.starts_with('{') {
        let keys: SaveKeys = serde_json::from_str(trimmed)
            .map_err(|e| ServiceError::Invalid(format!("Invalid key JSON: {e}")))?;
        keys.aes_key()?;
        keys.aes_counter()?;
        return Ok(keys);
    }

    // Parse Python constants (SAVE_KEY, INITIAL_COUNTER, INNER_STATE, OUTER_STATE)
    let aes_key_bytes = parse_py_bytes_const(&text, "SAVE_KEY")
        .or_else(|_| parse_py_bytes_const(&text, "AES_KEY"))?;
    let aes_ctr_bytes = parse_py_bytes_const(&text, "INITIAL_COUNTER")
        .or_else(|_| parse_py_bytes_const(&text, "AES_COUNTER"))?;
    let inner_state = parse_py_u32_tuple(&text, "INNER_STATE")?;
    let outer_state = parse_py_u32_tuple(&text, "OUTER_STATE")?;

    if aes_key_bytes.len() != 32 {
        return Err(ServiceError::Invalid(format!(
            "SAVE_KEY must be 32 bytes (got {})",
            aes_key_bytes.len()
        )));
    }
    if aes_ctr_bytes.len() != 16 {
        return Err(ServiceError::Invalid(format!(
            "INITIAL_COUNTER must be 16 bytes (got {})",
            aes_ctr_bytes.len()
        )));
    }

    Ok(SaveKeys {
        aes_key_hex: encode_hex(&aes_key_bytes),
        aes_counter_hex: encode_hex(&aes_ctr_bytes),
        inner_state,
        outer_state,
    })
}

fn parse_py_bytes_const(text: &str, name: &str) -> Result<Vec<u8>, ServiceError> {
    let pat_fromhex = format!(r#"(?m)^\s*{name}\s*=\s*bytes\.fromhex\(\s*['"]([0-9a-fA-F\s]+)['"]\s*\)"#);
    if let Ok(re) = Regex::new(&pat_fromhex)
        && let Some(cap) = re.captures(text)
    {
        let clean: String = cap[1].chars().filter(|c| !c.is_whitespace()).collect();
        return decode_hex(&clean);
    }
    let pat_raw = format!(r#"(?m)^\s*{name}\s*=\s*b(['"])((?:\\x[0-9a-fA-F]{{2}}|[^\\])+?)\1"#);
    if let Ok(re) = Regex::new(&pat_raw)
        && let Some(cap) = re.captures(text)
    {
        let s = &cap[2];
        let mut out = Vec::new();
        let bytes = s.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 3 < bytes.len() && bytes[i + 1] == b'x' {
                let hex = std::str::from_utf8(&bytes[i + 2..i + 4])
                    .map_err(|_| ServiceError::Invalid(format!("Bad hex escape in {name}")))?;
                let v = u8::from_str_radix(hex, 16)
                    .map_err(|_| ServiceError::Invalid(format!("Bad hex escape in {name}")))?;
                out.push(v);
                i += 4;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        return Ok(out);
    }
    Err(ServiceError::Invalid(format!("Missing constant {name}")))
}

fn parse_py_u32_tuple(text: &str, name: &str) -> Result<[u32; 8], ServiceError> {
    let pat = format!(r"(?s){name}\s*=\s*[\(\[]([^\)\]]+)[\)\]]");
    let re = Regex::new(&pat).map_err(|e| ServiceError::Invalid(e.to_string()))?;
    let cap = re
        .captures(text)
        .ok_or_else(|| ServiceError::Invalid(format!("Missing constant {name}")))?;
    let num_re = Regex::new(r"0x[0-9a-fA-F]+|\d+").unwrap();
    let mut vals = Vec::new();
    for m in num_re.find_iter(&cap[1]) {
        let tok = m.as_str();
        let v = if let Some(h) = tok.strip_prefix("0x").or_else(|| tok.strip_prefix("0X")) {
            u32::from_str_radix(h, 16)
        } else {
            tok.parse::<u32>()
        }
        .map_err(|_| ServiceError::Invalid(format!("Invalid u32 in {name}: {tok}")))?;
        vals.push(v);
    }
    if vals.len() != 8 {
        return Err(ServiceError::Invalid(format!(
            "{name} must contain 8 u32 values (got {})",
            vals.len()
        )));
    }
    Ok(vals.try_into().unwrap())
}

pub fn fetch_community_keys(local_root: &Path) -> Result<SaveKeys, ServiceError> {
    let resp = ureq::get(COMMUNITY_KEY_URL)
        .set("User-Agent", "OceanLauncher")
        .timeout(std::time::Duration::from_secs(20))
        .call()
        .map_err(|e| ServiceError::Invalid(format!("Failed fetching save keys: {e}")))?;
    let body = resp
        .into_string()
        .map_err(|e| ServiceError::Invalid(format!("Failed reading key response: {e}")))?;
    let keys = parse_keys_from_bytes(body.as_bytes())?;
    let fp = keys_fingerprint(&keys)?;
    if fp != EXPECTED_KEY_FINGERPRINT {
        return Err(ServiceError::Invalid(format!(
            "Key fingerprint mismatch: expected {EXPECTED_KEY_FINGERPRINT}, got {fp}"
        )));
    }
    save_keys(local_root, &keys)?;
    Ok(keys)
}

fn decode_hex(s: &str) -> Result<Vec<u8>, ServiceError> {
    let clean: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if clean.len() % 2 != 0 {
        return Err(ServiceError::Invalid("Hex string must have even length".to_owned()));
    }
    (0..clean.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&clean[i..i + 2], 16)
                .map_err(|_| ServiceError::Invalid("Invalid hex digit".to_owned()))
        })
        .collect()
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

// ---------------------------------------------------------------------------
// Hashing, SHA-256 resume, and LZ4 block codec (pure safe Rust)
// ---------------------------------------------------------------------------

const K256: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_compress(state: &mut [u32; 8], block: &[u8]) {
    let mut w = [0u32; 64];
    for i in 0..16 {
        w[i] = u32::from_be_bytes([
            block[i * 4],
            block[i * 4 + 1],
            block[i * 4 + 2],
            block[i * 4 + 3],
        ]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for i in 0..64 {
        let big_s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ ((!e) & g);
        let t1 = h
            .wrapping_add(big_s1)
            .wrapping_add(ch)
            .wrapping_add(K256[i])
            .wrapping_add(w[i]);
        let big_s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = big_s0.wrapping_add(maj);

        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

pub fn sha256_resume(initial_state: &[u32; 8], message: &[u8]) -> [u8; 32] {
    let mut state = *initial_state;
    let total = 64u64 + message.len() as u64;
    let mut padded = message.to_vec();
    padded.push(0x80);
    let zeros = (56 + 64 - ((total + 1) % 64) as usize) % 64;
    padded.resize(padded.len() + zeros, 0);
    padded.extend_from_slice(&(total.wrapping_mul(8)).to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        sha256_compress(&mut state, chunk);
    }
    let mut out = [0u8; 32];
    for (i, word) in state.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

pub fn save_tag(keys: &SaveKeys, covered: &[u8]) -> [u8; 32] {
    let inner = sha256_resume(&keys.inner_state, covered);
    sha256_resume(&keys.outer_state, &inner)
}

pub fn joaat_signed(data: &[u8], seed: u32) -> u32 {
    let mut x = seed;
    for &c in data {
        x = x.wrapping_add(c as i8 as i32 as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

pub fn joaat(name: &str) -> u32 {
    let mut x = 0u32;
    for &b in name.as_bytes() {
        let lower = b.to_ascii_lowercase();
        x = x.wrapping_add(lower as u32);
        x = x.wrapping_add(x << 10);
        x ^= x >> 6;
    }
    x = x.wrapping_add(x << 3);
    x ^= x >> 11;
    x.wrapping_add(x << 15)
}

#[inline]
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

#[inline]
fn put_u32(b: &mut [u8], at: usize, v: u32) {
    b[at..at + 4].copy_from_slice(&v.to_le_bytes());
}

pub fn header_checksum(hdr: &[u8]) -> u32 {
    let mut h = hdr[..HDR].to_vec();
    h[OFF_CHECKSUM..OFF_CHECKSUM + 4].fill(0);
    joaat_signed(&h, JOAAT_SEED)
}

pub fn lz4_decompress(s: &[u8]) -> Result<Vec<u8>, ServiceError> {
    let mut o: Vec<u8> = Vec::with_capacity(s.len().saturating_mul(4));
    let (mut i, n) = (0usize, s.len());
    while i < n {
        let t = s[i];
        i += 1;
        let mut l = (t >> 4) as usize;
        if l == 15 {
            loop {
                let b = *s
                    .get(i)
                    .ok_or_else(|| ServiceError::Invalid("Truncated LZ4 literal length".to_owned()))?;
                i += 1;
                l += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        let end = i.saturating_add(l).min(n);
        if i < n {
            o.extend_from_slice(&s[i..end]);
        }
        i += l;
        if i >= n {
            break;
        }
        let lo = *s
            .get(i)
            .ok_or_else(|| ServiceError::Invalid("Truncated LZ4 offset".to_owned()))?
            as usize;
        let hi = *s
            .get(i + 1)
            .ok_or_else(|| ServiceError::Invalid("Truncated LZ4 offset".to_owned()))?
            as usize;
        let off = lo | (hi << 8);
        i += 2;
        let mut m = (t & 15) as usize;
        if m == 15 {
            loop {
                let b = *s
                    .get(i)
                    .ok_or_else(|| ServiceError::Invalid("Truncated LZ4 match length".to_owned()))?;
                i += 1;
                m += b as usize;
                if b != 255 {
                    break;
                }
            }
        }
        m += 4;
        if off == 0 || off > o.len() {
            return Err(ServiceError::Invalid(format!("Invalid LZ4 offset {off}")));
        }
        let start = o.len() - off;
        if off >= m {
            o.extend_from_within(start..start + m);
        } else {
            for k in 0..m {
                let b = o[start + k];
                o.push(b);
            }
        }
    }
    Ok(o)
}

pub fn lz4_compress(s: &[u8]) -> Vec<u8> {
    const MIN: usize = 4;
    const TRIES: usize = 256;
    fn push_len(o: &mut Vec<u8>, mut n: usize) {
        while n >= 255 {
            o.push(255);
            n -= 255;
        }
        o.push(n as u8);
    }
    fn sequence(o: &mut Vec<u8>, lit: &[u8], m: Option<(usize, usize)>) {
        let ml = m.map(|(_, len)| len - MIN).unwrap_or(0);
        o.push(((lit.len().min(15) << 4) | ml.min(15)) as u8);
        if lit.len() >= 15 {
            push_len(o, lit.len() - 15);
        }
        o.extend_from_slice(lit);
        if let Some((off, _)) = m {
            o.extend_from_slice(&(off as u16).to_le_bytes());
            if ml >= 15 {
                push_len(o, ml - 15);
            }
        }
    }
    let hash = |i: usize| (u32_at(s, i).wrapping_mul(2_654_435_761) >> 16) as usize;
    let none = usize::MAX;
    let mut head = vec![none; 1 << 16];
    let mut prev = vec![none; s.len()];
    let mut o = Vec::with_capacity(s.len() / 4 + 16);
    let last_start = s.len().saturating_sub(12);
    let last_end = s.len().saturating_sub(5);
    let (mut i, mut lit) = (0usize, 0usize);
    while s.len() > 12 && i <= last_start {
        let mut best = (0usize, 0usize);
        let mut at = head[hash(i)];
        for _ in 0..TRIES {
            if at == none || i - at > 0xFFFF {
                break;
            }
            let len = s[at..]
                .iter()
                .zip(&s[i..last_end])
                .take_while(|(a, b)| a == b)
                .count();
            if len > best.1 {
                best = (i - at, len);
            }
            at = prev[at];
        }
        let step = if best.1 >= MIN { best.1 } else { 1 };
        if step > 1 {
            sequence(&mut o, &s[lit..i], Some(best));
        }
        for k in i..(i + step).min(last_start + 1) {
            let h = hash(k);
            prev[k] = head[h];
            head[h] = k;
        }
        i += step;
        if step > 1 {
            lit = i;
        }
    }
    sequence(&mut o, &s[lit..], None);
    o
}

fn ctr_crypt(keys: &SaveKeys, data: &[u8]) -> Result<Vec<u8>, ServiceError> {
    let key = keys.aes_key()?;
    let iv = keys.aes_counter()?;
    let mut out = data.to_vec();
    let mut cipher = ctr::Ctr128BE::<Aes256>::new_from_slices(&key, &iv)
        .map_err(|e| ServiceError::Invalid(format!("AES-CTR init error: {e}")))?;
    cipher.apply_keystream(&mut out);
    Ok(out)
}

fn pkcs7_unpad(data: &[u8]) -> Option<&[u8]> {
    if data.is_empty() || data.len() % 16 != 0 {
        return None;
    }
    let n = *data.last()? as usize;
    if n == 0 || n > 16 || data[data.len() - n..].iter().any(|&b| b as usize != n) {
        return None;
    }
    Some(&data[..data.len() - n])
}

// ---------------------------------------------------------------------------
// ASAV container
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AsavHeader {
    pub version: u32,
    pub kind: u32,
    pub mode: u32,
    pub flags: u32,
    pub clear: u32,
    pub decoded: u32,
    pub timestamp: u64,
    pub title: String,
    pub slot: String,
    pub checksum: u32,
    pub stored: u32,
    pub checksum_ok: bool,
}

fn utf16_title(b: &[u8]) -> String {
    let units: Vec<u16> = b
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let s: String = char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect();
    s.split('\0').next().unwrap_or("").to_owned()
}

fn encode_utf16_title(title: &str) -> [u8; 0x100] {
    let mut buf = [0u8; 0x100];
    let mut pos = 0usize;
    for unit in title.encode_utf16().take(127) {
        let le = unit.to_le_bytes();
        buf[pos] = le[0];
        buf[pos + 1] = le[1];
        pos += 2;
    }
    buf
}

pub fn parse_header(raw: &[u8]) -> Result<AsavHeader, ServiceError> {
    if raw.len() < HDR || &raw[..4] != b"ASAV" {
        return Err(ServiceError::Invalid("Not a valid ASAV save file".to_owned()));
    }
    let hdr_size = u32_at(raw, 0x14) as usize;
    if hdr_size != HDR {
        return Err(ServiceError::Invalid(format!(
            "Unexpected ASAV header size 0x{hdr_size:X}"
        )));
    }
    let slot_raw = &raw[0x128..0x160];
    let slot_end = slot_raw
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(slot_raw.len());
    let checksum = u32_at(raw, OFF_CHECKSUM);
    Ok(AsavHeader {
        version: u32_at(raw, 0x04),
        kind: u32_at(raw, 0x08),
        mode: u32_at(raw, 0x0C),
        flags: u32_at(raw, 0x10),
        clear: u32_at(raw, 0x18),
        decoded: u32_at(raw, 0x1C),
        timestamp: u64::from_le_bytes(raw[0x20..0x28].try_into().unwrap()),
        title: utf16_title(&raw[0x28..0x128]),
        slot: String::from_utf8_lossy(&slot_raw[..slot_end]).into_owned(),
        checksum,
        stored: u32_at(raw, 0x168),
        checksum_ok: checksum == header_checksum(raw),
    })
}

pub fn decrypt_asav(keys: &SaveKeys, raw: &[u8]) -> Result<(AsavHeader, Vec<u8>), ServiceError> {
    let hdr = parse_header(raw)?;
    if !hdr.checksum_ok {
        return Err(ServiceError::Invalid("ASAV header checksum mismatch".to_owned()));
    }
    if hdr.flags != FLAGS_EXPECTED {
        return Err(ServiceError::Invalid(format!(
            "Unsupported ASAV flags 0x{:X}",
            hdr.flags
        )));
    }
    let stored = hdr.stored as usize;
    if stored < HDR + TAG || stored > raw.len() {
        return Err(ServiceError::Invalid("Truncated ASAV container".to_owned()));
    }
    let covered = &raw[..stored - TAG];
    let got_tag = &raw[stored - TAG..stored];
    let expected_tag = save_tag(keys, covered);
    if got_tag != expected_tag {
        return Err(ServiceError::Invalid(
            "Save integrity tag mismatch (wrong keys or corrupt save)".to_owned(),
        ));
    }
    let plain_padded = ctr_crypt(keys, &raw[HDR..stored - TAG])?;
    let compressed = pkcs7_unpad(&plain_padded)
        .ok_or_else(|| ServiceError::Invalid("Invalid PKCS#7 padding in save".to_owned()))?;
    let clear_len = (hdr.clear as usize).saturating_sub(HDR);
    let lz4_slice = compressed.get(..clear_len).unwrap_or(compressed);
    let jsav = lz4_decompress(lz4_slice)?;
    if jsav.len() < 16 || &jsav[..4] != b"JSAV" {
        return Err(ServiceError::Invalid("Decompressed save body is not JSAV".to_owned()));
    }
    Ok((hdr, jsav))
}

pub fn rebuild_asav(
    keys: &SaveKeys,
    raw: &[u8],
    jsav: &[u8],
    new_title: Option<&str>,
) -> Result<Vec<u8>, ServiceError> {
    let hdr = parse_header(raw)?;
    if hdr.flags != FLAGS_EXPECTED {
        return Err(ServiceError::Invalid(format!(
            "Unsupported ASAV flags 0x{:X}",
            hdr.flags
        )));
    }
    let mut body = lz4_compress(jsav);
    let clear = HDR + body.len();
    let pad = 16 - (body.len() % 16);
    body.resize(body.len() + pad, pad as u8);

    let mut out = raw[..HDR].to_vec();
    if let Some(title) = new_title {
        let encoded = encode_utf16_title(title.trim());
        out[0x28..0x128].copy_from_slice(&encoded);
    }
    put_u32(&mut out, 0x18, clear as u32);
    put_u32(&mut out, 0x1C, (HDR + jsav.len()) as u32);
    put_u32(&mut out, 0x168, (HDR + body.len() + TAG) as u32);
    let csum = header_checksum(&out);
    put_u32(&mut out, OFF_CHECKSUM, csum);

    let enc = ctr_crypt(keys, &body)?;
    out.extend_from_slice(&enc);
    let tag = save_tag(keys, &out);
    out.extend_from_slice(&tag);

    let (check_hdr, check_jsav) = decrypt_asav(keys, &out)?;
    if !check_hdr.checksum_ok || check_jsav != jsav {
        return Err(ServiceError::Invalid(
            "Rebuilt save failed internal round-trip verification".to_owned(),
        ));
    }
    Ok(out)
}

/// Builds the 296-byte (`0x128`) Xbox Save Game Header blob `1` matching blob `0`.
pub fn build_header_file(f0: &[u8]) -> Vec<u8> {
    let mut f1 = vec![0u8; 0x128];
    put_u32(&mut f1, 0x00, 6);
    put_u32(&mut f1, 0x04, f0.len() as u32);
    let h0 = joaat_signed(f0, 0);
    put_u32(&mut f1, 0x08, h0);
    f1[0x10..0x18].copy_from_slice(&f0[0x20..0x28]);
    f1[0x18..0x1C].copy_from_slice(&f0[0x154..0x158]);
    f1[0x1C..0x20].copy_from_slice(&f0[0x18..0x1C]);
    f1[0x20..0x24].copy_from_slice(&f0[0x1C..0x20]);
    f1[0x24..0x124].copy_from_slice(&f0[0x28..0x128]);
    let mut h = 0u32;
    for (a, b) in [
        (0x10, 0x18),
        (0x24, 0x124),
        (0x18, 0x1C),
        (0x1C, 0x20),
        (0x20, 0x24),
        (0x08, 0x0C),
    ] {
        h = joaat_signed(&f1[a..b], h);
    }
    put_u32(&mut f1, 0x0C, h);
    f1
}

// ---------------------------------------------------------------------------
// JSAV section container + precision in-place JSON patcher
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct JsavEntry {
    hash: u32,
}

#[derive(Debug, Clone)]
struct JsavDoc {
    orig_len: usize,
    head: Vec<u8>,
    entries: Vec<JsavEntry>,
    sections: Vec<Vec<u8>>,
    gaps: Vec<Vec<u8>>,
    tail: Vec<u8>,
}

impl JsavDoc {
    fn parse(jsav: &[u8]) -> Result<Self, ServiceError> {
        if jsav.len() < 16 || &jsav[..4] != b"JSAV" {
            return Err(ServiceError::Invalid("Not a JSAV payload".to_owned()));
        }
        let ver = u32_at(jsav, 4);
        if ver != 3 {
            return Err(ServiceError::Invalid(format!("Unsupported JSAV version {ver}")));
        }
        let nc = u32_at(jsav, 8) as usize;
        let ns = u32_at(jsav, 12) as usize;
        let total = nc + ns;
        if total == 0 || 16 + total * 20 > jsav.len() {
            return Err(ServiceError::Invalid("Corrupt JSAV section table".to_owned()));
        }
        let mut entries = Vec::with_capacity(total);
        let mut raw_ranges = Vec::with_capacity(total);
        for k in 0..total {
            let at = 16 + k * 20;
            let hash = u32_at(jsav, at);
            let off = u32_at(jsav, at + 12) as usize;
            let sz = u32_at(jsav, at + 16) as usize;
            if off.saturating_add(sz) > jsav.len() {
                return Err(ServiceError::Invalid(format!(
                    "JSAV section 0x{hash:08x} out of bounds"
                )));
            }
            entries.push(JsavEntry { hash });
            raw_ranges.push((off, off + sz));
        }
        let head = jsav[..raw_ranges[0].0].to_vec();
        let mut sections = Vec::with_capacity(total);
        let mut gaps = Vec::with_capacity(total.saturating_sub(1));
        for k in 0..total {
            let (s, e) = raw_ranges[k];
            sections.push(jsav[s..e].to_vec());
            if k + 1 < total {
                gaps.push(jsav[e..raw_ranges[k + 1].0].to_vec());
            }
        }
        let last_end = raw_ranges.last().unwrap().1;
        let mut tail_end = jsav.len();
        while tail_end > last_end && jsav[tail_end - 1] == 0 {
            tail_end -= 1;
        }
        let tail = jsav[last_end..tail_end].to_vec();
        Ok(Self {
            orig_len: jsav.len(),
            head,
            entries,
            sections,
            gaps,
            tail,
        })
    }

    fn section_index(&self, hash: u32) -> Option<usize> {
        self.entries.iter().position(|e| e.hash == hash)
    }

    fn rebuild(&self) -> Vec<u8> {
        let mut out = self.head.clone();
        for (k, sec) in self.sections.iter().enumerate() {
            let off = out.len() as u32;
            let sz = sec.len() as u32;
            let at = 16 + k * 20;
            put_u32(&mut out, at + 12, off);
            put_u32(&mut out, at + 16, sz);
            out.extend_from_slice(sec);
            if k < self.gaps.len() {
                out.extend_from_slice(&self.gaps[k]);
            }
        }
        out.extend_from_slice(&self.tail);
        let aligned = out.len().div_ceil(4096) * 4096;
        let target_len = self.orig_len.max(aligned);
        out.resize(target_len, 0);
        out
    }
}

/// Finds the byte span `(start, end)` of the value associated with `key` inside `bytes[from..limit]`,
/// optionally only at depth matching the immediate container starting at `from`.
fn find_key_value_span(bytes: &[u8], from: usize, limit: usize, key: &str) -> Option<(usize, usize)> {
    let needle = format!("\"{key}\"");
    let nb = needle.as_bytes();
    let mut i = from;
    while i + nb.len() < limit {
        if bytes[i] == b'"' {
            if bytes[i..].starts_with(nb) {
                let mut p = i + nb.len();
                while p < limit && bytes[p].is_ascii_whitespace() {
                    p += 1;
                }
                if p < limit && bytes[p] == b':' {
                    p += 1;
                    while p < limit && bytes[p].is_ascii_whitespace() {
                        p += 1;
                    }
                    let end = json_value_end(bytes, p, limit)?;
                    return Some((p, end));
                }
            }
            i = skip_json_string(bytes, i, limit)?;
            continue;
        }
        i += 1;
    }
    None
}

fn skip_json_string(bytes: &[u8], start: usize, limit: usize) -> Option<usize> {
    let mut i = start + 1;
    while i < limit {
        match bytes[i] {
            b'\\' => i += 2,
            b'"' => return Some(i + 1),
            _ => i += 1,
        }
    }
    None
}

fn json_value_end(bytes: &[u8], start: usize, limit: usize) -> Option<usize> {
    let &first = bytes.get(start)?;
    match first {
        b'"' => skip_json_string(bytes, start, limit),
        b'[' | b'{' => {
            let mut depth = 0usize;
            let mut i = start;
            while i < limit {
                match bytes[i] {
                    b'"' => {
                        i = skip_json_string(bytes, i, limit)?;
                        continue;
                    }
                    b'[' | b'{' => depth += 1,
                    b']' | b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            return Some(i + 1);
                        }
                    }
                    _ => {}
                }
                i += 1;
            }
            None
        }
        _ => {
            let mut i = start;
            while i < limit
                && !matches!(bytes[i], b',' | b']' | b'}')
                && !bytes[i].is_ascii_whitespace()
            {
                i += 1;
            }
            Some(i)
        }
    }
}

/// Returns the byte spans of each top-level element inside the JSON array `bytes[arr_start..arr_end]`.
fn array_element_spans(bytes: &[u8], arr_start: usize, arr_end: usize) -> Option<Vec<(usize, usize)>> {
    if bytes.get(arr_start) != Some(&b'[') {
        return None;
    }
    let mut out = Vec::new();
    let mut i = arr_start + 1;
    while i < arr_end {
        while i < arr_end && bytes[i].is_ascii_whitespace() {
            i += 1;
        }
        if i >= arr_end || bytes[i] == b']' {
            break;
        }
        let end = json_value_end(bytes, i, arr_end)?;
        out.push((i, end));
        i = end;
        while i < arr_end && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
    }
    Some(out)
}

/// Replaces multiple non-overlapping `(start, end, replacement)` byte spans cleanly.
fn apply_byte_replacements(buf: &[u8], mut reps: Vec<(usize, usize, String)>) -> Vec<u8> {
    reps.sort_by_key(|(s, _, _)| *s);
    let mut out = Vec::with_capacity(buf.len() + 64);
    let mut cursor = 0usize;
    for (s, e, text) in reps {
        if s < cursor || e > buf.len() {
            continue;
        }
        out.extend_from_slice(&buf[cursor..s]);
        out.extend_from_slice(text.as_bytes());
        cursor = e;
    }
    out.extend_from_slice(&buf[cursor..]);
    out
}

/// Finds the byte span of an object's key strictly at the object's top level.
fn find_direct_key_span(bytes: &[u8], obj_start: usize, obj_end: usize, key: &str) -> Option<(usize, usize)> {
    if bytes.get(obj_start) != Some(&b'{') {
        return None;
    }
    let mut i = obj_start + 1;
    while i < obj_end {
        while i < obj_end && (bytes[i].is_ascii_whitespace() || bytes[i] == b',') {
            i += 1;
        }
        if i >= obj_end || bytes[i] == b'}' {
            break;
        }
        if bytes[i] != b'"' {
            return None;
        }
        let k_end = skip_json_string(bytes, i, obj_end)?;
        let k_str = std::str::from_utf8(&bytes[i + 1..k_end - 1]).ok()?;
        let mut p = k_end;
        while p < obj_end && bytes[p].is_ascii_whitespace() {
            p += 1;
        }
        if bytes.get(p) != Some(&b':') {
            return None;
        }
        p += 1;
        while p < obj_end && bytes[p].is_ascii_whitespace() {
            p += 1;
        }
        let v_end = json_value_end(bytes, p, obj_end)?;
        if k_str == key {
            return Some((p, v_end));
        }
        i = v_end;
    }
    None
}

// ---------------------------------------------------------------------------
// Editable save domain model
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SaveSlotSummary {
    pub slot: String,
    pub version: u32,
    pub version_dir: PathBuf,
    pub title: String,
    pub timestamp: u64,
    pub size: u64,
}

#[derive(Debug, Clone)]
pub struct EditableSave {
    pub summary: SaveSlotSummary,
    pub cash: i64,
    pub cash_max: i64,
    pub checking: i64,
    pub checking_max: i64,
    pub savings: i64,
    pub savings_max: i64,
    pub health: Option<f32>,
    pub armor: Option<f32>,
    pub position: Option<(f32, f32, f32)>,
}

#[derive(Debug, Clone)]
pub struct SaveEdits {
    pub title: String,
    pub cash: i64,
    pub checking: i64,
    pub savings: i64,
    pub health: Option<f32>,
    pub armor: Option<f32>,
}

#[derive(Debug, Clone)]
pub struct CommitOutcome {
    pub slot: String,
    pub old_version: u32,
    pub new_version: u32,
    pub backup_dir: PathBuf,
}

#[derive(Debug, Clone)]
struct MoneyRow {
    qty_idx: usize,
    qty: i64,
    cap: i64,
}

#[derive(Debug, Clone)]
struct MoneyLayout {
    cash_row: Option<MoneyRow>,
    checking_rows: Vec<MoneyRow>,
    savings_rows: Vec<MoneyRow>,
}

impl MoneyLayout {
    fn cash_total(&self) -> i64 {
        self.cash_row.as_ref().map(|r| r.qty).unwrap_or(0)
    }
    fn checking_total(&self) -> i64 {
        self.checking_rows.iter().map(|r| r.qty).sum()
    }
    fn checking_cap(&self) -> i64 {
        self.checking_rows.iter().map(|r| r.cap).sum()
    }
    fn savings_total(&self) -> i64 {
        self.savings_rows.iter().map(|r| r.qty).sum()
    }
    fn savings_cap(&self) -> i64 {
        self.savings_rows.iter().map(|r| r.cap).sum()
    }
}

fn json_u32_vec(v: &Value) -> Vec<u32> {
    v.get("$data")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .map(|x| x.as_u64().unwrap_or_else(|| x.as_i64().unwrap_or(0) as u64) as u32)
                .collect()
        })
        .unwrap_or_default()
}

fn json_i64_vec(v: &Value) -> Vec<i64> {
    v.get("$data")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().map(|x| x.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

fn scan_money_layout(doc: &JsavDoc) -> Result<MoneyLayout, ServiceError> {
    let i_inv = doc
        .section_index(SEC_INV)
        .ok_or_else(|| ServiceError::Invalid("Save is missing Inventory section".to_owned()))?;
    let obj: Value = serde_json::from_slice(&doc.sections[i_inv])
        .map_err(|e| ServiceError::Invalid(format!("Invalid Inventory JSON: {e}")))?;
    let inv0 = obj
        .pointer("/$0x7a47cb05/$0xd3f59a5e/$0x789bdd41/0")
        .ok_or_else(|| ServiceError::Invalid("Save is missing primary inventory".to_owned()))?;
    let main = inv0
        .get("$0xfc8f2620")
        .ok_or_else(|| ServiceError::Invalid("Save is missing inventory items".to_owned()))?;
    let parents = json_i64_vec(inv0.get("$0xd558e4da").unwrap_or(&Value::Null));
    let guids = json_i64_vec(main.get("$0xb4bfeab1").unwrap_or(&Value::Null));
    let parent_idxs = json_i64_vec(main.get("$0xc5730137").unwrap_or(&Value::Null));
    let items = json_u32_vec(main.get("$0xbe8e255c").unwrap_or(&Value::Null));
    let slots = json_u32_vec(main.get("$0x12ae4287").unwrap_or(&Value::Null));
    let qtys = json_i64_vec(main.get("$0xe3fead7a").unwrap_or(&Value::Null));

    let row_parent_item = |row: usize| -> Option<u32> {
        let p_i = *parent_idxs.get(row)? as usize;
        let p_guid = *parents.get(p_i)?;
        let g_row = guids.iter().position(|&g| g == p_guid)?;
        items.get(g_row).copied()
    };

    let mut cash_row = None;
    let mut checking_rows = Vec::new();
    let mut savings_rows = Vec::new();

    for (r, &item) in items.iter().enumerate() {
        if item == ITEM_CURRENCY_CASH {
            let slot = slots.get(r).copied().unwrap_or(0);
            if (slot == SLOT_POCKET_CASH || slot == SLOT_POCKET_CASH_ALT) && cash_row.is_none() {
                cash_row = Some(MoneyRow {
                    qty_idx: r,
                    qty: qtys.get(r).copied().unwrap_or(0),
                    cap: CASH_MAX,
                });
            }
            continue;
        }
        if let Some((_, cap)) = CHECKING_BOXES.iter().find(|(b, _)| *b == item)
            && row_parent_item(r) == Some(ITEM_BANK_CHECKING)
        {
            let box_guid = guids.get(r).copied().unwrap_or(-1);
            if let Some(child_r) = (0..items.len()).find(|&cr| {
                items[cr] == ITEM_CURRENCY_CASH
                    && parent_idxs
                        .get(cr)
                        .and_then(|&pi| parents.get(pi as usize))
                        .copied()
                        == Some(box_guid)
            }) {
                checking_rows.push(MoneyRow {
                    qty_idx: child_r,
                    qty: qtys.get(child_r).copied().unwrap_or(0),
                    cap: *cap,
                });
            }
        }
        if let Some((_, cap)) = SAVINGS_BOXES.iter().find(|(b, _)| *b == item)
            && row_parent_item(r) == Some(ITEM_BANK_SAVINGS)
        {
            let box_guid = guids.get(r).copied().unwrap_or(-1);
            if let Some(child_r) = (0..items.len()).find(|&cr| {
                items[cr] == ITEM_CURRENCY_CASH
                    && parent_idxs
                        .get(cr)
                        .and_then(|&pi| parents.get(pi as usize))
                        .copied()
                        == Some(box_guid)
            }) {
                savings_rows.push(MoneyRow {
                    qty_idx: child_r,
                    qty: qtys.get(child_r).copied().unwrap_or(0),
                    cap: *cap,
                });
            }
        }
    }

    Ok(MoneyLayout {
        cash_row,
        checking_rows,
        savings_rows,
    })
}

fn distribute_across_boxes(rows: &[MoneyRow], target: i64) -> Vec<(usize, i64)> {
    let mut rem = target.max(0);
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let take = rem.min(row.cap);
        out.push((row.qty_idx, take));
        rem -= take;
    }
    out
}

fn read_player_ped(doc: &JsavDoc) -> (Option<f32>, Option<f32>, Option<(f32, f32, f32)>) {
    let Some(idx) = doc.section_index(SEC_PLAYER) else {
        return (None, None, None);
    };
    let Ok(obj) = serde_json::from_slice::<Value>(&doc.sections[idx]) else {
        return (None, None, None);
    };
    let Some(ped) = obj.pointer("/$0x7a47cb05/$0xe528fe31") else {
        return (None, None, None);
    };
    let health = ped.get("$0x0834e1d0").and_then(Value::as_f64).map(|v| v as f32);
    let armor = ped.get("$0x4802abf7").and_then(Value::as_f64).map(|v| v as f32);
    let pos = ped.get("$0x0c928991").and_then(|p| {
        Some((
            p.get("$x")?.as_f64()? as f32,
            p.get("$y")?.as_f64()? as f32,
            p.get("$z")?.as_f64()? as f32,
        ))
    });
    (health, armor, pos)
}

fn parse_jsav_editable(summary: SaveSlotSummary, jsav: &[u8]) -> Result<EditableSave, ServiceError> {
    let doc = JsavDoc::parse(jsav)?;
    let money = scan_money_layout(&doc)?;
    let (health, armor, position) = read_player_ped(&doc);
    Ok(EditableSave {
        summary,
        cash: money.cash_total(),
        cash_max: CASH_MAX,
        checking: money.checking_total(),
        checking_max: money.checking_cap(),
        savings: money.savings_total(),
        savings_max: money.savings_cap(),
        health,
        armor,
        position,
    })
}

fn patch_jsav_bytes(jsav: &[u8], edits: &SaveEdits) -> Result<(Vec<u8>, i64, i64, i64), ServiceError> {
    let mut doc = JsavDoc::parse(jsav)?;
    let money = scan_money_layout(&doc)?;

    let target_cash = edits.cash.clamp(0, CASH_MAX);
    let target_checking = edits.checking.clamp(0, money.checking_cap());
    let target_savings = edits.savings.clamp(0, money.savings_cap());

    let old_checking = money.checking_total();
    let old_savings = money.savings_total();

    // 1. Patch Inventory ($0xd3f59a5e) in place
    let i_inv = doc.section_index(SEC_INV).unwrap();
    {
        let inv_bytes = &doc.sections[i_inv];
        let (arr_s, arr_e) = find_key_value_span(inv_bytes, 0, inv_bytes.len(), "$0x789bdd41")
            .ok_or_else(|| ServiceError::Invalid("Inventory array missing".to_owned()))?;
        let inv_elems = array_element_spans(inv_bytes, arr_s, arr_e)
            .ok_or_else(|| ServiceError::Invalid("Malformed inventory array".to_owned()))?;
        let (inv0_s, inv0_e) = inv_elems
            .first()
            .copied()
            .ok_or_else(|| ServiceError::Invalid("Primary inventory missing".to_owned()))?;
        let (main_s, main_e) = find_direct_key_span(inv_bytes, inv0_s, inv0_e, "$0xfc8f2620")
            .ok_or_else(|| ServiceError::Invalid("Inventory main object missing".to_owned()))?;
        let (qty_obj_s, qty_obj_e) = find_direct_key_span(inv_bytes, main_s, main_e, "$0xe3fead7a")
            .ok_or_else(|| ServiceError::Invalid("Inventory quantity array missing".to_owned()))?;
        let (data_s, data_e) = find_direct_key_span(inv_bytes, qty_obj_s, qty_obj_e, "$data")
            .ok_or_else(|| ServiceError::Invalid("Inventory quantity $data missing".to_owned()))?;
        let qty_spans = array_element_spans(inv_bytes, data_s, data_e)
            .ok_or_else(|| ServiceError::Invalid("Malformed quantity $data".to_owned()))?;

        let mut reps = Vec::new();
        if let Some(cr) = &money.cash_row
            && let Some(&(s, e)) = qty_spans.get(cr.qty_idx)
        {
            reps.push((s, e, target_cash.to_string()));
        }
        for (idx, val) in distribute_across_boxes(&money.checking_rows, target_checking) {
            if let Some(&(s, e)) = qty_spans.get(idx) {
                reps.push((s, e, val.to_string()));
            }
        }
        for (idx, val) in distribute_across_boxes(&money.savings_rows, target_savings) {
            if let Some(&(s, e)) = qty_spans.get(idx) {
                reps.push((s, e, val.to_string()));
            }
        }
        doc.sections[i_inv] = apply_byte_replacements(inv_bytes, reps);
    }

    // 2. Patch Stats ($0x0635cbd9) int64 mirrors in place
    if let Some(i_stat) = doc.section_index(SEC_STAT) {
        let stat_bytes = &doc.sections[i_stat];
        if let Ok(stat_val) = serde_json::from_slice::<Value>(stat_bytes)
            && let Some(stat_root) = stat_val.pointer("/$0x7a47cb05/$0x0635cbd9")
        {
            let names = json_u32_vec(stat_root.get("$0x50983a95").unwrap_or(&Value::Null));
            let base_of = |name: &str, fallback: i64| -> i64 {
                let h = joaat(name);
                names
                    .iter()
                    .position(|&x| x == h)
                    .map(|i| i as i64)
                    .unwrap_or(fallback)
            };
            let b_cash = base_of("moneyownednowpocket", 265);
            let b_bank = base_of("moneyownednowbank", 262);
            let b_comb = base_of("moneyownednow", 274);
            let b_sav = base_of("moneyownednowsavings", 275);

            if let Some(s64) = stat_root.get("$0x97232209") {
                let ids = json_i64_vec(s64.get("$0x92f37a48").unwrap_or(&Value::Null));
                let owners = json_i64_vec(s64.get("$0x46be9d78").unwrap_or(&Value::Null));
                if let Some((grp_s, grp_e)) =
                    find_key_value_span(stat_bytes, 0, stat_bytes.len(), "$0x97232209")
                    && let Some((val_obj_s, val_obj_e)) =
                        find_direct_key_span(stat_bytes, grp_s, grp_e, "$0x450ce2f0")
                    && let Some((d_s, d_e)) =
                        find_direct_key_span(stat_bytes, val_obj_s, val_obj_e, "$data")
                    && let Some(val_spans) = array_element_spans(stat_bytes, d_s, d_e)
                {
                    let mut reps = Vec::new();
                    let combined = target_cash + target_checking;
                    for si in 0..ids.len().min(owners.len()).min(val_spans.len()) {
                        let sid = ids[si];
                        let owner = owners[si];
                        let new_v = if sid == b_cash && owner == 1 {
                            Some(target_cash)
                        } else if sid == b_bank && (owner == 1 || owner == 2) {
                            Some(target_checking)
                        } else if sid == b_comb && owner == 1 {
                            Some(combined)
                        } else if sid == b_comb && owner == 2 {
                            Some(target_checking)
                        } else if sid == b_sav && (owner == 1 || owner == 2) {
                            Some(target_savings)
                        } else {
                            None
                        };
                        if let Some(v) = new_v {
                            let (s, e) = val_spans[si];
                            reps.push((s, e, v.to_string()));
                        }
                    }
                    doc.sections[i_stat] = apply_byte_replacements(stat_bytes, reps);
                }
            }
        }
    }

    // 3. Patch Ledger ($0x6296c122) latest checking & savings entries in place
    if let Some(i_led) = doc.section_index(SEC_LEDGER) {
        let led_bytes = &doc.sections[i_led];
        let mut reps = Vec::new();
        for (list_key, old_bal, new_bal) in [
            ("$0x1e1e8a08", old_checking, target_checking),
            ("$0xf4a14422", old_savings, target_savings),
        ] {
            if new_bal == old_bal {
                continue;
            }
            if let Some((ls, le)) = find_key_value_span(led_bytes, 0, led_bytes.len(), list_key)
                && let Some(elems) = array_element_spans(led_bytes, ls, le)
                && let Some(&(es, ee)) = elems.last()
            {
                if let Some((bs, be)) = find_direct_key_span(led_bytes, es, ee, "$0x818f6f6d") {
                    reps.push((bs, be, new_bal.to_string()));
                }
                if let Some((ds, de)) = find_direct_key_span(led_bytes, es, ee, "$0xa662d8be")
                    && let Ok(raw_delta) = std::str::from_utf8(&led_bytes[ds..de])
                    && let Ok(old_delta) = raw_delta.trim().parse::<i64>()
                {
                    let new_delta = old_delta + (new_bal - old_bal);
                    reps.push((ds, de, new_delta.to_string()));
                }
            }
        }
        if !reps.is_empty() {
            doc.sections[i_led] = apply_byte_replacements(led_bytes, reps);
        }
    }

    // 4. Patch PlayerPed ($0xe528fe31) health & armor in place
    if let Some(i_ped) = doc.section_index(SEC_PLAYER) {
        let ped_bytes = &doc.sections[i_ped];
        let mut reps = Vec::new();
        if let Some(h) = edits.health
            && let Some((hs, he)) = find_key_value_span(ped_bytes, 0, ped_bytes.len(), "$0x0834e1d0")
        {
            reps.push((hs, he, format!("{:.6}", h.clamp(1.0, HEALTH_MAX))));
        }
        if let Some(a) = edits.armor
            && let Some((as_, ae)) = find_key_value_span(ped_bytes, 0, ped_bytes.len(), "$0x4802abf7")
        {
            reps.push((as_, ae, format!("{:.6}", a.clamp(0.0, ARMOR_MAX))));
        }
        if !reps.is_empty() {
            doc.sections[i_ped] = apply_byte_replacements(ped_bytes, reps);
        }
    }

    Ok((doc.rebuild(), target_cash, target_checking, target_savings))
}

// ---------------------------------------------------------------------------
// Save folder discovery & atomic v<N+1> commits
// ---------------------------------------------------------------------------

pub fn resolve_save_root(
    local_root: &Path,
    settings: &Settings,
    port_id: &str,
    catalog: &Catalog,
) -> Option<PathBuf> {
    let recipe = store::recipe_for_id(catalog, port_id);
    let (folder_text, _) =
        save_manager::save_folder(local_root, settings, port_id, recipe.as_ref());
    let candidate = PathBuf::from(folder_text.trim());
    if candidate.is_dir() {
        return Some(candidate);
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let fallback = PathBuf::from(local)
                .join("larp")
                .join("data")
                .join("7952987A")
                .join("saves");
            if fallback.is_dir() {
                return Some(fallback);
            }
        }
    }
    None
}

pub fn discover_slots(save_root: &Path) -> Vec<SaveSlotSummary> {
    let mut found = Vec::new();
    walk_for_containers(save_root, 0, &mut found);
    found.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| a.slot.cmp(&b.slot)));
    found
}

fn walk_for_containers(dir: &Path, depth: usize, out: &mut Vec<SaveSlotSummary>) {
    if depth > 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with("SARC") && name.contains('~') {
            let slot_id = name.split('~').next().unwrap_or(&name).to_owned();
            if let Some((ver, vdir)) = highest_complete_version(&path)
                && let Ok(raw0) = fs::read(vdir.join("0"))
                && let Ok(hdr) = parse_header(&raw0)
            {
                out.push(SaveSlotSummary {
                    slot: slot_id,
                    version: ver,
                    version_dir: vdir,
                    title: hdr.title,
                    timestamp: hdr.timestamp,
                    size: raw0.len() as u64,
                });
            }
        } else {
            walk_for_containers(&path, depth + 1, out);
        }
    }
}

fn highest_complete_version(container_dir: &Path) -> Option<(u32, PathBuf)> {
    let entries = fs::read_dir(container_dir).ok()?;
    let mut best: Option<(u32, PathBuf)> = None;
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(num_str) = name.strip_prefix('v') else {
            continue;
        };
        let Ok(num) = num_str.parse::<u32>() else {
            continue;
        };
        if path.join("0").is_file() && path.join("1").is_file() && path.join("manifest").is_file()
            && best.as_ref().is_none_or(|(b, _)| num > *b)
        {
            best = Some((num, path));
        }
    }
    best
}

pub fn load_editable_save(
    keys: &SaveKeys,
    slot: &SaveSlotSummary,
) -> Result<EditableSave, ServiceError> {
    let raw0 = fs::read(slot.version_dir.join("0")).map_err(|source| ServiceError::Io {
        path: slot.version_dir.join("0"),
        source,
    })?;
    let (hdr, jsav) = decrypt_asav(keys, &raw0)?;
    let mut summary = slot.clone();
    summary.title = hdr.title;
    summary.timestamp = hdr.timestamp;
    summary.size = raw0.len() as u64;
    parse_jsav_editable(summary, &jsav)
}

pub fn commit_save_edits(
    local_root: &Path,
    port_id: &str,
    keys: &SaveKeys,
    slot: &SaveSlotSummary,
    edits: &SaveEdits,
    check_running: bool,
) -> Result<CommitOutcome, ServiceError> {
    if check_running && crate::install::is_running(port_id) {
        return Err(ServiceError::Invalid(
            "Close the running game before editing saves".to_owned(),
        ));
    }

    let container_dir = slot
        .version_dir
        .parent()
        .ok_or_else(|| ServiceError::Invalid("Invalid save version directory".to_owned()))?;

    // 1. Pre-edit backup of the current version folder
    let backup_dir = local_root
        .join("saves")
        .join(port_id)
        .join("editor-backups")
        .join(format!("{}-v{}-{}", slot.slot, slot.version, store::now_unix()));
    fs::create_dir_all(&backup_dir).map_err(|source| ServiceError::Io {
        path: backup_dir.clone(),
        source,
    })?;
    for fname in ["0", "1", "manifest", "blobs"] {
        let src = slot.version_dir.join(fname);
        if src.is_file() {
            fs::copy(&src, backup_dir.join(fname)).map_err(|source| ServiceError::Io {
                path: src,
                source,
            })?;
        }
    }

    // 2. Decrypt, patch JSAV, rebuild ASAV + blob 1
    let raw0 = fs::read(slot.version_dir.join("0")).map_err(|source| ServiceError::Io {
        path: slot.version_dir.join("0"),
        source,
    })?;
    let (_hdr, jsav) = decrypt_asav(keys, &raw0)?;
    let (new_jsav, target_cash, target_checking, target_savings) = patch_jsav_bytes(&jsav, edits)?;
    let new_title = if edits.title.trim().is_empty() {
        None
    } else {
        Some(edits.title.trim())
    };
    let new_asav = rebuild_asav(keys, &raw0, &new_jsav, new_title)?;
    let new_hdr1 = build_header_file(&new_asav);

    // 3. Stage v<N+1>.tmp
    let new_ver = slot.version + 1;
    let tmp_dir = container_dir.join(format!("v{new_ver}.tmp"));
    let final_dir = container_dir.join(format!("v{new_ver}"));
    if tmp_dir.exists() {
        let _ = fs::remove_dir_all(&tmp_dir);
    }
    fs::create_dir_all(&tmp_dir).map_err(|source| ServiceError::Io {
        path: tmp_dir.clone(),
        source,
    })?;
    store::atomic_write(&tmp_dir.join("0"), &new_asav)?;
    store::atomic_write(&tmp_dir.join("1"), &new_hdr1)?;
    for fname in ["manifest", "blobs"] {
        let src = slot.version_dir.join(fname);
        if src.is_file() {
            fs::copy(&src, tmp_dir.join(fname)).map_err(|source| ServiceError::Io {
                path: src,
                source,
            })?;
        }
    }

    // 4. Independent read-back verification
    let verify_raw = fs::read(tmp_dir.join("0")).map_err(|source| ServiceError::Io {
        path: tmp_dir.join("0"),
        source,
    })?;
    let (v_hdr, v_jsav) = decrypt_asav(keys, &verify_raw)?;
    let verify_edit = parse_jsav_editable(
        SaveSlotSummary {
            slot: slot.slot.clone(),
            version: new_ver,
            version_dir: tmp_dir.clone(),
            title: v_hdr.title.clone(),
            timestamp: v_hdr.timestamp,
            size: verify_raw.len() as u64,
        },
        &v_jsav,
    )?;
    if verify_edit.cash != target_cash
        || verify_edit.checking != target_checking
        || verify_edit.savings != target_savings
    {
        let _ = fs::remove_dir_all(&tmp_dir);
        return Err(ServiceError::Invalid(
            "Save verification failed after writing; original save untouched".to_owned(),
        ));
    }

    // 5. Commit atomically (previous v<N> stays intact)
    fs::rename(&tmp_dir, &final_dir).map_err(|source| ServiceError::Io {
        path: final_dir.clone(),
        source,
    })?;

    Ok(CommitOutcome {
        slot: slot.slot.clone(),
        old_version: slot.version,
        new_version: new_ver,
        backup_dir,
    })
}

// ---------------------------------------------------------------------------
// Unit tests (temp dirs & synthetic test keys only — zero game keys in repo)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn test_keys() -> SaveKeys {
        SaveKeys {
            aes_key_hex: "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f"
                .to_owned(),
            aes_counter_hex: "f0e1d2c3b4a5968778695a4b3c2d1e0f".to_owned(),
            inner_state: [
                0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c,
                0x1f83d9ab, 0x5be0cd19,
            ],
            outer_state: [
                0x11111111, 0x22222222, 0x33333333, 0x44444444, 0x55555555, 0x66666666,
                0x77777777, 0x88888888,
            ],
        }
    }

    fn build_synthetic_jsav() -> Vec<u8> {
        let inv = format!(
            r#"{{"$0x7a47cb05":{{"$0xd3f59a5e":{{"$0x789bdd41":[{{"$0xfc8f2620":{{"$0xb4bfeab1":{{"$content":"int64_array","$data":[1,2,3,4,5,6,7]}},"$0xc5730137":{{"$content":"int_array","$data":[0,0,1,2,0,4,5]}},"$0xbe8e255c":{{"$content":"int_array","$data":[{cash_item},{bank_chk},642088078,{cash_item},{bank_sav},3488603377,{cash_item}]}},"$0x12ae4287":{{"$content":"int_array","$data":[{pocket_slot},0,0,6837455,0,0,2474250864]}},"$0xe3fead7a":{{"$content":"int_array","$data":[316,1,1,3070,1,1,5000]}}}},"$0xd558e4da":{{"$content":"int64_array","$data":[1,2,3,4,5,6,7]}}}}]}}}}}}"#,
            cash_item = ITEM_CURRENCY_CASH,
            bank_chk = ITEM_BANK_CHECKING,
            bank_sav = ITEM_BANK_SAVINGS,
            pocket_slot = SLOT_POCKET_CASH,
        );
        let stat = format!(
            r#"{{"$0x7a47cb05":{{"$0x0635cbd9":{{"$0x50983a95":{{"$data":[{h_cash},{h_bank},{h_comb},{h_sav}]}},"$0x97232209":{{"$0x92f37a48":{{"$data":[0,1,2,3]}},"$0x46be9d78":{{"$data":[1,1,1,1]}},"$0x450ce2f0":{{"$data":[316,3070,3386,5000]}}}}}}}}"#,
            h_cash = joaat("moneyownednowpocket"),
            h_bank = joaat("moneyownednowbank"),
            h_comb = joaat("moneyownednow"),
            h_sav = joaat("moneyownednowsavings"),
        );
        let ledger = r#"{"$0x24d043f2":{"$0x6296c122":{"$0x45a134ec":{"$0x1e1e8a08":[{"$0x9d8e7980":1,"$0xa662d8be":500,"$0x818f6f6d":3070}],"$0xf4a14422":[{"$0x9d8e7980":2,"$0xa662d8be":1000,"$0x818f6f6d":5000}]}}}}"#;
        let ped = r#"{"$0x7a47cb05":{"$0xe528fe31":{"$0x0c928991":{"$x":1.5,"$y":-2.5,"$z":3.0},"$0x0834e1d0":130.000000,"$0x4802abf7":50.000000}}}"#;

        let sections: Vec<(u32, &[u8])> = vec![
            (SEC_INV, inv.as_bytes()),
            (SEC_STAT, stat.as_bytes()),
            (SEC_LEDGER, ledger.as_bytes()),
            (SEC_PLAYER, ped.as_bytes()),
        ];

        let table_len = 16 + sections.len() * 20;
        let mut out = vec![0u8; table_len];
        out[..4].copy_from_slice(b"JSAV");
        put_u32(&mut out, 4, 3);
        put_u32(&mut out, 8, sections.len() as u32);
        put_u32(&mut out, 12, 0);
        out.extend_from_slice(b"{\"CodeSaveBlocks\":[\r\n");

        for (k, (h, bytes)) in sections.iter().enumerate() {
            let off = out.len() as u32;
            let sz = bytes.len() as u32;
            let at = 16 + k * 20;
            put_u32(&mut out, at, *h);
            put_u32(&mut out, at + 4, 1);
            put_u32(&mut out, at + 12, off);
            put_u32(&mut out, at + 16, sz);
            out.extend_from_slice(bytes);
            if k + 1 < sections.len() {
                out.extend_from_slice(b",\r\n");
            }
        }
        out.extend_from_slice(b"]\r\n}");
        let aligned = out.len().div_ceil(4096) * 4096;
        out.resize(aligned, 0);
        out
    }

    fn build_synthetic_asav(keys: &SaveKeys, jsav: &[u8], title: &str) -> Vec<u8> {
        let mut raw = vec![0u8; HDR + TAG];
        raw[..4].copy_from_slice(b"ASAV");
        put_u32(&mut raw, 0x04, 1);
        put_u32(&mut raw, 0x10, FLAGS_EXPECTED);
        put_u32(&mut raw, 0x14, HDR as u32);
        raw[0x28..0x128].copy_from_slice(&encode_utf16_title(title));
        raw[0x128..0x130].copy_from_slice(b"SARC0015");
        put_u32(&mut raw, 0x168, (HDR + TAG) as u32);
        let c = header_checksum(&raw);
        put_u32(&mut raw, OFF_CHECKSUM, c);
        rebuild_asav(keys, &raw, jsav, None).unwrap()
    }

    #[test]
    fn joaat_and_key_parser_work() {
        assert_eq!(joaat("currency_cash"), ITEM_CURRENCY_CASH);
        assert_eq!(joaat("bank_checking"), ITEM_BANK_CHECKING);
        assert_eq!(joaat("bank_savings"), ITEM_BANK_SAVINGS);

        let py_sample = r#"
SAVE_KEY = bytes.fromhex("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f")
INITIAL_COUNTER = bytes.fromhex("f0e1d2c3b4a5968778695a4b3c2d1e0f")
INNER_STATE = (0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19)
OUTER_STATE = (0x11111111, 0x22222222, 0x33333333, 0x44444444, 0x55555555, 0x66666666, 0x77777777, 0x88888888)
"#;
        let parsed = parse_keys_from_bytes(py_sample.as_bytes()).unwrap();
        assert_eq!(parsed, test_keys());
    }

    #[test]
    fn lz4_and_asav_round_trip_with_title_update() {
        let keys = test_keys();
        let jsav = build_synthetic_jsav();
        let comp = lz4_compress(&jsav);
        assert_eq!(lz4_decompress(&comp).unwrap(), jsav);

        let asav = build_synthetic_asav(&keys, &jsav, "Original");
        let rebuilt = rebuild_asav(&keys, &asav, &jsav, Some("Vice Rich")).unwrap();
        let (hdr, back) = decrypt_asav(&keys, &rebuilt).unwrap();
        assert_eq!(hdr.title, "Vice Rich");
        assert!(hdr.checksum_ok);
        assert_eq!(back, jsav);
    }

    #[test]
    fn jsav_money_health_armor_commit_creates_v_plus_1() {
        let keys = test_keys();
        let jsav = build_synthetic_jsav();
        let asav = build_synthetic_asav(&keys, &jsav, "Crosstown");

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("ocean-save-edit-{nanos}"));
        let cdir = root.join("saves").join("SARC0015~deadbeef");
        let v1 = cdir.join("v1");
        fs::create_dir_all(&v1).unwrap();
        fs::write(v1.join("0"), &asav).unwrap();
        fs::write(v1.join("1"), build_header_file(&asav)).unwrap();
        fs::write(v1.join("manifest"), b"SARC0015").unwrap();

        let slots = discover_slots(&root.join("saves"));
        assert_eq!(slots.len(), 1);
        assert_eq!(slots[0].version, 1);

        let loaded = load_editable_save(&keys, &slots[0]).unwrap();
        assert_eq!(loaded.cash, 316);
        assert_eq!(loaded.checking, 3070);
        assert_eq!(loaded.checking_max, 15_000);
        assert_eq!(loaded.savings, 5000);
        assert_eq!(loaded.savings_max, 5000);
        assert_eq!(loaded.health, Some(130.0));
        assert_eq!(loaded.armor, Some(50.0));

        let edits = SaveEdits {
            title: "Rich Run".to_owned(),
            cash: 12_345,
            checking: 14_000,
            savings: 5_000,
            health: Some(200.0),
            armor: Some(100.0),
        };
        let outcome =
            commit_save_edits(&root, "vodka", &keys, &slots[0], &edits, false).unwrap();
        assert_eq!(outcome.old_version, 1);
        assert_eq!(outcome.new_version, 2);
        assert!(outcome.backup_dir.join("0").is_file());
        assert!(v1.join("0").is_file());

        let slots2 = discover_slots(&root.join("saves"));
        assert_eq!(slots2[0].version, 2);
        assert_eq!(slots2[0].title, "Rich Run");

        let reloaded = load_editable_save(&keys, &slots2[0]).unwrap();
        assert_eq!(reloaded.cash, 12_345);
        assert_eq!(reloaded.checking, 14_000);
        assert_eq!(reloaded.savings, 5_000);
        assert_eq!(reloaded.health, Some(200.0));
        assert_eq!(reloaded.armor, Some(100.0));

        let _ = fs::remove_dir_all(&root);
    }
}
