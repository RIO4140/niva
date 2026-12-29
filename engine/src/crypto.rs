//! Hashing for the `تشفير` native module (catalog task 17,
//! from `crypto/`): SHA-256 in pure Rust (no crate — the
//! build plan §17 decides so, and the engine takes no new
//! runtime dependency without a meeting) verified against
//! the NIST test vectors, plus system randomness from
//! /dev/urandom on Unix. One implementation, shared by
//! both engines (interpreter + VM) through the stdlib
//! native functions — never implemented twice.
//!
//! Permission design (written before the code — see
//! `CATALOG-09-CRYPTO.md` §1): hashing only in v1 — no
//! encryption, no signing (task 18); no key or secret ever
//! passes through the module; `جزّئ` takes text and
//! returns its hex fingerprint; `عشوائي_آمن` takes a count
//! and returns that many bytes from the OS. No seed, no
//! shared state: hashing is pure and deterministic, and
//! randomness is read fresh from the system on every call.
//! On Windows and in the browser `عشوائي_آمن` refuses
//! honestly (no secure randomness in std there); SHA-256
//! works everywhere, including the browser.

use crate::error::{RioError, RioResult};

/// At most 1 MiB of secure random bytes per call: a loop
/// that asks for bytes without using them cannot exhaust
/// the process's memory (the same reason ذاكرة caps a
/// block at 64 MiB).
pub const MAX_SECURE_RANDOM_BYTES: usize = 1024 * 1024;

/// The WASM refusal: the flat builtins' own message.
#[cfg(target_arch = "wasm32")]
const WASM_REFUSAL: &str = "هذه الدالة غير مدعومة في متصفح الويب";

/// SHA-256 round constants (FIPS 180-4 §4.2.2).
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 initial hash values (FIPS 180-4 §5.3.3).
const H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// SHA-256 of `input`, as 32 bytes (FIPS 180-4 §6.2).
/// Pure Rust, no I/O, no state — the same digest on every
/// platform, including the browser.
pub fn sha256(input: &[u8]) -> [u8; 32] {
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h = H0;
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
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
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for i in 0..8 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// SHA-256 of `input`, as 64 lowercase hex characters.
pub fn sha256_hex(input: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = sha256(input);
    let mut s = String::with_capacity(64);
    for b in digest {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

/// Hex encoding shared by the batch-7 digests.
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&sha256(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + message.len());
    inner.extend(block.iter().map(|b| b ^ 0x36));
    inner.extend_from_slice(message);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(96);
    outer.extend(block.iter().map(|b| b ^ 0x5c));
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

pub fn hmac_sha256_hex(key: &[u8], message: &[u8]) -> String {
    bytes_hex(&hmac_sha256(key, message))
}

pub fn bytes_hex(input: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(input.len() * 2);
    for b in input {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

pub fn hex_bytes(input: &str) -> Option<Vec<u8>> {
    let raw = input.as_bytes();
    if raw.len() % 2 != 0 {
        return None;
    }
    fn nibble(c: u8) -> Option<u8> {
        match c {
            b'0'..=b'9' => Some(c - b'0'),
            b'a'..=b'f' => Some(c - b'a' + 10),
            b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        }
    }
    let mut out = Vec::with_capacity(raw.len() / 2);
    let mut i = 0;
    while i < raw.len() {
        out.push((nibble(raw[i])? << 4) | nibble(raw[i + 1])?);
        i += 2;
    }
    Some(out)
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff: u32 = (a.len() as u32) ^ (b.len() as u32);
    let n = a.len().max(b.len());
    for i in 0..n {
        let x = if a.is_empty() { 0 } else { a[i.min(a.len() - 1)] };
        let y = if b.is_empty() { 0 } else { b[i.min(b.len() - 1)] };
        diff |= (x ^ y) as u32;
    }
    diff == 0
}

pub fn pbkdf2_hmac_sha256(
    password: &[u8],
    salt: &[u8],
    iterations: u32,
    out_len: usize,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(out_len);
    let mut block_index: u32 = 1;
    while out.len() < out_len {
        let mut first = Vec::with_capacity(salt.len() + 4);
        first.extend_from_slice(salt);
        first.extend_from_slice(&block_index.to_be_bytes());
        let mut u = hmac_sha256(password, &first);
        let mut t = u;
        for _ in 1..iterations {
            u = hmac_sha256(password, &u);
            for i in 0..32 {
                t[i] ^= u[i];
            }
        }
        let take = (out_len - out.len()).min(32);
        out.extend_from_slice(&t[..take]);
        block_index += 1;
    }
    out
}

fn chacha20_quarter(w: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    w[a] = w[a].wrapping_add(w[b]);
    w[d] ^= w[a];
    w[d] = w[d].rotate_left(16);
    w[c] = w[c].wrapping_add(w[d]);
    w[b] ^= w[c];
    w[b] = w[b].rotate_left(12);
    w[a] = w[a].wrapping_add(w[b]);
    w[d] ^= w[a];
    w[d] = w[d].rotate_left(8);
    w[c] = w[c].wrapping_add(w[d]);
    w[b] ^= w[c];
    w[b] = w[b].rotate_left(7);
}

fn chacha20_block(key: &[u8; 32], counter: u32, nonce: &[u8; 12]) -> [u8; 64] {
    let mut s = [0u32; 16];
    s[0] = 0x61707865;
    s[1] = 0x3320646e;
    s[2] = 0x79622d32;
    s[3] = 0x6b206574;
    for i in 0..8 {
        s[4 + i] = u32::from_le_bytes(key[4 * i..4 * i + 4].try_into().unwrap());
    }
    s[12] = counter;
    for i in 0..3 {
        s[13 + i] = u32::from_le_bytes(nonce[4 * i..4 * i + 4].try_into().unwrap());
    }
    let mut w = s;
    for _ in 0..10 {
        chacha20_quarter(&mut w, 0, 4, 8, 12);
        chacha20_quarter(&mut w, 1, 5, 9, 13);
        chacha20_quarter(&mut w, 2, 6, 10, 14);
        chacha20_quarter(&mut w, 3, 7, 11, 15);
        chacha20_quarter(&mut w, 0, 5, 10, 15);
        chacha20_quarter(&mut w, 1, 6, 11, 12);
        chacha20_quarter(&mut w, 2, 7, 8, 13);
        chacha20_quarter(&mut w, 3, 4, 9, 14);
    }
    let mut out = [0u8; 64];
    for i in 0..16 {
        out[4 * i..4 * i + 4].copy_from_slice(&w[i].wrapping_add(s[i]).to_le_bytes());
    }
    out
}

fn chacha20_xor(data: &[u8], key: &[u8; 32], nonce: &[u8; 12], counter: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut counter = counter;
    for chunk in data.chunks(64) {
        let ks = chacha20_block(key, counter, nonce);
        counter = counter.wrapping_add(1);
        for (i, &b) in chunk.iter().enumerate() {
            out.push(b ^ ks[i]);
        }
    }
    out
}

fn load32_le(p: &[u8]) -> u32 {
    u32::from_le_bytes(p[..4].try_into().unwrap())
}

pub fn poly1305_mac(msg: &[u8], key: &[u8; 32]) -> [u8; 16] {
    let t0 = load32_le(&key[0..4]) as u64;
    let t1 = load32_le(&key[4..8]) as u64;
    let t2 = load32_le(&key[8..12]) as u64;
    let t3 = load32_le(&key[12..16]) as u64;
    let r0 = t0 & 0x3ffffff;
    let r1 = ((t0 >> 26) | (t1 << 6)) & 0x3ffff03;
    let r2 = ((t1 >> 20) | (t2 << 12)) & 0x3ffc0ff;
    let r3 = ((t2 >> 14) | (t3 << 18)) & 0x3f03fff;
    let r4 = (t3 >> 8) & 0x00fffff;
    let s1 = r1 * 5;
    let s2 = r2 * 5;
    let s3 = r3 * 5;
    let s4 = r4 * 5;
    let mut h = [0u64; 5];
    for chunk in msg.chunks(16) {
        let mut block = [0u8; 16];
        block[..chunk.len()].copy_from_slice(chunk);
        let hibit: u64 = if chunk.len() == 16 {
            1 << 24
        } else {
            block[chunk.len()] = 1;
            0
        };
        let b0 = load32_le(&block[0..4]) as u64;
        let b1 = load32_le(&block[4..8]) as u64;
        let b2 = load32_le(&block[8..12]) as u64;
        let b3 = load32_le(&block[12..16]) as u64;
        h[0] += b0 & 0x3ffffff;
        h[1] += ((b0 >> 26) | (b1 << 6)) & 0x3ffffff;
        h[2] += ((b1 >> 20) | (b2 << 12)) & 0x3ffffff;
        h[3] += ((b2 >> 14) | (b3 << 18)) & 0x3ffffff;
        h[4] += (b3 >> 8) | hibit;
        let d0 = h[0] * r0 + h[1] * s4 + h[2] * s3 + h[3] * s2 + h[4] * s1;
        let mut d1 = h[0] * r1 + h[1] * r0 + h[2] * s4 + h[3] * s3 + h[4] * s2;
        let mut d2 = h[0] * r2 + h[1] * r1 + h[2] * r0 + h[3] * s4 + h[4] * s3;
        let mut d3 = h[0] * r3 + h[1] * r2 + h[2] * r1 + h[3] * r0 + h[4] * s4;
        let mut d4 = h[0] * r4 + h[1] * r3 + h[2] * r2 + h[3] * r1 + h[4] * r0;
        let mut c = d0 >> 26;
        h[0] = d0 & 0x3ffffff;
        d1 += c;
        c = d1 >> 26;
        h[1] = d1 & 0x3ffffff;
        d2 += c;
        c = d2 >> 26;
        h[2] = d2 & 0x3ffffff;
        d3 += c;
        c = d3 >> 26;
        h[3] = d3 & 0x3ffffff;
        d4 += c;
        c = d4 >> 26;
        h[4] = d4 & 0x3ffffff;
        h[0] += c * 5;
        c = h[0] >> 26;
        h[0] &= 0x3ffffff;
        h[1] += c;
    }
    let mut c = h[1] >> 26;
    h[1] &= 0x3ffffff;
    h[2] += c;
    c = h[2] >> 26;
    h[2] &= 0x3ffffff;
    h[3] += c;
    c = h[3] >> 26;
    h[3] &= 0x3ffffff;
    h[4] += c;
    c = h[4] >> 26;
    h[4] &= 0x3ffffff;
    h[0] += c * 5;
    c = h[0] >> 26;
    h[0] &= 0x3ffffff;
    h[1] += c;
    let mut g = [0u64; 5];
    g[0] = h[0].wrapping_add(5);
    c = g[0] >> 26;
    g[0] &= 0x3ffffff;
    g[1] = h[1].wrapping_add(c);
    c = g[1] >> 26;
    g[1] &= 0x3ffffff;
    g[2] = h[2].wrapping_add(c);
    c = g[2] >> 26;
    g[2] &= 0x3ffffff;
    g[3] = h[3].wrapping_add(c);
    c = g[3] >> 26;
    g[3] &= 0x3ffffff;
    g[4] = h[4].wrapping_add(c).wrapping_sub(1 << 26);
    let mask = (g[4] >> 63).wrapping_sub(1);
    let nmask = !mask;
    for i in 0..5 {
        h[i] = (h[i] & nmask) | (g[i] & mask);
    }
    let f0 = (h[0] | (h[1] << 26)) & 0xffffffff;
    let f1 = ((h[1] >> 6) | (h[2] << 20)) & 0xffffffff;
    let f2 = ((h[2] >> 12) | (h[3] << 14)) & 0xffffffff;
    let f3 = ((h[3] >> 18) | (h[4] << 8)) & 0xffffffff;
    let pad0 = load32_le(&key[16..20]) as u64;
    let pad1 = load32_le(&key[20..24]) as u64;
    let pad2 = load32_le(&key[24..28]) as u64;
    let pad3 = load32_le(&key[28..32]) as u64;
    let mut out = [0u8; 16];
    let mut acc = f0 + pad0;
    out[0..4].copy_from_slice(&(acc as u32).to_le_bytes());
    acc = f1 + pad1 + (acc >> 32);
    out[4..8].copy_from_slice(&(acc as u32).to_le_bytes());
    acc = f2 + pad2 + (acc >> 32);
    out[8..12].copy_from_slice(&(acc as u32).to_le_bytes());
    acc = f3 + pad3 + (acc >> 32);
    out[12..16].copy_from_slice(&(acc as u32).to_le_bytes());
    out
}

fn aead_poly1305_tag(
    aad: &[u8],
    ciphertext: &[u8],
    key: &[u8; 32],
    nonce: &[u8; 12],
) -> [u8; 16] {
    let block0 = chacha20_block(key, 0, nonce);
    let mut poly_key = [0u8; 32];
    poly_key.copy_from_slice(&block0[..32]);
    let mut mac_data = Vec::with_capacity(aad.len() + ciphertext.len() + 48);
    mac_data.extend_from_slice(aad);
    while mac_data.len() % 16 != 0 {
        mac_data.push(0);
    }
    mac_data.extend_from_slice(ciphertext);
    while mac_data.len() % 16 != 0 {
        mac_data.push(0);
    }
    mac_data.extend_from_slice(&(aad.len() as u64).to_le_bytes());
    mac_data.extend_from_slice(&(ciphertext.len() as u64).to_le_bytes());
    poly1305_mac(&mac_data, &poly_key)
}

pub fn chacha20_poly1305_encrypt(
    plaintext: &[u8],
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
) -> Vec<u8> {
    let ciphertext = chacha20_xor(plaintext, key, nonce, 1);
    let tag = aead_poly1305_tag(aad, &ciphertext, key, nonce);
    let mut out = ciphertext;
    out.extend_from_slice(&tag);
    out
}

pub fn chacha20_poly1305_decrypt(
    sealed: &[u8],
    key: &[u8; 32],
    nonce: &[u8; 12],
    aad: &[u8],
) -> Option<Vec<u8>> {
    if sealed.len() < 16 {
        return None;
    }
    let (ciphertext, tag) = sealed.split_at(sealed.len() - 16);
    let expected = aead_poly1305_tag(aad, ciphertext, key, nonce);
    if !constant_time_eq(&expected, tag) {
        return None;
    }
    Some(chacha20_xor(ciphertext, key, nonce, 1))
}

/// MD5 (RFC 1321) — pure Rust, verified against the RFC vectors.
pub fn md5(input: &[u8]) -> [u8; 16] {
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6,
        10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());
    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | ((!b) & d), i),
                1 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };
            let tmp = f
                .wrapping_add(a)
                .wrapping_add(K[i])
                .wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(tmp.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

/// MD5 hex.
pub fn md5_hex(input: &[u8]) -> String {
    bytes_hex(&md5(input))
}

/// SHA-1 (FIPS 180-4 §6.1) — pure Rust.
pub fn sha1(input: &[u8]) -> [u8; 20] {
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i / 20 {
                0 => ((b & c) | ((!b) & d), 0x5A827999u32),
                1 => (b ^ c ^ d, 0x6ED9EBA1),
                2 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    let mut out = [0u8; 20];
    for i in 0..5 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// SHA-1 hex.
pub fn sha1_hex(input: &[u8]) -> String {
    bytes_hex(&sha1(input))
}

/// SHA-256 with SHA-224 initial values; shared core for the 32-bit SHA-2 pair.
fn sha256_core(input: &[u8], h_init: [u32; 8]) -> [u32; 8] {
    let bit_len = (input.len() as u64).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h = h_init;
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[4 * i],
                chunk[4 * i + 1],
                chunk[4 * i + 2],
                chunk[4 * i + 3],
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
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h
}

/// SHA-224 (FIPS 180-4 §6.2): first 28 bytes of the SHA-256 core with SHA-224 IV.
pub fn sha224(input: &[u8]) -> [u8; 28] {
    const H224: [u32; 8] = [
        0xc1059ed8, 0x367cd507, 0x3070dd17, 0xf70e5939, 0xffc00b31, 0x68581511, 0x64f98fa7,
        0xbefa4fa4,
    ];
    let h = sha256_core(input, H224);
    let mut out = [0u8; 28];
    for i in 0..7 {
        out[4 * i..4 * i + 4].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// SHA-224 hex.
pub fn sha224_hex(input: &[u8]) -> String {
    bytes_hex(&sha224(input))
}

/// SHA-512 round constants (FIPS 180-4 §4.2.3).
const K512: [u64; 80] = [
    0x428a2f98d728ae22, 0x7137449123ef65cd, 0xb5c0fbcfec4d3b2f, 0xe9b5dba58189dbbc,
    0x3956c25bf348b538, 0x59f111f1b605d019, 0x923f82a4af194f9b, 0xab1c5ed5da6d8118,
    0xd807aa98a3030242, 0x12835b0145706fbe, 0x243185be4ee4b28c, 0x550c7dc3d5ffb4e2,
    0x72be5d74f27b896f, 0x80deb1fe3b1696b1, 0x9bdc06a725c71235, 0xc19bf174cf692694,
    0xe49b69c19ef14ad2, 0xefbe4786384f25e3, 0x0fc19dc68b8cd5b5, 0x240ca1cc77ac9c65,
    0x2de92c6f592b0275, 0x4a7484aa6ea6e483, 0x5cb0a9dcbd41fbd4, 0x76f988da831153b5,
    0x983e5152ee66dfab, 0xa831c66d2db43210, 0xb00327c898fb213f, 0xbf597fc7beef0ee4,
    0xc6e00bf33da88fc2, 0xd5a79147930aa725, 0x06ca6351e003826f, 0x142929670a0e6e70,
    0x27b70a8546d22ffc, 0x2e1b21385c26c926, 0x4d2c6dfc5ac42aed, 0x53380d139d95b3df,
    0x650a73548baf63de, 0x766a0abb3c77b2a8, 0x81c2c92e47edaee6, 0x92722c851482353b,
    0xa2bfe8a14cf10364, 0xa81a664bbc423001, 0xc24b8b70d0f89791, 0xc76c51a30654be30,
    0xd192e819d6ef5218, 0xd69906245565a910, 0xf40e35855771202a, 0x106aa07032bbd1b8,
    0x19a4c116b8d2d0c8, 0x1e376c085141ab53, 0x2748774cdf8eeb99, 0x34b0bcb5e19b48a8,
    0x391c0cb3c5c95a63, 0x4ed8aa4ae3418acb, 0x5b9cca4f7763e373, 0x682e6ff3d6b2b8a3,
    0x748f82ee5defb2fc, 0x78a5636f43172f60, 0x84c87814a1f0ab72, 0x8cc702081a6439ec,
    0x90befffa23631e28, 0xa4506cebde82bde9, 0xbef9a3f7b2c67915, 0xc67178f2e372532b,
    0xca273eceea26619c, 0xd186b8c721c0c207, 0xeada7dd6cde0eb1e, 0xf57d4f7fee6ed178,
    0x06f067aa72176fba, 0x0a637dc5a2c898a6, 0x113f9804bef90dae, 0x1b710b35131c471b,
    0x28db77f523047d84, 0x32caab7b40c72493, 0x3c9ebe0a15c9bebc, 0x431d67c49c100d4c,
    0x4cc5d4becb3e42b6, 0x597f299cfc657e2a, 0x5fcb6fab3ad6faec, 0x6c44198c4a475817,
];

/// SHA-512 core with caller IV; shared by SHA-512 and SHA-384.
fn sha512_core(input: &[u8], h_init: [u64; 8]) -> [u64; 8] {
    let bit_len = (input.len() as u128).wrapping_mul(8);
    let mut msg = Vec::with_capacity(input.len() + 144);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h = h_init;
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            w[i] = u64::from_be_bytes([
                chunk[8 * i],
                chunk[8 * i + 1],
                chunk[8 * i + 2],
                chunk[8 * i + 3],
                chunk[8 * i + 4],
                chunk[8 * i + 5],
                chunk[8 * i + 6],
                chunk[8 * i + 7],
            ]);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K512[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h
}

/// SHA-512 (FIPS 180-4 §6.4).
pub fn sha512(input: &[u8]) -> [u8; 64] {
    const H512: [u64; 8] = [
        0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
        0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
    ];
    let h = sha512_core(input, H512);
    let mut out = [0u8; 64];
    for i in 0..8 {
        out[8 * i..8 * i + 8].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// SHA-512 hex.
pub fn sha512_hex(input: &[u8]) -> String {
    bytes_hex(&sha512(input))
}

/// SHA-384 (FIPS 180-4 §6.5): first 48 bytes of the SHA-512 core with SHA-384 IV.
pub fn sha384(input: &[u8]) -> [u8; 48] {
    const H384: [u64; 8] = [
        0xcbbb9d5dc1059ed8, 0x629a292a367cd507, 0x9159015a3070dd17, 0x152fecd8f70e5939,
        0x67332667ffc00b31, 0x8eb44a8768581511, 0xdb0c2e0d64f98fa7, 0x47b5481dbefa4fa4,
    ];
    let h = sha512_core(input, H384);
    let mut out = [0u8; 48];
    for i in 0..6 {
        out[8 * i..8 * i + 8].copy_from_slice(&h[i].to_be_bytes());
    }
    out
}

/// SHA-384 hex.
pub fn sha384_hex(input: &[u8]) -> String {
    bytes_hex(&sha384(input))
}

/// BLAKE2b-512 (RFC 7693 §3.5) — pure Rust, no key, 64-byte digest.
pub fn blake2b(input: &[u8]) -> [u8; 64] {
    const IV: [u64; 8] = [
        0x6a09e667f3bcc908, 0xbb67ae8584caa73b, 0x3c6ef372fe94f82b, 0xa54ff53a5f1d36f1,
        0x510e527fade682d1, 0x9b05688c2b3e6c1f, 0x1f83d9abfb41bd6b, 0x5be0cd19137e2179,
    ];
    const SIGMA: [[usize; 16]; 12] = [
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
        [11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4],
        [7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8],
        [9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13],
        [2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9],
        [12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11],
        [13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10],
        [6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5],
        [10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0],
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15],
        [14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3],
    ];
    fn g(v: &mut [u64; 16], a: usize, b: usize, c: usize, d: usize, x: u64, y: u64) {
        v[a] = v[a].wrapping_add(v[b]).wrapping_add(x);
        v[d] = (v[d] ^ v[a]).rotate_right(32);
        v[c] = v[c].wrapping_add(v[d]);
        v[b] = (v[b] ^ v[c]).rotate_right(24);
        v[a] = v[a].wrapping_add(v[b]).wrapping_add(y);
        v[d] = (v[d] ^ v[a]).rotate_right(16);
        v[c] = v[c].wrapping_add(v[d]);
        v[b] = (v[b] ^ v[c]).rotate_right(63);
    }
    let mut h = IV;
    h[0] ^= 0x01010000 ^ 64;
    let mut blocks: Vec<&[u8]> = input.chunks(128).collect();
    if blocks.is_empty() {
        blocks.push(&[]);
    }
    let last_idx = blocks.len() - 1;
    let mut counter: u128 = 0;
    for (bi, block) in blocks.iter().enumerate() {
        let last = bi == last_idx;
        counter = counter.wrapping_add(block.len() as u128);
        let mut m = [0u64; 16];
        let mut padded = [0u8; 128];
        padded[..block.len()].copy_from_slice(block);
        for i in 0..16 {
            m[i] = u64::from_le_bytes([
                padded[8 * i],
                padded[8 * i + 1],
                padded[8 * i + 2],
                padded[8 * i + 3],
                padded[8 * i + 4],
                padded[8 * i + 5],
                padded[8 * i + 6],
                padded[8 * i + 7],
            ]);
        }
        let mut v = [0u64; 16];
        v[..8].copy_from_slice(&h);
        v[8..].copy_from_slice(&IV);
        v[12] ^= counter as u64;
        v[13] ^= (counter >> 64) as u64;
        if last {
            v[14] = !v[14];
        }
        for r in 0..12 {
            let s = &SIGMA[r];
            g(&mut v, 0, 4, 8, 12, m[s[0]], m[s[1]]);
            g(&mut v, 1, 5, 9, 13, m[s[2]], m[s[3]]);
            g(&mut v, 2, 6, 10, 14, m[s[4]], m[s[5]]);
            g(&mut v, 3, 7, 11, 15, m[s[6]], m[s[7]]);
            g(&mut v, 0, 5, 10, 15, m[s[8]], m[s[9]]);
            g(&mut v, 1, 6, 11, 12, m[s[10]], m[s[11]]);
            g(&mut v, 2, 7, 8, 13, m[s[12]], m[s[13]]);
            g(&mut v, 3, 4, 9, 14, m[s[14]], m[s[15]]);
        }
        for i in 0..8 {
            h[i] ^= v[i] ^ v[i + 8];
        }
    }
    let mut out = [0u8; 64];
    for i in 0..8 {
        out[8 * i..8 * i + 8].copy_from_slice(&h[i].to_le_bytes());
    }
    out
}

/// BLAKE2b-512 hex.
pub fn blake2b_hex(input: &[u8]) -> String {
    bytes_hex(&blake2b(input))
}

pub fn clear_bytes(bytes: &mut [u8]) {
    for byte in bytes.iter_mut() {
        unsafe {
            std::ptr::write_volatile(byte, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

fn clear_limbs(limbs: &mut [u64; 16]) {
    for limb in limbs.iter_mut() {
        unsafe {
            std::ptr::write_volatile(limb, 0);
        }
    }
    std::sync::atomic::compiler_fence(std::sync::atomic::Ordering::SeqCst);
}

type Fe = [u64; 16];

const FE_ZERO: Fe = [0; 16];
const FE_ONE: Fe = [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const FE_P: Fe = [
    65517, 65535, 65535, 65535, 65535, 65535, 65535, 65535, 65535, 65535, 65535, 65535, 65535,
    65535, 65535, 32767,
];
const FE_D: Fe = [
    30883, 4953, 19914, 30187, 55467, 16705, 2637, 112, 59544, 30585, 16505, 36039, 65139,
    11119, 27886, 20995,
];
const FE_D2: Fe = [
    61785, 9906, 39828, 60374, 45398, 33411, 5274, 224, 53552, 61171, 33010, 6542, 64743,
    22239, 55772, 9222,
];
const FE_SQRT_M1: Fe = [
    41136, 18958, 6951, 50414, 58488, 44335, 6150, 12099, 55207, 15867, 153, 11085, 57099,
    20417, 9344, 11139,
];
const SC_L: Fe = [
    54253, 23797, 25370, 22546, 40150, 41719, 63966, 5342, 0, 0, 0, 0, 0, 0, 0, 4096,
];

fn fe_canon(x: &Fe) -> Fe {
    let mut out = *x;
    for _ in 0..2 {
        let mut diff = [0u64; 16];
        let mut borrow = 0u64;
        for i in 0..16 {
            let d = out[i].wrapping_sub(FE_P[i]).wrapping_sub(borrow);
            borrow = d >> 63;
            diff[i] = d & 0xffff;
        }
        let mask = 0u64.wrapping_sub(1 - borrow);
        for i in 0..16 {
            out[i] = out[i] ^ ((out[i] ^ diff[i]) & mask);
        }
    }
    out
}

fn fe_normalize(raw: &[u64; 16]) -> Fe {
    let mut limbs = *raw;
    for _ in 0..3 {
        let mut carry = 0u64;
        for i in 0..16 {
            let v = limbs[i] + carry;
            limbs[i] = v & 0xffff;
            carry = v >> 16;
        }
        limbs[0] += carry * 38;
    }
    fe_canon(&limbs)
}

fn fe_add(a: &Fe, b: &Fe) -> Fe {
    let mut raw = [0u64; 16];
    for i in 0..16 {
        raw[i] = a[i] + b[i];
    }
    fe_normalize(&raw)
}

fn fe_sub(a: &Fe, b: &Fe) -> Fe {
    let mut out = [0u64; 16];
    let mut carry: i64 = 0;
    for i in 0..16 {
        let d = a[i] as i64 + FE_P[i] as i64 - b[i] as i64 + carry;
        let u = (d + 131072) as u64;
        out[i] = u & 0xffff;
        carry = (u >> 16) as i64 - 2;
    }
    fe_canon(&out)
}

fn fe_mul(a: &Fe, b: &Fe) -> Fe {
    let mut raw = [0u64; 16];
    for i in 0..16 {
        for j in 0..16 {
            let prod = a[i] * b[j];
            if i + j < 16 {
                raw[i + j] += prod;
            } else {
                raw[i + j - 16] += 38 * prod;
            }
        }
    }
    fe_normalize(&raw)
}

fn fe_neg(a: &Fe) -> Fe {
    fe_sub(&FE_ZERO, a)
}

fn fe_select(a: &Fe, b: &Fe, bit: u64) -> Fe {
    let mask = 0u64.wrapping_sub(bit & 1);
    let mut out = [0u64; 16];
    for i in 0..16 {
        out[i] = a[i] ^ ((a[i] ^ b[i]) & mask);
    }
    out
}

fn fe_is_zero(a: &Fe) -> bool {
    let mut acc = 0u64;
    for i in 0..16 {
        acc |= a[i];
    }
    acc == 0
}

fn fe_eq(a: &Fe, b: &Fe) -> bool {
    let mut acc = 0u64;
    for i in 0..16 {
        acc |= a[i] ^ b[i];
    }
    acc == 0
}

fn fe_from_bytes(bytes: &[u8; 32]) -> Fe {
    let mut out = [0u64; 16];
    for i in 0..16 {
        out[i] = bytes[2 * i] as u64 | ((bytes[2 * i + 1] as u64) << 8);
    }
    out
}

fn fe_to_bytes(a: &Fe) -> [u8; 32] {
    let mut out = [0u8; 32];
    for i in 0..16 {
        out[2 * i] = a[i] as u8;
        out[2 * i + 1] = (a[i] >> 8) as u8;
    }
    out
}

fn fe_pow(a: &Fe, exponent: &[u8; 32], top_bit: usize) -> Fe {
    let mut result = FE_ONE;
    let mut bit = top_bit as i64;
    while bit >= 0 {
        result = fe_mul(&result, &result);
        let candidate = fe_mul(&result, a);
        let b = ((exponent[(bit as usize) / 8] >> ((bit as usize) % 8)) & 1) as u64;
        result = fe_select(&result, &candidate, b);
        bit -= 1;
    }
    result
}

fn fe_inv(a: &Fe) -> Fe {
    let mut exponent = [0xffu8; 32];
    exponent[0] = 0xeb;
    exponent[31] = 0x7f;
    fe_pow(a, &exponent, 254)
}

fn sc_canon(x: &Fe) -> Fe {
    let mut diff = [0u64; 16];
    let mut borrow = 0u64;
    for i in 0..16 {
        let d = x[i].wrapping_sub(SC_L[i]).wrapping_sub(borrow);
        borrow = d >> 63;
        diff[i] = d & 0xffff;
    }
    let mask = 0u64.wrapping_sub(1 - borrow);
    let mut out = [0u64; 16];
    for i in 0..16 {
        out[i] = x[i] ^ ((x[i] ^ diff[i]) & mask);
    }
    out
}

fn sc_below_l(x: &Fe) -> bool {
    let mut borrow = 0u64;
    for i in 0..16 {
        let d = x[i].wrapping_sub(SC_L[i]).wrapping_sub(borrow);
        borrow = d >> 63;
    }
    borrow == 1
}

fn sc_reduce64(bytes: &[u8; 64]) -> Fe {
    let mut rem = FE_ZERO;
    let mut bit = 511i64;
    while bit >= 0 {
        let mut incoming = ((bytes[(bit as usize) / 8] >> ((bit as usize) % 8)) & 1) as u64;
        for i in 0..16 {
            let v = (rem[i] << 1) | incoming;
            rem[i] = v & 0xffff;
            incoming = v >> 16;
        }
        rem = sc_canon(&rem);
        bit -= 1;
    }
    rem
}

fn sc_add(a: &Fe, b: &Fe) -> Fe {
    let mut out = [0u64; 16];
    let mut carry = 0u64;
    for i in 0..16 {
        let v = a[i] + b[i] + carry;
        out[i] = v & 0xffff;
        carry = v >> 16;
    }
    sc_canon(&out)
}

fn sc_mul_bytes(a: &[u8; 32], b: &Fe) -> Fe {
    let mut result = FE_ZERO;
    let mut bit = 255i64;
    while bit >= 0 {
        result = sc_add(&result, &result);
        let candidate = sc_add(&result, b);
        let bit_value = ((a[(bit as usize) / 8] >> ((bit as usize) % 8)) & 1) as u64;
        result = fe_select(&result, &candidate, bit_value);
        bit -= 1;
    }
    result
}

type Pt = [Fe; 4];

fn pt_identity() -> Pt {
    [FE_ZERO, FE_ONE, FE_ONE, FE_ZERO]
}

fn pt_base() -> Pt {
    let x: Fe = [
        54554, 36645, 11616, 51542, 42930, 38181, 51040, 26924, 56412, 64982, 57905, 49316,
        21502, 52590, 14035, 8553,
    ];
    let y: Fe = [
        26200, 26214, 26214, 26214, 26214, 26214, 26214, 26214, 26214, 26214, 26214, 26214,
        26214, 26214, 26214, 26214,
    ];
    let t = fe_mul(&x, &y);
    [x, y, FE_ONE, t]
}

fn pt_add(p: &Pt, q: &Pt) -> Pt {
    let a = fe_mul(&fe_sub(&p[1], &p[0]), &fe_sub(&q[1], &q[0]));
    let b = fe_mul(&fe_add(&p[1], &p[0]), &fe_add(&q[1], &q[0]));
    let c = fe_mul(&fe_mul(&FE_D2, &p[3]), &q[3]);
    let d = fe_mul(&fe_add(&p[2], &p[2]), &q[2]);
    let e = fe_sub(&b, &a);
    let f = fe_sub(&d, &c);
    let g = fe_add(&d, &c);
    let h = fe_add(&b, &a);
    [
        fe_mul(&e, &f),
        fe_mul(&g, &h),
        fe_mul(&f, &g),
        fe_mul(&e, &h),
    ]
}

fn pt_select(p: &Pt, q: &Pt, bit: u64) -> Pt {
    [
        fe_select(&p[0], &q[0], bit),
        fe_select(&p[1], &q[1], bit),
        fe_select(&p[2], &q[2], bit),
        fe_select(&p[3], &q[3], bit),
    ]
}

fn pt_mul(p: &Pt, scalar: &[u8; 32]) -> Pt {
    let mut result = pt_identity();
    let mut bit = 255i64;
    while bit >= 0 {
        result = pt_add(&result, &result);
        let candidate = pt_add(&result, p);
        let bit_value = ((scalar[(bit as usize) / 8] >> ((bit as usize) % 8)) & 1) as u64;
        result = pt_select(&result, &candidate, bit_value);
        bit -= 1;
    }
    result
}

fn pt_encode(p: &Pt) -> [u8; 32] {
    let z_inv = fe_inv(&p[2]);
    let x = fe_mul(&p[0], &z_inv);
    let y = fe_mul(&p[1], &z_inv);
    let mut out = fe_to_bytes(&y);
    out[31] |= ((x[0] & 1) as u8) << 7;
    out
}

fn pt_decode(bytes: &[u8; 32]) -> Option<Pt> {
    let sign = (bytes[31] >> 7) as u64;
    let mut y_bytes = *bytes;
    y_bytes[31] &= 0x7f;
    let y = fe_from_bytes(&y_bytes);
    if fe_canon(&y) != y {
        return None;
    }
    let y2 = fe_mul(&y, &y);
    let u = fe_sub(&y2, &FE_ONE);
    let v = fe_add(&fe_mul(&FE_D, &y2), &FE_ONE);
    let ratio = fe_mul(&u, &fe_inv(&v));
    let mut exponent = [0xffu8; 32];
    exponent[0] = 0xfe;
    exponent[31] = 0x0f;
    let mut x = fe_pow(&ratio, &exponent, 251);
    let x2 = fe_mul(&x, &x);
    if fe_eq(&x2, &ratio) {
    } else if fe_eq(&x2, &fe_neg(&ratio)) {
        x = fe_mul(&x, &FE_SQRT_M1);
    } else {
        return None;
    }
    if fe_is_zero(&x) && sign == 1 {
        return None;
    }
    let neg_x = fe_neg(&x);
    x = fe_select(&x, &neg_x, (x[0] & 1) ^ sign);
    let t = fe_mul(&x, &y);
    Some([x, y, FE_ONE, t])
}

fn pt_is_small_order(p: &Pt) -> bool {
    let mut q = *p;
    for _ in 0..3 {
        q = pt_add(&q, &q);
    }
    fe_is_zero(&q[0]) && fe_eq(&q[1], &q[2])
}

fn pt_eq(p: &Pt, q: &Pt) -> bool {
    fe_eq(&fe_mul(&p[0], &q[2]), &fe_mul(&q[0], &p[2]))
        && fe_eq(&fe_mul(&p[1], &q[2]), &fe_mul(&q[1], &p[2]))
}

fn ed25519_clamped_scalar(hash: &[u8; 64]) -> [u8; 32] {
    let mut scalar = [0u8; 32];
    scalar.copy_from_slice(&hash[..32]);
    scalar[0] &= 248;
    scalar[31] &= 63;
    scalar[31] |= 64;
    scalar
}

pub fn ed25519_public_key(seed: &[u8; 32]) -> [u8; 32] {
    let mut hash = sha512(seed);
    let mut scalar = ed25519_clamped_scalar(&hash);
    clear_bytes(&mut hash);
    let point = pt_mul(&pt_base(), &scalar);
    clear_bytes(&mut scalar);
    pt_encode(&point)
}

pub fn ed25519_sign(message: &[u8], seed: &[u8; 32]) -> [u8; 64] {
    let mut hash = sha512(seed);
    let mut scalar = ed25519_clamped_scalar(&hash);
    let public = pt_encode(&pt_mul(&pt_base(), &scalar));
    let mut nonce_input = Vec::with_capacity(32 + message.len());
    nonce_input.extend_from_slice(&hash[32..]);
    nonce_input.extend_from_slice(message);
    clear_bytes(&mut hash);
    let mut nonce_hash = sha512(&nonce_input);
    clear_bytes(&mut nonce_input);
    let mut r = sc_reduce64(&nonce_hash);
    clear_bytes(&mut nonce_hash);
    let r_bytes = fe_to_bytes(&r);
    let r_point = pt_encode(&pt_mul(&pt_base(), &r_bytes));
    let mut challenge_input = Vec::with_capacity(64 + message.len());
    challenge_input.extend_from_slice(&r_point);
    challenge_input.extend_from_slice(&public);
    challenge_input.extend_from_slice(message);
    let mut challenge_hash = sha512(&challenge_input);
    clear_bytes(&mut challenge_input);
    let mut k = sc_reduce64(&challenge_hash);
    clear_bytes(&mut challenge_hash);
    let mut product = sc_mul_bytes(&scalar, &k);
    clear_bytes(&mut scalar);
    clear_limbs(&mut k);
    let mut s = sc_add(&r, &product);
    clear_limbs(&mut r);
    clear_limbs(&mut product);
    let mut signature = [0u8; 64];
    signature[..32].copy_from_slice(&r_point);
    signature[32..].copy_from_slice(&fe_to_bytes(&s));
    clear_limbs(&mut s);
    signature
}

pub fn ed25519_verify(message: &[u8], public: &[u8; 32], signature: &[u8; 64]) -> bool {
    let public_point = match pt_decode(public) {
        Some(point) => point,
        None => return false,
    };
    if pt_is_small_order(&public_point) {
        return false;
    }
    let mut r_bytes = [0u8; 32];
    r_bytes.copy_from_slice(&signature[..32]);
    let r_point = match pt_decode(&r_bytes) {
        Some(point) => point,
        None => return false,
    };
    if pt_is_small_order(&r_point) {
        return false;
    }
    let mut s_bytes = [0u8; 32];
    s_bytes.copy_from_slice(&signature[32..]);
    if !sc_below_l(&fe_from_bytes(&s_bytes)) {
        return false;
    }
    let mut challenge_input = Vec::with_capacity(64 + message.len());
    challenge_input.extend_from_slice(&r_bytes);
    challenge_input.extend_from_slice(public);
    challenge_input.extend_from_slice(message);
    let challenge_hash = sha512(&challenge_input);
    let k = sc_reduce64(&challenge_hash);
    let left = pt_mul(&pt_base(), &s_bytes);
    let right = pt_add(&r_point, &pt_mul(&public_point, &fe_to_bytes(&k)));
    pt_eq(&left, &right)
}

pub fn ed25519_generate(line: usize, col: usize) -> RioResult<([u8; 32], [u8; 32])> {
    let mut seed_bytes = secure_random(32, line, col)?;
    let mut seed = [0u8; 32];
    seed.copy_from_slice(&seed_bytes);
    clear_bytes(&mut seed_bytes);
    let public = ed25519_public_key(&seed);
    Ok((seed, public))
}


/// `count` bytes of system randomness. Unix reads
/// /dev/urandom with std only (read_exact fills fully —
/// a short read is completed, never returned short).
/// A read failure is an Arabic error with no English OS
/// text at all. The cap is enforced here, in the one
/// place every caller goes through.
#[cfg(unix)]
pub fn secure_random(count: usize, line: usize, col: usize) -> RioResult<Vec<u8>> {
    use std::io::Read;
    if count > MAX_SECURE_RANDOM_BYTES {
        return Err(RioError::runtime(
            "تشفير.عشوائي_آمن: العدد تجاوز الحد (١ ميبيبايت)",
            line,
            col,
        ));
    }
    let mut buf = vec![0u8; count];
    let mut f = std::fs::File::open("/dev/urandom")
        .map_err(|_| RioError::runtime("تعذّر قراءة العشوائية من النظام", line, col))?;
    f.read_exact(&mut buf)
        .map_err(|_| RioError::runtime("تعذّر قراءة العشوائية من النظام", line, col))?;
    Ok(buf)
}

/// The browser has no secure randomness in std: refuse
/// honestly with the flat builtins' own message (no
/// getRandomValues in v1 — a WASM-build feature change,
/// a later step if the owner wants it).
#[cfg(target_arch = "wasm32")]
pub fn secure_random(count: usize, line: usize, col: usize) -> RioResult<Vec<u8>> {
    if count > MAX_SECURE_RANDOM_BYTES {
        return Err(RioError::runtime(
            "تشفير.عشوائي_آمن: العدد تجاوز الحد (١ ميبيبايت)",
            line,
            col,
        ));
    }
    Err(RioError::runtime(WASM_REFUSAL, line, col))
}

/// Windows has no secure randomness in std (it needs
/// BCryptGenRandom, outside std): refuse honestly with
/// the platform message (the ذاكرة.المتاح pattern).
#[cfg(all(not(unix), not(target_arch = "wasm32")))]
pub fn secure_random(count: usize, line: usize, col: usize) -> RioResult<Vec<u8>> {
    if count > MAX_SECURE_RANDOM_BYTES {
        return Err(RioError::runtime(
            "تشفير.عشوائي_آمن: العدد تجاوز الحد (١ ميبيبايت)",
            line,
            col,
        ));
    }
    Err(RioError::runtime(
        "تشفير.عشوائي_آمن غير مدعوم على هذه المنصة",
        line,
        col,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    // NIST test vectors (FIPS 180-4): the implementation
    // is checked against known answers, never against
    // itself — a bug in the code cannot also hide in the
    // expected value.

    #[test]
    fn t0031() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn t0032() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn t0033() {
        // 56 bytes: the padding block boundary — the
        // message plus 0x80 plus the length spills into
        // a second block.
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
    }

    #[test]
    fn t0034() {
        let input = vec![b'a'; 1_000_000];
        assert_eq!(
            sha256_hex(&input),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }

    #[test]
    fn t0035() {
        assert_eq!(
            sha256_hex(b"The quick brown fox jumps over the lazy dog"),
            "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592"
        );
    }

    #[test]
    fn t0036() {
        // Same input, same digest; one character changes
        // everything; the output is always 64 lowercase
        // hex characters.
        assert_eq!(sha256_hex("محمود".as_bytes()), sha256_hex("محمود".as_bytes()));
        assert_ne!(sha256_hex("محمود".as_bytes()), sha256_hex("محمود!".as_bytes()));
        assert_eq!(
            sha256_hex("محمود".as_bytes()),
            "7a975f75dfe67b4da5d69269c602a827f2c1efeadee4bf1de4029b8b3c91accb"
        );
        let h = sha256_hex(b"abc");
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }

    #[test]
    fn t0037() {
        assert_eq!(
            hmac_sha256_hex(&[0x0b; 20], b"Hi There"),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
    }

    #[test]
    fn t0038() {
        assert_eq!(
            hmac_sha256_hex(b"Jefe", b"what do ya want for nothing?"),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn t0039() {
        assert_eq!(
            hmac_sha256_hex(
                &[0xaa; 131],
                b"Test Using Larger Than Block-Size Key - Hash Key First"
            ),
            "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54"
        );
    }

    #[test]
    fn t0040() {
        assert_eq!(
            hmac_sha256_hex(b"key", b""),
            "5d5d139563c95b5967b9bd9a8c9b233a9dedb45072794cd232dc1b74832607d0"
        );
        assert_ne!(
            hmac_sha256_hex(b"key", b"message"),
            hmac_sha256_hex(b"kez", b"message")
        );
        assert_ne!(
            hmac_sha256_hex(b"key", b"message"),
            sha256_hex(b"message")
        );
    }

    #[test]
    fn t0041() {
        assert_eq!(
            bytes_hex(&pbkdf2_hmac_sha256(b"password", b"salt", 1, 32)),
            "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
        );
        assert_eq!(
            bytes_hex(&pbkdf2_hmac_sha256(b"password", b"salt", 2, 32)),
            "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43"
        );
        assert_eq!(
            bytes_hex(&pbkdf2_hmac_sha256(b"password", b"salt", 4096, 32)),
            "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a"
        );
        assert_eq!(
            bytes_hex(&pbkdf2_hmac_sha256(
                b"passwordPASSWORDpassword",
                b"saltSALTsaltSALTsaltSALTsaltSALTsalt",
                4096,
                40
            )),
            "348c89dbcbd32b2f32d814b8116e84cf2b17347ebc1800181c4e2a1fb8dd53e1c635518c7dac47e9"
        );
    }

    #[test]
    fn t0042() {
        let short = pbkdf2_hmac_sha256(b"password", b"salt", 10, 16);
        let long = pbkdf2_hmac_sha256(b"password", b"salt", 10, 64);
        assert_eq!(short.len(), 16);
        assert_eq!(long.len(), 64);
        assert_eq!(&long[..16], &short[..]);
        assert_ne!(
            pbkdf2_hmac_sha256(b"password", b"salt", 10, 32),
            pbkdf2_hmac_sha256(b"password", b"salu", 10, 32)
        );
        assert_ne!(
            pbkdf2_hmac_sha256(b"password", b"salt", 10, 32),
            pbkdf2_hmac_sha256(b"password", b"salt", 11, 32)
        );
    }

    #[test]
    fn t0043() {
        let mut key = [0u8; 32];
        for i in 0..32 {
            key[i] = 0x80 + i as u8;
        }
        let nonce: [u8; 12] = [7, 0, 0, 0, 0x40, 0x41, 0x42, 0x43, 0x44, 0x45, 0x46, 0x47];
        let aad: [u8; 12] = [
            0x50, 0x51, 0x52, 0x53, 0xc0, 0xc1, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7,
        ];
        let plaintext = b"Ladies and Gentlemen of the class of '99: If I could offer you only one tip for the future, sunscreen would be it.";
        let sealed = chacha20_poly1305_encrypt(plaintext, &key, &nonce, &aad);
        assert_eq!(
            bytes_hex(&sealed),
            "d31a8d34648e60db7b86afbc53ef7ec2a4aded51296e08fea9e2b5a736ee62d63dbea45e8ca9671282fafb69da92728b1a71de0a9e060b2905d6a5b67ecd3b3692ddbd7f2d778b8c9803aee328091b58fab324e4fad675945585808b4831d7bc3ff4def08e4b7a9de576d26586cec64b61161ae10b594f09e26a7e902ecbd0600691"
        );
        assert_eq!(
            chacha20_poly1305_decrypt(&sealed, &key, &nonce, &aad).unwrap(),
            plaintext.to_vec()
        );
    }

    #[test]
    fn t0044() {
        let key = [9u8; 32];
        let nonce = [3u8; 12];
        let sealed = chacha20_poly1305_encrypt(b"secret text", &key, &nonce, b"header");
        assert_eq!(
            chacha20_poly1305_decrypt(&sealed, &key, &nonce, b"header").unwrap(),
            b"secret text".to_vec()
        );
        let mut flipped_ciphertext = sealed.clone();
        flipped_ciphertext[0] ^= 1;
        assert!(chacha20_poly1305_decrypt(&flipped_ciphertext, &key, &nonce, b"header").is_none());
        let mut flipped_tag = sealed.clone();
        let last = flipped_tag.len() - 1;
        flipped_tag[last] ^= 1;
        assert!(chacha20_poly1305_decrypt(&flipped_tag, &key, &nonce, b"header").is_none());
        assert!(chacha20_poly1305_decrypt(&sealed, &key, &nonce, b"heades").is_none());
        assert!(chacha20_poly1305_decrypt(&sealed, &[8u8; 32], &nonce, b"header").is_none());
        assert!(chacha20_poly1305_decrypt(&sealed[..15], &key, &nonce, b"header").is_none());
        let empty = chacha20_poly1305_encrypt(b"", &key, &nonce, b"");
        assert_eq!(empty.len(), 16);
        assert_eq!(
            chacha20_poly1305_decrypt(&empty, &key, &nonce, b"").unwrap(),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn t0045() {
        assert!(constant_time_eq(b"", b""));
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"ab"));
        assert!(!constant_time_eq(b"ab", b"abc"));
        assert!(!constant_time_eq(b"", b"a"));
        assert!(!constant_time_eq(b"a", b""));
        assert!(!constant_time_eq(b"aaaa", b"aa"));
        assert!(constant_time_eq(&[0u8; 32], &[0u8; 32]));
    }

    #[test]
    fn t0046() {
        assert_eq!(hex_bytes("00ff10").unwrap(), vec![0, 255, 16]);
        assert_eq!(hex_bytes("00FF10").unwrap(), vec![0, 255, 16]);
        assert_eq!(hex_bytes("").unwrap(), Vec::<u8>::new());
        assert!(hex_bytes("0").is_none());
        assert!(hex_bytes("zz").is_none());
    }

    #[test]
    fn t0047() {
        let mut p_minus_one = FE_P;
        p_minus_one[0] -= 1;
        let mut p_minus_two = FE_P;
        p_minus_two[0] -= 2;
        assert_eq!(fe_mul(&p_minus_one, &p_minus_one), FE_ONE);
        assert_eq!(fe_add(&p_minus_one, &p_minus_one), p_minus_two);
        assert_eq!(fe_sub(&FE_ZERO, &FE_ONE), p_minus_one);
        assert_eq!(fe_sub(&p_minus_one, &p_minus_one), FE_ZERO);
    }

    #[test]
    fn t0048() {
        let seed1 = hex_bytes("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60")
            .unwrap();
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&seed1);
        let public = ed25519_public_key(&seed);
        assert_eq!(
            bytes_hex(&public),
            "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a"
        );
        let signature = ed25519_sign(b"", &seed);
        assert_eq!(
            bytes_hex(&signature),
            "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
        );
        assert!(ed25519_verify(b"", &public, &signature));
        let seed2 = hex_bytes("4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb")
            .unwrap();
        seed.copy_from_slice(&seed2);
        let public2 = ed25519_public_key(&seed);
        assert_eq!(
            bytes_hex(&public2),
            "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c"
        );
        let signature2 = ed25519_sign(&[0x72], &seed);
        assert_eq!(
            bytes_hex(&signature2),
            "92a009a9f0d4cab8720e820b5f642540a2b27b5416503f8fb3762223ebdb69da085ac1e43e15996e458f3613d0f11d8c387b2eaeb4302aeeb00d291612bb0c00"
        );
        assert!(ed25519_verify(&[0x72], &public2, &signature2));
        let seed3 = hex_bytes("c5aa8df43f9f837bedb7442f31dcb7b166d38535076f094b85ce3a2e0b4458f7")
            .unwrap();
        seed.copy_from_slice(&seed3);
        let public3 = ed25519_public_key(&seed);
        assert_eq!(
            bytes_hex(&public3),
            "fc51cd8e6218a1a38da47ed00230f0580816ed13ba3303ac5deb911548908025"
        );
        let signature3 = ed25519_sign(&[0xaf, 0x82], &seed);
        assert_eq!(
            bytes_hex(&signature3),
            "6291d657deec24024827e69c3abe01a30ce548a284743a445e3680d7db5ac3ac18ff9b538d16f290ae67f760984dc6594a7c15e9716ed28dc027beceea1ec40a"
        );
        assert!(ed25519_verify(&[0xaf, 0x82], &public3, &signature3));
    }

    #[test]
    fn t0049() {
        let seed_bytes =
            hex_bytes("9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60").unwrap();
        let mut seed = [0u8; 32];
        seed.copy_from_slice(&seed_bytes);
        let public = ed25519_public_key(&seed);
        let signature = ed25519_sign(b"message", &seed);
        assert!(ed25519_verify(b"message", &public, &signature));
        assert!(!ed25519_verify(b"messagf", &public, &signature));
        let mut flipped = signature;
        flipped[0] ^= 1;
        assert!(!ed25519_verify(b"message", &public, &flipped));
        let mut flipped_s = signature;
        flipped_s[63] ^= 1;
        assert!(!ed25519_verify(b"message", &public, &flipped_s));
        let mut identity = [0u8; 32];
        identity[0] = 1;
        assert!(!ed25519_verify(b"message", &identity, &signature));
        let mut small_r = signature;
        small_r[..32].copy_from_slice(&identity);
        assert!(!ed25519_verify(b"message", &public, &small_r));
        let mut noncanonical = [0xffu8; 32];
        noncanonical[0] = 0xed;
        noncanonical[31] = 0x7f;
        assert!(!ed25519_verify(b"message", &noncanonical, &signature));
        let mut s_at_l = signature;
        s_at_l[32..].copy_from_slice(
            &hex_bytes("edd3f55c1a631258d69cf7a2def9de1400000000000000000000000000000010").unwrap(),
        );
        assert!(!ed25519_verify(b"message", &public, &s_at_l));
        let mut s_zero = signature;
        s_zero[32..].copy_from_slice(&[0u8; 32]);
        assert!(!ed25519_verify(b"message", &public, &s_zero));
        let mut other_public = public;
        other_public[0] ^= 1;
        assert!(!ed25519_verify(b"message", &other_public, &signature));
    }

    #[cfg(unix)]
    #[test]
    fn t0050() {
        let (seed, public) = ed25519_generate(0, 0).unwrap();
        assert_eq!(ed25519_public_key(&seed), public);
        let signature = ed25519_sign(b"generated", &seed);
        assert!(ed25519_verify(b"generated", &public, &signature));
        let (seed2, public2) = ed25519_generate(0, 0).unwrap();
        assert_ne!(seed, seed2);
        assert_ne!(public, public2);
    }

    #[cfg(any(target_arch = "wasm32", all(not(unix), not(target_arch = "wasm32"))))]
    #[test]
    fn t0051() {
        assert!(ed25519_generate(0, 0).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn t0052() {
        assert_eq!(secure_random(0, 0, 0).unwrap().len(), 0);
        assert_eq!(secure_random(16, 0, 0).unwrap().len(), 16);
        assert_eq!(secure_random(1024, 0, 0).unwrap().len(), 1024);
    }

    #[cfg(unix)]
    #[test]
    fn t0053() {
        // Two 32-byte draws from the OS are never equal
        // in practice (2^-256); equality would mean the
        // source is broken, not the test.
        let a = secure_random(32, 0, 0).unwrap();
        let b = secure_random(32, 0, 0).unwrap();
        assert_ne!(a, b);
    }

    #[cfg(unix)]
    #[test]
    fn t0054() {
        let err = secure_random(MAX_SECURE_RANDOM_BYTES + 1, 0, 0).unwrap_err();
        assert!(err.to_string().contains("تجاوز الحد"), "got: {}", err);
    }

    #[cfg(target_arch = "wasm32")]
    #[test]
    fn t0055() {
        let err = secure_random(16, 0, 0).unwrap_err();
        assert!(
            err.to_string().contains("غير مدعومة في متصفح الويب"),
            "got: {}",
            err
        );
    }

    #[cfg(all(not(unix), not(target_arch = "wasm32")))]
    #[test]
    fn t0056() {
        let err = secure_random(16, 0, 0).unwrap_err();
        assert!(
            err.to_string().contains("غير مدعوم على هذه المنصة"),
            "got: {}",
            err
        );
    }
}
