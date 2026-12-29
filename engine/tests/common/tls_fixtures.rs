use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};
use std::sync::OnceLock;

#[allow(dead_code)]
pub struct TlsFixtures {
    pub ca_cert_der: Vec<u8>,
    pub server_cert_der: Vec<u8>,
    pub server_key_der: Vec<u8>,
    pub selfsigned_cert_der: Vec<u8>,
    pub selfsigned_key_der: Vec<u8>,
    pub ca_cert_pem: String,
    pub server_cert_pem: String,
    pub server_key_pem: String,
    pub selfsigned_cert_pem: String,
    pub selfsigned_key_pem: String,
}

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = content.len();
    if len < 128 {
        out.push(len as u8);
    } else if len < 256 {
        out.push(0x81);
        out.push(len as u8);
    } else {
        out.push(0x82);
        out.push((len >> 8) as u8);
        out.push(len as u8);
    }
    out.extend_from_slice(content);
    out
}

fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
    tlv(0x30, &parts.concat())
}

fn oid(arcs: &[u32]) -> Vec<u8> {
    let mut content = vec![(arcs[0] * 40 + arcs[1]) as u8];
    for arc in &arcs[2..] {
        let mut value = *arc;
        let mut encoded = vec![(value & 0x7f) as u8];
        value >>= 7;
        while value > 0 {
            encoded.insert(0, 0x80 | (value & 0x7f) as u8);
            value >>= 7;
        }
        content.extend_from_slice(&encoded);
    }
    tlv(0x06, &content)
}

fn name(cn: &str) -> Vec<u8> {
    seq(&[tlv(
        0x31,
        &seq(&[oid(&[2, 5, 4, 3]), tlv(0x0c, cn.as_bytes())]),
    )])
}

fn signature_algorithm() -> Vec<u8> {
    seq(&[oid(&[1, 2, 840, 10045, 4, 3, 2])])
}

fn extension(arcs: &[u32], critical: bool, value: &[u8]) -> Vec<u8> {
    let mut parts = vec![oid(arcs)];
    if critical {
        parts.push(tlv(0x01, &[0xff]));
    }
    parts.push(tlv(0x04, value));
    seq(&parts)
}

fn extensions(is_ca: bool) -> Vec<u8> {
    let san = seq(&[tlv(0x87, &[127, 0, 0, 1]), tlv(0x82, b"localhost")]);
    let parts = if is_ca {
        vec![
            extension(&[2, 5, 29, 19], true, &seq(&[tlv(0x01, &[0xff])])),
            extension(&[2, 5, 29, 15], true, &tlv(0x03, &[1, 0x06])),
            extension(&[2, 5, 29, 17], false, &san),
        ]
    } else {
        vec![
            extension(&[2, 5, 29, 19], true, &seq(&[])),
            extension(&[2, 5, 29, 15], true, &tlv(0x03, &[7, 0x80])),
            extension(
                &[2, 5, 29, 37],
                false,
                &seq(&[oid(&[1, 3, 6, 1, 5, 5, 7, 3, 1])]),
            ),
            extension(&[2, 5, 29, 17], false, &san),
        ]
    };
    tlv(0xa3, &seq(&parts))
}

fn make_key(rng: &SystemRandom) -> (EcdsaKeyPair, Vec<u8>) {
    let pkcs8 =
        EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, rng).unwrap();
    let key_pair = EcdsaKeyPair::from_pkcs8(
        &ECDSA_P256_SHA256_ASN1_SIGNING,
        pkcs8.as_ref(),
        rng,
    )
    .unwrap();
    (key_pair, pkcs8.as_ref().to_vec())
}

fn make_cert(
    serial: u8,
    issuer: &str,
    subject: &str,
    subject_key: &EcdsaKeyPair,
    is_ca: bool,
    signer: &EcdsaKeyPair,
    rng: &SystemRandom,
) -> Vec<u8> {
    let spki = seq(&[
        seq(&[
            oid(&[1, 2, 840, 10045, 2, 1]),
            oid(&[1, 2, 840, 10045, 3, 1, 7]),
        ]),
        tlv(
            0x03,
            &[&[0u8], subject_key.public_key().as_ref()].concat(),
        ),
    ]);
    let validity = seq(&[
        tlv(0x17, b"250101000000Z"),
        tlv(0x17, b"490101000000Z"),
    ]);
    let tbs = seq(&[
        tlv(0xa0, &tlv(0x02, &[2])),
        tlv(0x02, &[serial]),
        signature_algorithm(),
        name(issuer),
        validity,
        name(subject),
        spki,
        extensions(is_ca),
    ]);
    let signature = signer.sign(rng, &tbs).unwrap();
    seq(&[
        tbs,
        signature_algorithm(),
        tlv(0x03, &[&[0u8], signature.as_ref()].concat()),
    ])
}

fn pem(label: &str, der: &[u8]) -> String {
    const ALPHABET: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut encoded = String::new();
    for chunk in der.chunks(3) {
        let first = chunk[0] as u32;
        let second = *chunk.get(1).unwrap_or(&0) as u32;
        let third = *chunk.get(2).unwrap_or(&0) as u32;
        let value = (first << 16) | (second << 8) | third;
        encoded.push(ALPHABET[(value >> 18) as usize & 63] as char);
        encoded.push(ALPHABET[(value >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            encoded.push(ALPHABET[(value >> 6) as usize & 63] as char);
        } else {
            encoded.push('=');
        }
        if chunk.len() > 2 {
            encoded.push(ALPHABET[value as usize & 63] as char);
        } else {
            encoded.push('=');
        }
    }
    let mut out = format!("-----BEGIN {}-----\n", label);
    for line in encoded.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(line).unwrap());
        out.push('\n');
    }
    out.push_str(&format!("-----END {}-----\n", label));
    out
}

fn build() -> TlsFixtures {
    let rng = SystemRandom::new();
    let (ca_key, _ca_key_der) = make_key(&rng);
    let (server_key, server_key_der) = make_key(&rng);
    let (selfsigned_key, selfsigned_key_der) = make_key(&rng);
    let ca_cert_der = make_cert(
        1,
        "Niva Test CA",
        "Niva Test CA",
        &ca_key,
        true,
        &ca_key,
        &rng,
    );
    let server_cert_der = make_cert(
        2,
        "Niva Test CA",
        "localhost",
        &server_key,
        false,
        &ca_key,
        &rng,
    );
    let selfsigned_cert_der = make_cert(
        3,
        "localhost",
        "localhost",
        &selfsigned_key,
        false,
        &selfsigned_key,
        &rng,
    );
    TlsFixtures {
        ca_cert_pem: pem("CERTIFICATE", &ca_cert_der),
        server_cert_pem: pem("CERTIFICATE", &server_cert_der),
        server_key_pem: pem("PRIVATE KEY", &server_key_der),
        selfsigned_cert_pem: pem("CERTIFICATE", &selfsigned_cert_der),
        selfsigned_key_pem: pem("PRIVATE KEY", &selfsigned_key_der),
        ca_cert_der,
        server_cert_der,
        server_key_der,
        selfsigned_cert_der,
        selfsigned_key_der,
    }
}

#[allow(dead_code)]
pub fn fixtures() -> &'static TlsFixtures {
    static FIXTURES: OnceLock<TlsFixtures> = OnceLock::new();
    FIXTURES.get_or_init(build)
}
